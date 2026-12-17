"""C ABI v1로 검색한다."""

from __future__ import annotations
import ctypes as c
import json
import sys
import weakref
from dataclasses import dataclass
from pathlib import Path
from threading import Lock
from typing import Any, Callable, NoReturn, TypeVar
from ._version import product_version


class KfindError(Exception):
    """code가 ABI 상태값인 검색 오류."""

    def __init__(self, code: int, message: str, **location: object):
        super().__init__(message)
        self.code = code
        self.location = location


class ArgumentError(KfindError):
    """입력 또는 옵션 오류."""


class QueryError(KfindError):
    """질의 구문 오류."""


class ResourceError(KfindError):
    """자료 누락 또는 손상."""


class PolicyError(KfindError):
    """지원하지 않는 옵션 조합."""


class NativeError(KfindError):
    """네이티브 라이브러리 오류."""


_root = Path(__file__).resolve().parent
_library = {
    "win32": "bin/kfind_abi1.dll",
    "darwin": "lib/libkfind_abi1.dylib",
    "linux": "lib/libkfind_abi1.so",
}[sys.platform]
_P = c.c_void_p
_slot = c.POINTER(_P)
_pair = [c.c_char_p, c.c_size_t]
try:
    _lib = c.CDLL(str(_root / _library))
except OSError as exc:
    raise NativeError(6, str(exc)) from exc


def _bind(name: str, args: list[Any], result: Any) -> Any:
    fn = getattr(_lib, "kfind_" + name)
    fn.argtypes = args
    fn.restype = result
    return fn


if _bind("abi_version", [], c.c_uint32)() != 1 or _bind(
    "version", [], c.c_char_p
)() != product_version.encode("ascii"):
    raise NativeError(6, "kfind version mismatch")


class _Summary(c.Structure):
    _fields_ = [
        ("count", c.c_size_t),
        ("enumeration", c.c_char_p),
        ("verification", c.c_char_p),
        ("precision_profile", c.c_char_p),
        ("matched", c.c_uint8),
        ("presentation_limited", c.c_uint8),
    ]


_count = _bind(
    "count",
    [_P, *_pair, c.c_int32, *_pair, c.POINTER(c.c_size_t), c.POINTER(_Summary)],
    c.c_int32,
)
_scopes = {"auto": 0, "raw": 1, "text": 2, "comments": 3}
_new = _bind("engine_new", [*_pair, _slot, _slot], c.c_int32)
_status = _bind("engine_resources", [_P, _slot, _slot], c.c_int32)
_compile = _bind("compile", [_P, *_pair, *_pair, _slot, _slot], c.c_int32)
_search = _bind("search", [_P, *_pair, *_pair, _slot, _slot], c.c_int32)
_data = _bind("buffer_data", [_P], _P)
_size = _bind("buffer_len", [_P], c.c_size_t)
_free = _bind("buffer_free", [_P], None)
_engine_free = _bind("engine_free", [_P], None)
_matcher_free = _bind("matcher_free", [_P], None)


def _read(ptr: c.c_void_p) -> dict[str, Any]:
    try:
        value: dict[str, Any] = json.loads(c.string_at(_data(ptr), _size(ptr)))
        return value
    finally:
        _free(ptr)


def _call(fn: Any, *args: object) -> c.c_void_p:
    out, err = _P(), _P()
    code = fn(*args, c.byref(out), c.byref(err))
    if code:
        error = {
            1: ArgumentError,
            2: ArgumentError,
            3: QueryError,
            4: ResourceError,
            5: PolicyError,
        }.get(code, NativeError)
        if not err:
            raise error(code, "native call failed")
        info = _read(err)
        info.pop("code")
        raise error(code, **info)
    return out


def _encode(value: str) -> tuple[bytes, int]:
    if not isinstance(value, str):
        raise TypeError("expected str")
    data = value.encode()
    return data, len(data)


def _json(**opts: object) -> tuple[bytes, int]:
    return _encode(json.dumps(opts, ensure_ascii=False))


_T = TypeVar("_T", bound="_Handle")


class _Handle:
    def __init__(self, ptr: c.c_void_p, free: Callable[..., None]):
        self._lock = Lock()
        self._ptr = ptr
        self._cleanup = weakref.finalize(self, free, ptr)

    def close(self) -> None:
        """진행 중 호출이 끝난 후 핸들을 한 번 해제한다."""
        with self._lock:
            self._cleanup()

    def _invoke(self, fn: Any, *args: object) -> c.c_void_p:
        with self._lock:
            if not self._cleanup.alive:
                raise RuntimeError("closed kfind handle")
            return _call(fn, self._ptr, *args)

    def __enter__(self: _T) -> _T:
        if not self._cleanup.alive:
            raise RuntimeError("closed kfind handle")
        return self

    def __exit__(self, *args: object) -> None:
        self.close()


@dataclass(frozen=True)
class Match:
    """원문 외곽 구간과 UTF-8 조각. text는 외곽 구간의 문자열이다."""

    start: int
    end: int
    text: str
    start_byte: int
    end_byte: int
    fragments: list[dict[str, int]]
    recovered: bool
    details: dict[str, Any] | None = None


