"""같은 release 빌드의 CLI, Rust probe, Node, 설치된 wheel과 C ABI를 대조한다."""
import json
import subprocess
import sys
from pathlib import Path

import kfind.api as api

cases = [
    ("v:걷다", "😀 걸었다", ""),
    ("(v:걷다|v:먹다)", "먹었다", ""),
    ("(v:걷다|v:걸다)", "걸었다", ""),
    ("v:걷다 v:걷다", "걷고 걸었다", ""),
    ('"abc" v:걷다', "abc 걸었다", ""),
    ("v:퀵쀍다", "퀵쀍었다", ""),
    ("v:걷다", "걸엇다", "fuzzy"),
    ("v:걷다", "걸었다", "precise"),
    ("v:걷다", "없음", ""),
]


def check(engine, query, text, mode):
    flags = ["--" + mode] if mode else []
    cli = subprocess.run(
        ["target/release/kfind", "--resource-profile", "minimal", "--json", *flags, query],
        input=text, capture_output=True, text=True,
    )
    assert cli.returncode in (0, 1), cli.stderr
    row = json.loads(cli.stdout) if cli.stdout else {}
    rust = subprocess.check_output(["target/origin-probe", query, text, mode], text=True)
    plain, js = json.loads(subprocess.check_output(
        ["node", "scripts/origin-probe.cjs", query, text, mode]
    ))
    with engine.compile(query, **({mode: True} if mode else {})) as matcher:
        if len(sys.argv) == 3:
            options = api._json(morphology=True)
            native = api._read(matcher._invoke(api._search, *api._encode(text), *options))
            augmented = matcher.search(text, morphology=True).to_dict()
            for c, py in zip(native["matches"], augmented["matches"], strict=True):
                assert c["details"] == py["details"]
                for analysis in [c["details"]["primary"], *c["details"]["alternatives"]]:
                    for atom in analysis["atoms"]:
                        for origin in atom["origins"]:
                            view = origin.pop("morphology")
                            assert "coverage" in view and "coordinates" in view
                            assert len(view["coordinates"]["prefinals"]) == len(view["prefinals"])
                            if view["basis"] == "corrected":
                                for point in view["coordinates"]["prefinals"]:
                                    assert point["range"] is None and point["reason"] == "corrected-unmapped"
        for details in (False, True):
            raw = api._read(matcher._invoke(api._search, *api._encode(text), *api._json(details=details)))
            result = matcher.search(text, details=details).to_dict()
            assert len(raw["matches"]) == len(result["matches"]) == len(plain["matches"]) == len(js["matches"])
            for hit, py in zip(raw["matches"], result["matches"]):
                assert all(py[k] == v for k, v in hit.items())
                assert text[py["start"]:py["end"]] == py["text"]
                assert f"hit\t{py['start_byte']}\t{py['end_byte']}\n" in rust
                assert ("details" in hit) == details
            if not details:
                default = raw
    assert len(raw["matches"]) == int(text != "없음"), query
    if mode == "fuzzy":
        assert raw["matches"][0]["recovered"]
    if query == "(v:걷다|v:걸다)":
        assert len(row["alternate_analyses"]) == 1
    if raw["matches"]:
        details = raw["matches"][0]["details"]
        node = js["matches"][0]
        spans = [row, *row.get("alternate_analyses", [])]
        analyses = [details["primary"], *details["alternatives"]]
        for c, j, line in zip(analyses, [node, *node.get("alternatives", [])], spans, strict=True):
            for i, (atom, other, span) in enumerate(zip(c["atoms"], j["atoms"], line["spans"], strict=True)):
                index = (c["query_atom_indices"] or list(range(len(c["atoms"]))))[i]
                assert index == span["atom"]
                for o, n, s in zip(atom["origins"], other["origins"], span["origins"], strict=True):
                    assert o["analysis_index"] == n["analysisIndex"] == s["analysis_index"]
                    assert o["rules"] == n["rulePath"] == s["rules"]
                    for key in ("lemma", "pos", "source"):
                        assert n.get(key) == s[key]
                    if len(sys.argv) == 3:
                        assert o == s
                        assert o["fine_pos"] == n["finePos"]
                        fine = "".join(word.title() for word in o["fine_pos"].split("-"))
                        if o["lemma"]:
                            assert "\t".join(map(str, [index, o["analysis_index"], o["lemma"], o["pos"], fine, o["source"]])) in rust
    if len(sys.argv) == 3:
        assert raw == native
    return [default, plain, raw, js, row, rust]


with api.Engine(resource_profile="minimal") as engine:
    rows = [check(engine, *case) for case in cases]
if len(sys.argv) == 3:
    previous = json.loads(Path(sys.argv[2]).read_text())
    for old, new in zip(previous, rows, strict=True):
        default, plain, raw, js, row, rust = json.loads(json.dumps(new))
        for hit in raw["matches"]:
            details = hit["details"]
            for analysis in [details["primary"], *details["alternatives"]]:
                for atom in analysis["atoms"]:
                    for origin in atom["origins"]:
                        for key in ("lemma", "pos", "fine_pos", "source"):
                            del origin[key]
        for hit in js["matches"]:
            for analysis in [hit, *hit.get("alternatives", [])]:
                for atom in analysis["atoms"]:
                    for origin in atom["origins"]:
                        del origin["finePos"]
        if row:
            for analysis in [row, *row.get("alternate_analyses", [])]:
                for span in analysis["spans"]:
                    for origin in span["origins"]:
                        del origin["fine_pos"]
        assert old == [default, plain, raw, js, row, rust]
Path(sys.argv[1]).write_text(json.dumps(rows, ensure_ascii=False), encoding="utf8")
