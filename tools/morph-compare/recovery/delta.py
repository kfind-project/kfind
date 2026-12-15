"""고정 입력별 검색 차이와 복구 비용을 집계한다."""

import hashlib
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])
modes = ("off", "exploratory", "high-recall")


def lines(path):
    return [json.loads(line) for line in path.read_bytes().splitlines()]


def key(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False)


def paired(a, b, universe):
    return [len(a & b), len(a - b), len(b - a), len(universe - (a | b))]


gold = Path("target/gold.jsonl")
digest = hashlib.sha256(gold.read_bytes()).hexdigest()
cases = [case for doc in lines(gold) for case in doc["cases"]]
natural = []
for mode in ("smart", "fuzzy", "recall"):
    rows = lines(root / f"natural-{mode}.jsonl")
    if len(rows) != len(cases):
        raise ValueError(mode)
    for i, (sha, name, index, result) in enumerate(rows):
        if (sha, name, index) != (digest, mode, i):
            raise ValueError(i)
    natural.append([r[3] for r in rows])
for a, b in ((0, 1), (0, 2), (1, 2)):
    changed, order, added, removed = [], [], set(), set()
    for i, (left, right) in enumerate(zip(natural[a], natural[b], strict=True)):
        if left == right:
            continue
        if left | {"hits": sorted(left["hits"], key=key)} == right | {"hits": sorted(right["hits"], key=key)}:
            order.append(i)
            continue
        changed.append(i)
        expected = {tuple(h["span"]) for h in cases[i]["gold"]}
        x, y = [{tuple(h["span"]) for h in r["hits"]} for r in (left, right)]
        added.update((i, s) for s in y - x - expected)
        removed.update((i, s) for s in x - y - expected)
    print("natural", a, b, len(changed), "order", len(order), "new FP", len(added), "lost FP", len(removed))
    print("IDs", changed if a else sorted(added))

for name in ("ksl-original", "ksl-corrected", "hard-negatives"):
    path = (Path("target/intbase") if name.startswith("ksl") else Path("tools/morph-compare")) / (name + ".jsonl")
    data = {r["id"]: r for r in lines(path)}
    positives = {i for i, c in data.items() if c["expected"]}
    hits, errors, costs, evidence = [], [], [], []
    for mode in modes:
        report = json.loads((root / f"{name}-{mode}.json").read_text())
        rows = {r["id"]: r for r in report["results"]}
        if (rows.keys() != data.keys() or len(rows) != len(report["results"])
                or report["fixture_sha256"] != hashlib.sha256(path.read_bytes()).hexdigest()):
            raise ValueError(name)
        hits.append({i for i in positives if dict(byte_start=data[i]["gold_byte_start"],
                     byte_end=data[i]["gold_byte_end"]) in rows[i]["spans"]})
        errors.append({i for i in data.keys() - positives if rows[i]["spans"]})
        adjusted = {i for i in errors[-1] if not data[i].get("contract_expected")}
        evidence.append({i: [r[k] for k in ("cores", "spans", "recoveries")]
                         for i, r in rows.items()} if mode != "off" else None)
        times = sorted(r["latency_ms"] for r in rows.values())
        costs.append(sum(times))
        extra = len(hits[-1] - hits[0])
        print(name, mode, len(hits[-1]), len(errors[-1]), "new FP", len(errors[-1] - errors[0]),
              "adjusted FP", len(adjusted),
              "compile", round(sum(r["compilation_ms"] for r in rows.values()), 3) if mode != "off" else None,
              "verify", round(sum(r["latency_ms"] - r["compilation_ms"] for r in rows.values()), 3) if mode != "off" else None,
              "p50/95/99", [round(times[int((len(times)-1)*p)], 4) for p in (.5,.95,.99)],
              "anchors", sum(r["recovery_diagnostics"]["anchor_hits"] for r in rows.values()) if mode != "off" else None,
              "per extra", round((costs[-1]-costs[0])/extra, 4) if extra else None)
    print("paired", paired(hits[1], hits[2], positives))
    for i in sorted(data):
        if evidence[1][i] != evidence[2][i]:
            print(i, i in hits[1], i in hits[2], [r["rule_id"] for r in evidence[2][i][2]])

records = lines(root / "git.jsonl")
groups = {}
for mode in ("smart", "fuzzy", "recall"):
    sample = [r for r in records if r["policy"] == mode]
    groups[mode] = {(r["id"], r["profile"], r["version"], r["query"]):
                    (r["status"], r["diagnostic"], r["matches"]) for r in sample}
    if len(groups[mode]) != len(sample) or not sample or groups[mode].keys() != groups["smart"].keys():
        raise ValueError("unpaired Git results")
    print("git", mode, len(sample), "rejected", [(r["id"],r["query"],r["version"]) for r in sample if r["status"]==2],
          "negative hits", sum(bool(r["matches"]) for r in sample if r["gold"] is None))
print("git differences", [k for k in groups["fuzzy"] if groups["fuzzy"][k] != groups["recall"][k]])
