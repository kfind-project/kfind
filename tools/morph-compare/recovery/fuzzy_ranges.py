"""원문과 교정문의 같은 위치를 개별 대조하고 문서 지표를 따로 집계한다."""

import hashlib
import json
import sys
from collections import Counter
from pathlib import Path


def report(path, source, cases):
    data = json.loads(path.read_bytes())
    if data["fixture_sha256"] != hashlib.sha256(source).hexdigest():
        raise ValueError(path)
    groups = {}
    if len(data["results"]) != len(cases):
        raise ValueError("결과 수 불일치")
    for case, row in zip(cases, data["results"], strict=True):
        if case["id"] != row["id"]:
            raise ValueError("순서 불일치")
        group, key, variant = case["id"].split("/")
        counts = groups.setdefault(group, Counter())
        if variant != "C":
            counts[("T" if case["expected"] == bool(row["spans"]) else "F")
                   + ("P" if row["spans"] else "N")] += 1
        start = case["gold_byte_start"]
        end = case["gold_byte_end"]
        matches = {(s["byte_start"], s["byte_end"]) for s in row["spans"]}
        cores = {(s["byte_start"], s["byte_end"]) for s in row.get("cores", [])}
        exact = (start, end) in matches
        if case["core_end"] and "cores" not in row:
            contract = None
        elif case["core_end"]:
            contract = (start, case["core_end"]) in cores
        else:
            contract = exact
        counts[variant] += exact
        if contract is None:
            counts[variant+"unknown"] += 1
        else:
            counts[variant+"contract"] += contract
        counts[variant+"extra"] += len(matches) - exact
        stages = Counter(e["stage"] for e in row.get("recovery_trace", []))
        targeted = [
            r for r in row.get("recoveries", [])
            if (r["span"]["byte_start"], r["span"]["byte_end"]) == (start, end)
        ]
        yield dict(run=path.stem, id=case["id"], exact=exact, contract=contract,
                   text_sha256=hashlib.sha256(case["text"].encode()).hexdigest(),
                   query_sha256=hashlib.sha256((case["pos"]+"/"+case["query"]).encode()).hexdigest(),
                   target=[start, end], anchors=row.get("recovery_plan_anchors"),
                   programs=row.get("recovery_programs"),
                   correction_in_window=any(case["corrected"] in r["analysis_input"] for r in targeted),
                   spans=sorted(matches), cores=sorted(cores), stages=stages,
                   diagnostics=row.get("recovery_diagnostics"), rules=[
                       [r["rule_id"], r["raw_edit"], r["supporting_rule_ids"], r["edit_cost"]]
                       for r in row.get("recoveries", [])])
    for group, counts in groups.items():
        print(path.stem, group, dict(counts), file=sys.stderr)


if __name__ == "__main__":
    fixture = Path(sys.argv[1]).read_bytes()
    rows = list(map(json.loads, fixture.splitlines()))
    for name in sys.argv[2:]:
        for result in report(Path(name), fixture, rows):
            print(json.dumps(result, ensure_ascii=False))
