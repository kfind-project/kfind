"""체크아웃 외부에서 설치된 배포본을 검사한다."""

import concurrent.futures as futures
import ctypes as c
import json, os, subprocess, sys, tempfile, unicodedata
from pathlib import Path
from unittest.mock import patch
import kfind

assert "kfind.api" not in sys.modules
from kfind import api

# macOS의 /var 심볼릭 링크를 포함해 래퍼와 동일한 실행 파일 경로로 비교한다.
root = Path(kfind.__file__).resolve().parent
fixtures = Path(__file__).resolve().parents[3] / "crates/kfind-capi/fixtures"


def fixture(name):
    return json.loads((fixtures / f"{name}.json").read_text())


def rejected(error, call):
    try:
        call()
    except error:
        return
    raise AssertionError(error)


def check_truth(summary):
    # 미완료를 미적중으로 오인할 수 있는 세 가지 조건식을 모두 거절해야 한다.
    def branch(value):
        if value:
            return True
        return False

    for check in (bool, branch, lambda value: not value):
        try:
            check(summary)
        except TypeError as exc:
            assert str(exc) == (
                "Use .matched or .count explicitly and check "
                ".enumeration and .verification."
            )
        else:
            raise AssertionError("implicit truth test succeeded")


def run():
    with kfind.Engine() as e:
        assert not e.resource_status()["component"]
        with e.compile("x", mode="literal") as lit:
            assert not e.resource_status()["full_pos"]
            text = "😀\r\n\0" + unicodedata.normalize("NFD", "한") + "éxx"
            assert [m.start for m in lit.search(text).matches] == [
                len(text) - 2,
                len(text) - 1,
            ]
            assert not lit.search("").matches
            for limit in (None, 0, 1, 2, 3):
                result = lit.search(text, limit=limit)
                with (
                    patch.object(api.json, "loads", side_effect=AssertionError),
                    patch.object(api.json, "dumps", side_effect=AssertionError),
                    patch.object(api, "_search", side_effect=AssertionError),
                ):
                    summary = lit.count(text, limit=limit)
                check_truth(summary)
                assert summary == kfind.Summary(
                    len(result.matches),
                    result.progress["enumeration"],
                    result.diagnostics["verification"],
                    result.progress["precision_profile"],
                    bool(result.matches),
                    result.diagnostics["presentation_limited"],
                )
            assert lit.is_match(text) == lit.count(text, limit=1)
            assert not lit.is_match("").matched
            for method in (lit.count, lit.is_match):
                for value in ("", text):
                    check_truth(method(value))
            assert not hasattr(kfind.Summary, "__int__")
            rejected(kfind.ArgumentError, lambda: lit.count(text, limit=-1))
            rejected(kfind.ArgumentError, lambda: lit.count(text, limit=1 << 80))
            rejected(kfind.ArgumentError, lambda: lit.count(text, scope="invalid"))
            assert lit.search(text, limit=1).progress["enumeration"] == "limited"
            rejected(kfind.ArgumentError, lambda: lit.search(text, scope="invalid"))
            with (
                patch.object(api.json, "loads", side_effect=ValueError),
                patch.object(api, "_free", wraps=api._free) as free,
            ):
                rejected(ValueError, lambda: lit.search(text))
                free.assert_called_once()
        lit.close()
        rejected(RuntimeError, lambda: lit.count(text))
        rejected(
            kfind.PolicyError, lambda: e.compile("x", mode="literal", derived=True)
        )
        rejected(kfind.QueryError, lambda: e.compile(""))
        with e.compile("n:것") as noun:
            # 앞 행의 긴 간격은 검증 미완료이고 뒤 행의 한 건은 유효하다.
            gap = "읽은" + " " * 300 + "건 맞다.\n읽은 건 맞다."
            for method in (noun.count, noun.is_match):
                for value in (gap, gap.splitlines()[0]):
                    check_truth(method(value, scope="raw"))
            assert noun.count(gap, scope="raw") == kfind.Summary(
                1, "complete", "partial", None, True, False
            )
            assert noun.is_match(gap, scope="raw") == kfind.Summary(
                1, "limited", "partial", None, True, False
            )
            assert noun.count(gap.splitlines()[0], scope="raw") == kfind.Summary(
                0, "complete", "partial", None, False, False
            )
        matcher = e.compile("v:걷다")
        with e.compile("(v:걷다|v:걸다)") as grouped:
            (hit,) = grouped.search("걸었다", details=True).matches
            (other,) = hit.details["alternatives"]
            for index, (analysis, lemma) in enumerate([(hit.details["primary"], "걷다"), (other, "걸다")]):
                assert analysis["query_atom_indices"] == [index]
                origin = analysis["atoms"][0]["origins"][0]
                assert origin["lemma"] == lemma
                assert origin["pos"] == origin["fine_pos"] == "verb"
                assert origin["source"] == "forced"
        assert e.resource_status() == fixture("resources")
        with e.compile("v:걷다", fuzzy=True) as fuzzy:
            assert fuzzy.search("걸었다").matches
        with e.compile("길을 걸었다", mode="exact") as phrase:
            assert phrase.search("길을 걸었다.").matches
        decomposed = unicodedata.normalize("NFD", "걸었다")
        assert matcher.search(decomposed).matches[0].text == decomposed
        with e.compile("n:매") as noun:
            assert not noun.search("매일 매일 보고 싶어").matches
        with e.compile("검증하다") as md:
            (hit,) = md.search("검증**했다**", extension="md", details=True).matches
            assert hit.fragments == [{"start": 0, "end": 6}, {"start": 8, "end": 14}]
            assert hit.details["primary"]["fragments"] == hit.fragments
        with e.compile("n:답 adj:아니다", fuzzy=True, precise=True) as m:
            source = "/// 🙂 답이 아니**다면** " + "x" * 70 + ".\n"
            result = m.search(source, scope="comments", extension="rs", details=True)
            assert result.diagnostics["verification"] == "verification-limit"
            summary = m.count(source, scope="comments", extension="rs")
            assert summary.count == 1 and summary.verification == "verification-limit"
            check_truth(summary)
            check_truth(m.is_match(source, scope="comments", extension="rs"))
            assert summary.precision_profile == result.progress["precision_profile"]
            assert summary.enumeration == result.progress["enumeration"]
            (hit,) = result.matches
            assert hit.recovered and hit.details["primary"]["recoveries"]
            assert (
                "".join(
                    source.encode()[p["start"] : p["end"]].decode()
                    for p in hit.fragments
                )
                == "답이 아니다면"
            )
    assert matcher.count("길을 걸었다.").count == 1
    assert api._read(
        matcher._invoke(api._search, *api._encode("길을 걸었다."), None, 0)
    ) == fixture("search")
    matcher.close()
    matcher.close()
    rejected(RuntimeError, lambda: matcher.search("x"))
    with kfind.Engine(resource_profile="full") as e:
        with e.compile("v:걷다", precise=True) as m:
            assert e.resource_status()["predicate_frames"]
            assert m.search("길을 걸었다.", details=True).matches
    with tempfile.TemporaryDirectory() as d:
        with kfind.Engine(data_dir=Path(d)) as e:
            rejected(kfind.ResourceError, lambda: e.compile("v:걷다"))
            (Path(d) / "lexicon.bin").write_bytes(b"corrupt")
            rejected(kfind.ResourceError, lambda: e.compile("v:걷다"))
        with kfind.Engine(resource_profile="minimal", data_dir=Path(d)) as e:
            assert e.compile("x", mode="literal").search("x").matches
            assert not e.resource_status()["full_pos"]

    def task(i):
        with kfind.Engine(resource_profile="minimal") as e:
            with e.compile("x", mode="literal") as m:
                assert m.search("x").matches

    with futures.ThreadPoolExecutor(4) as pool:
        list(pool.map(task, range(100)))
        m = kfind.Engine().compile("x", mode="literal")
        job = pool.submit(m.search, "x" * 1000)
        m.close()
        try:
            job.result()
        except RuntimeError as exc:
            assert "closed" in str(exc)
    # 잘못된 입력과 슬롯은 상태와 출력 초기화를 함께 검사한다.
    for value, n, code in [
        (None, 1, 1),
        (b"x", c.c_size_t(-1).value, 1),
        (b"\xff", 1, 2),
        (b"{", 1, 1),
        (b'{"bad":1}', 9, 1),
    ]:
        out, err = c.c_void_p(1), c.c_void_p()
        assert api._new(value, n, c.byref(out), c.byref(err)) == code and not out
        assert api._read(err)["code"] == code
    out = c.c_void_p(1)
    assert api._new(None, 0, c.byref(out), None) == 1 and not out
    assert api._new(None, 0, c.byref(out), c.byref(out)) == 1 and not out
    api._free(None)
    cli = root / "bin" / ("kfind.exe" if os.name == "nt" else "kfind")
    assert os.access(cli, os.X_OK)
    assert (
        subprocess.check_output([cli, "--version"], text=True).strip()
        == "kfind " + api.product_version
    )
    assert kfind.__version__ == api.product_version.replace("-rc.", "rc")

    def invoke(prefix, args):
        p = subprocess.run(
            [*prefix, *args], input="길을 걸었다.\n".encode(), capture_output=True
        )
        return p.returncode, p.stdout, p.stderr

    for args in [
        ["--json", "v:걷다"],
        ["--literal", "--", "absent"],
        ["--unknown"],
        ["--documents", "--version"],
        ["--check-data", "--json"],
        ["--resource-profile", "minimal", "--literal", "길"],
        ["--data-dir", "missing", "v:걷다"],
    ]:
        direct = invoke([cli], args)
        assert invoke([sys.executable, "-m", "kfind"], args) == direct, (args, direct)
        assert invoke([Path(sys.executable).parent / cli.name], args) == direct


if __name__ == "__main__":
    run()
