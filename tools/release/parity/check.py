"""표준 사전으로 Rust, 설치한 npm, wheel과 C ABI 결과를 UTF-8 위치에서 비교한다."""

import json
from pathlib import Path
import subprocess
import sys

import kfind.api as api


def command(*args):
    return [json.loads(line) for line in subprocess.check_output(args).splitlines()]


def origins(analysis):
    return [
        [[o["source"], o["rules"]] for o in atom["origins"]]
        for atom in analysis["atoms"]
    ]


def compare(engine, case):
    text = case["text"]
    encoded = text.encode()
    options = {k: case[k] for k in ("precise", "fuzzy", "derived") if k in case}
    source = {k: case[k] for k in ("extension", "limit") if k in case}
    source["scope"] = "comments" if case.get("comments") else "auto"
    source["details"] = True
    try:
        matcher = engine.compile(case["query"], **options)
    except api.QueryError as error:
        if "program_error" in case:
            assert error.code == 3 and str(error) == case["program_error"]
            assert error.location == {"atom_index": 7}
            return str(error)
        assert error.code == 3 and not case["query"]
        return "query"
    with matcher:
        assert "program_error" not in case
        result = matcher.search(text, **source)
        native = api._read(
            matcher._invoke(api._search, encoded, len(encoded), *api._json(**source))
        )
    assert native["progress"] == result.progress
    assert native["diagnostics"] == result.diagnostics
    hits = []
    for hit, raw in zip(result.matches, native["matches"], strict=True):
        a, b = len(text[: hit.start].encode()), len(text[: hit.end].encode())
        assert (
            (a, b)
            == (raw["start_byte"], raw["end_byte"])
            == (hit.start_byte, hit.end_byte)
        )
        assert hit.text == encoded[a:b].decode()
        assert hit.fragments == raw["fragments"] and hit.recovered == raw["recovered"]
        assert hit.details == raw["details"]
        paths = [raw["details"]["primary"], *raw["details"]["alternatives"]]
        hits.append(
            [
                [a, b],
                hit.text,
                [[s["start"], s["end"]] for s in hit.fragments],
                hit.recovered,
                list(map(origins, paths)),
            ]
        )
    return [
        result.progress["enumeration"],
        result.diagnostics["verification"],
        result.progress["precision_profile"],
        result.diagnostics["presentation_limited"],
        hits,
    ]


here = Path(__file__).parent
cases = json.loads((here / "cases.json").read_text(encoding="utf8"))
rust = command(sys.argv[1], sys.argv[2])
node = command("node", here / "node.mjs", sys.argv[3])
with api.Engine(resource_profile="standard") as engine:
    for case, r, n in zip(cases, rust, node, strict=True):
        python = compare(engine, case)
        assert r == n == python, (case, r, n, python)
print(len(cases))