class Result:
    """검색 순서대로 반환한 일치와 열거 및 검증 상태."""

    def __init__(self, text: str, value: dict[str, Any], encoded: bytes):
        self.schema_version: int = value["schema_version"]
        self.progress: dict[str, Any] = value["progress"]
        self.diagnostics: dict[str, Any] = value["diagnostics"]
        hits = value["matches"]
        offsets = {h[key] for h in hits for key in ("start_byte", "end_byte")}
        positions: dict[int, int] = {}
        previous = index = 0
        for offset in sorted(offsets):
            index += len(encoded[previous:offset].decode())
            positions[offset] = index
            previous = offset
        self.matches: list[Match] = []
        for h in hits:
            start, end = positions[h["start_byte"]], positions[h["end_byte"]]
            self.matches.append(Match(start, end, text[start:end], **h))

    def to_dict(self) -> dict[str, Any]:
        """JSON으로 직렬화할 수 있는 결과를 반환한다."""
        return {**vars(self), "matches": [vars(hit).copy() for hit in self.matches]}


@dataclass(frozen=True)
class Summary:
    """방문한 일치 수와 열거 및 검증 상태."""

    count: int
    enumeration: str
    verification: str
    precision_profile: str | None
    matched: bool
    presentation_limited: bool

    def __bool__(self) -> NoReturn:
        raise TypeError(
            "Use .matched or .count explicitly and check "
            ".enumeration and .verification."
        )


class Matcher(_Handle):
    """엔진과 독립적으로 재사용할 수 있는 컴파일된 질의."""

    def __init__(
        self,
        engine: Engine,
        query: str,
        *,
        mode: str = "smart",
        derived: bool = False,
        max_gap: int | None = None,
        fuzzy: bool = False,
        precise: bool = False,
    ):
        opts = _json(
            mode=mode, derived=derived, max_gap=max_gap, fuzzy=fuzzy, precise=precise
        )
        super().__init__(
            engine._invoke(_compile, *_encode(query), *opts), _matcher_free
        )

    def count(
        self,
        text: str,
        *,
        scope: str = "auto",
        extension: str = "",
        limit: int | None = None,
    ) -> Summary:
        """한도까지 방문한 일치 수와 상태를 반환한다."""
        if scope not in _scopes:
            raise ArgumentError(1, "unknown scope")
        if limit is not None and (
            type(limit) is not int or not 0 <= limit <= c.c_size_t(-1).value
        ):
            raise ArgumentError(1, "invalid match limit")
        bound = None if limit is None else c.c_size_t(limit)
        source = _encode(text)
        suffix = _encode(extension)
        out = _Summary()
        with self._lock:
            if not self._cleanup.alive:
                raise RuntimeError("closed kfind handle")
            code = _count(
                self._ptr, *source, _scopes[scope], *suffix, bound, c.byref(out)
            )
        if code:
            if code in (1, 2):
                raise ArgumentError(code, "invalid count input")
            raise NativeError(code, "native count failed")
        return Summary(
            out.count,
            out.enumeration.decode("ascii"),
            out.verification.decode("ascii"),
            out.precision_profile.decode("ascii") if out.precision_profile else None,
            bool(out.matched),
            bool(out.presentation_limited),
        )

    def is_match(
        self, text: str, *, scope: str = "auto", extension: str = ""
    ) -> Summary:
        """첫 일치에서 중단한다. 적중 여부는 결과의 matched로 읽는다."""
        return self.count(text, scope=scope, extension=extension, limit=1)

    def search(
        self,
        text: str,
        *,
        scope: str = "auto",
        extension: str = "",
        limit: int | None = None,
        details: bool = False,
        morphology: bool = False,
    ) -> Result:
        """원문을 정규화하지 않고 원래 문자열의 좌표를 반환한다."""
        opts = _json(scope=scope, extension=extension, limit=limit, details=details, morphology=morphology)
        encoded, size = _encode(text)
        value = _read(self._invoke(_search, encoded, size, *opts))
        return Result(text, value, encoded)


class Engine(_Handle):
    """질의에 필요한 사전을 처음 사용할 때 검증한다."""

    def __init__(
        self, *, resource_profile: str = "standard", data_dir: Path | None = None
    ):
        path = (data_dir or _root / "share" / "kfind").resolve()
        super().__init__(
            _call(_new, *_json(resource_profile=resource_profile, data_dir=str(path))),
            _engine_free,
        )

    def resource_status(self) -> dict[str, Any]:
        """현재 프로필과 자료별 적재 여부를 반환한다."""
        return _read(self._invoke(_status))

    def compile(
        self,
        query: str,
        *,
        mode: str = "smart",
        derived: bool = False,
        max_gap: int | None = None,
        fuzzy: bool = False,
        precise: bool = False,
    ) -> Matcher:
        """질의 하나를 여러 원문에서 사용할 수 있게 준비한다."""
        return Matcher(
            self,
            query,
            mode=mode,
            derived=derived,
            max_gap=max_gap,
            fuzzy=fuzzy,
            precise=precise,
        )


def search(
    query: str,
    text: str,
    *,
    resource_profile: str = "standard",
    data_dir: Path | None = None,
    mode: str = "smart",
    derived: bool = False,
    max_gap: int | None = None,
    fuzzy: bool = False,
    precise: bool = False,
    scope: str = "auto",
    extension: str = "",
    limit: int | None = None,
    details: bool = False,
    morphology: bool = False,
) -> Result:
    """한 문자열을 검색한다. 반복 검색에서는 매처를 재사용한다."""
    with Engine(resource_profile=resource_profile, data_dir=data_dir) as engine:
        with engine.compile(
            query,
            mode=mode,
            derived=derived,
            max_gap=max_gap,
            fuzzy=fuzzy,
            precise=precise,
        ) as matcher:
            return matcher.search(
                text, scope=scope, extension=extension, limit=limit, details=details, morphology=morphology
            )
