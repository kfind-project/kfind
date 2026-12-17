"""설치 wheel의 Python 문자열 위치와 C ABI 원문 바이트·상세 분석을 검증한다."""
from ast import literal_eval
from pathlib import Path
import sys
from unicodedata import normalize
import kfind.api as api
from freeze import read
from locations import boundaries, check, project

data, fixture = map(Path, sys.argv[1:])
rows = list(read(fixture))
check(fixture, 732, len(rows))
with api.Engine(resource_profile="standard", data_dir=data) as engine:
    for q in sorted({r["query"] for r in rows}):
        with engine.compile("v:"+q) as matcher:
            for r in rows:
                if r["query"] != q:
                    continue
                t = r["input"]
                ref = normalize("NFC", t)
                cuts = boundaries(ref, t)
                results = matcher.search(t, morphology=True).matches
                native = api._read(matcher._invoke(api._search, *api._encode(t),
                                                   *api._json(morphology=True)))["matches"]
                check(r, literal_eval(r["expected"]), [(h.start_byte, h.end_byte) for h in results])
                for hit, c, original in zip(results, native, matcher.search(ref, morphology=True).matches, strict=True):
                    check(r, (hit.start_byte, hit.end_byte), (c["start_byte"], c["end_byte"]))
                    check(r, (hit.start, hit.end), tuple(len(t.encode()[:i].decode()) for i in
                                                       (hit.start_byte, hit.end_byte)))
                    check(r, hit.details, c["details"])
                    check(r, project(original.details, cuts, t), hit.details)
print(len(rows))
