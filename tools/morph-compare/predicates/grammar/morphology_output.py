"""기존 CLI 출력과 선택 근거의 전체 원문·합성 관계 회귀 비교."""
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess
import sys

from freeze import read

identical = sys.argv[-1] == "--identical"
binary, audit, baseline, controls, output, *reference = map(Path, sys.argv[1:-1] if identical else sys.argv[1:])
if identical and len(reference) != 1:
    raise ValueError("--identical 비교에는 기준 실행 파일이 필요합니다")
output.mkdir()
data = audit / "pred-data"


def search(query, texts=None, source=None):
    args = [binary, "--raw", "--threads", "1", "--json", "--data-dir", data, query]
    if source:
        args.append(audit / source / "hold.txt")
    body = None if source else ("\n".join(texts) + "\n").encode()
    plain, extra = [
        subprocess.run([*args, *options], input=body, capture_output=True)
        for options in ([], ["--morphology"])
    ]
    assert plain.returncode == extra.returncode in (0, 1), (query, plain.stderr, extra.stderr)
    assert plain.stderr == extra.stderr
    if source:
        assert plain.stdout == (baseline / source / (query[2:] + ".jsonl")).read_bytes(), query
    results = defaultdict(list)
    counts = Counter()
    previous = None
    if reference and (source or identical):
        original = subprocess.run([reference[0], *args[1:], "--morphology"], input=body, capture_output=True)
        assert original.returncode == plain.returncode and original.stderr == plain.stderr
        if identical and original.stdout != extra.stdout:
            raise ValueError(("형태 상세 출력 차이", source, query))
        if source:
            previous = iter(original.stdout.splitlines())
    for left, right in zip(plain.stdout.splitlines(), extra.stdout.splitlines(), strict=True):
        row = json.loads(right)
        if previous is not None:
            old = json.loads(next(previous))
            paths = iter(o["morphology"] for a in [old, *old.get("alternate_analyses", [])]
                         for s in a["spans"] for o in s["origins"])
        for analysis in [row, *row.get("alternate_analyses", [])]:
            for span in analysis["spans"]:
                evidence = []
                for origin in span["origins"]:
                    view = origin.pop("morphology")
                    evidence.append(view)
                    if previous is not None:
                        prior = next(paths)
                        for field in ("basis", "alternation", "appliedChanges", "prefinals", "ending", "auxiliaries"):
                            assert prior[field] == view[field], (query, field)
                        for c in prior["compound"]:
                            assert any(all(candidate[k] == x for k,x in c.items()) for candidate in view["compound"])
                        if not prior["compound"]:
                            assert all(c["evidence"]=="verified" for c in view["compound"])
                        for c in view["compound"]:
                            counts["relation", c["position"], c["evidence"]] += 1
                        for field in ("compound", "inflection", "auxiliaries"):
                            before, after = prior["coverage"][field], view["coverage"][field]
                            counts[field, before, after] += 1
                            assert before != "complete" or after == before, (query, row["line"], origin, view)
                        for point in [*view["coordinates"]["prefinals"],view["coordinates"]["ending"]]:
                            if point:
                                counts["location",point["status"]] += 1
                        counts["following",bool(view["following"])] += 1
                    for key, status in view["coverage"].items():
                        if key != "reasons":
                            counts[key, status] += 1
                if analysis is row:
                    results[row["line"]].append((span["token"], evidence))
        assert row == json.loads(left), (query, row["line"])
        if previous is not None:
            assert next(paths,None) is None
    assert previous is None or next(previous,None) is None
    return results, counts


def control(group):
    query, rows = group
    hits, _ = search(query, [r["input"] for r in rows])
    summary = Counter()
    for i, row in enumerate(rows, 1):
        spans = ",".join(f"{s['start']}-{s['end']}" for s, _ in hits[i]) or "-"
        expected = row["expected"]
        if row["role"] == "relation":
            assert f"0-{len(row['input'].encode())}" in spans.split(","), (query, row, spans)
            summary["relation", True] += 1
        if expected not in ("?", "-") and row["role"] in ("first", "whole", "outside"):
            summary[row["role"], spans == expected] += 1
            if spans != expected:
                assert row["actual"] == spans, row
    return summary


def corpus(job):
    source, query = job
    hits, counts = search("v:" + query, source=source)
    for row in sampled[source, query]:
        row["evidence"] = [item for item in hits[int(row["line"])] if item[0]["start"] == int(row["a"])]
    return counts


relations = re.findall(r'Compound::\w+\("([^"]+)", "([^"]+)", "([^"]+)"', Path("data/rules/compound-verbs.rs").read_text())
assert len(set(relations)) == len(relations) == 710
groups = defaultdict(list)
for row in read(controls):
    groups[row["query"]].append(row)
assert sum(map(len, groups.values())) == 30070
for first, _, whole in relations:
    groups["v:" + first].append(dict(input=whole, expected="?", role="relation"))

ledger = list(read(audit / "aligned-status.tsv"))
sampled = defaultdict(list)
for row in ledger:
    sampled[row["source"], row["query"]].append(row)
with ThreadPoolExecutor(5) as pool:
    print(sum(pool.map(control, groups.items()), Counter()), flush=True)
    totals = Counter()
    for source in ("written", "dictionary", "speech"):
        jobs = [(source, q["lemma"]) for q in read(audit / source / "queries.tsv")]
        assert len(jobs) == 1121
        for counts in pool.map(corpus, jobs):
            totals.update(counts)
        print(source, totals, flush=True)
assert len(ledger) == 6000 and all("evidence" in r for r in ledger)
with (output / "ledger.jsonl").open("x") as stream:
    for row in ledger:
        print(json.dumps(row, ensure_ascii=False), file=stream)
