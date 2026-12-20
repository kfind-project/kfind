"""자동 승인 변경의 보호 원장과 원천별 공개 API 대조."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import subprocess

from auto_review import cases, REPORT
from residual_review import signature
from predicate_verify import compact


def history(path, signed, attached, documents, evidence):
    rows = {tuple(key): (action, before, after)
            for key, action, _, before, after in map(json.loads, path.open())}
    for file, digest in [
        (attached, "7246b7d05ef4c2f28374c305b1b4a95bc4008e1fa538d853b0f96adeda49cfac"),
        (signed, "e571010c92f34f3d1855713c45f119032f59e47212a1265c74c69172b1e56365"),
        (documents, "13f3da114fb5f9e5e64b75476d1dcdcdd1e4042dd9242156b38b8ecea63e712a"),
        (evidence, "eaafb5c6606447d78c774af1a0a3278645015a3746e63a20f9aa6c3d77084689"),
    ]:
        if hashlib.sha256(file.read_bytes()).hexdigest() != digest:
            raise ValueError(file)
    with attached.open(encoding="utf-8-sig") as f:
        keys = [(s, mode, int(d), int(a), int(b))
                for s, _, mode, _, d, a, b in list(csv.reader(f, delimiter="\t"))[1:]]
    sources = {k[0] for k in keys}
    targets = {s: (word, "Verb" if tag == "VV" else "Adjective", "full-pos-lexicon")
               for (s, word, tag), _, _ in cases()}
    if len(keys) != 3262 or len(sources) != 12 or set(keys) != {k for k in rows if k[0] in sources}:
        raise ValueError("12개 위치 키 불일치")
    with signed.open() as f:
        next(f)
        seen = set()
        counts = Counter()
        for s, d, a, b, mode, label, _, previous, digest, _ in csv.reader(f, delimiter="\t"):
            key = s, mode, int(d), int(a), int(b)
            action, old, new = rows[key]
            if key in seen or signature(old) != digest or (label != "근거 부족" and old != new):
                raise ValueError((key, label))
            if action != "유지" and (mode != "auto" or not old
                                   or any(tuple(route[:3]) != targets[s] for route in old)):
                raise ValueError(("철회 원천 외 변경", key))
            seen.add(key)
            counts[label, action] += 1
        if seen != rows.keys():
            raise ValueError("위치 누락")
        print(counts)
    docs = list(map(json.loads, documents.open()))
    changed = {k for k, (action, _, _) in rows.items() if action != "유지"}
    overlaps = Counter()
    boundaries = set()
    with evidence.open() as f, (path.parent / "evidence.jsonl").open("x") as ledger:
        for r in map(json.loads, f):
            a, b = r["span"]
            key = r["source"], r["mode"], r["document"], a, b
            if key not in changed:
                continue
            changed.remove(key)
            doc = docs[r["document"]]
            if (hashlib.sha256(doc["text"].encode()).hexdigest() != r["sha256"]
                    or doc["ids"] != r["ids"] or rows[key][1] != r["before"] or not r["programs"]):
                raise ValueError(key)
            spans = {(x, y) for kind, _, ranges in r["comparisons"]
                     if kind != "literal" for x, y in ranges}
            if (a, b) in spans:
                relation = "전체"
            elif any(x == a for x, _ in spans):
                relation = "시작"
            elif any(x < b and a < y for x, y in spans):
                relation = "부분"
            else:
                relation = "미관측"
            overlaps[relation] += 1
            boundaries.add((r["source"], *r["boundary"]))
            print(json.dumps([key, rows[key], relation, r], ensure_ascii=False), file=ledger)
    if changed:
        raise ValueError(len(changed))
    print("기존 대조 범위", overlaps, "결합", len(boundaries))


def resources(programs, directory, old):
    def run(program):
        return subprocess.check_output([program, directory, old], text=True).splitlines()

    changes = Counter()
    sums = Counter()
    total = 0
    for a, b in zip(*map(run, programs), strict=True):
        total += 1
        full, enriched, user, word, mode, *fields = a.split("\t")
        other = b.split("\t")
        if a != b:
            if (mode != "auto" or user == "true" or full == "none"
                    or other[:6] != a.split("\t")[:6]):
                raise ValueError((a[:150], b[:150]))
            changes[full, user] += 1
            if user == "false" and "UserLexicon" not in other[8]:
                raise ValueError(word)
        if (full, enriched, user, mode, fields[0]) == ("new", "true", "none", "auto", "Smart"):
            for name, data in [("before", fields), ("after", other[5:])]:
                sums[name, "programs"] += int(data[1])
                sums[name, "origins"] += int(data[2])
                sums[name, "literal"] += "UnregisteredDaLiteralOnly" in data[4]
                if name == "after" and "UnregisteredDaLiteralOnly" not in data[4]:
                    print(word, data[3][:100])
    if total != 360 * len(list(cases())):
        raise ValueError(total)
    print(total, changes, sums)


def compare(programs, directory, path):
    def run(program):
        rows = {}
        for row in map(json.loads, subprocess.check_output(
                [program, directory, "audit"], input=path.read_bytes()).splitlines()):
            if row[2] != "RequiresMorphology" and row[2:4] != ["complete", "complete"]:
                raise ValueError(row[:4])
            rows[row[0], row[1]] = row[2:-1]
        return rows
    before, after = map(run, programs)
    inputs = {r["index"]: r["query"] for r in map(json.loads, path.open())}
    if before.keys() != after.keys() or set(before) != {(i, p) for i in inputs for p in (False, True)}:
        raise ValueError(path)
    changed = [k for k in before if before[k] != after[k]]
    if path.name == "compounds.jsonl":
        spans = {k: [hit[0] for hit in row[-1]] for k, row in after.items()}
        with (REPORT / "2026-12-20-compound-review.tsv").open() as f:
            for row in csv.DictReader(f, delimiter="\t"):
                if compact(spans, int(row["ID"][1:])) != row["F"]:
                    raise ValueError(row["ID"])
        if set(changed) != {(i, True) for i in (5304, 5305, 9096, 9097)} or any(
                inputs[i] != "따라다" or after[i, p][0] != "RequiresMorphology" for i, p in changed):
            raise ValueError(changed)
        print("합성", changed, sum(row[0] == "RequiresMorphology" for row in before.values()))
        return
    reviewed = {word for (_, word, _), _, _ in cases()}
    for index, precise in changed:
        group, mode, *_ = index.split("/")
        if group == "negative" or (group == "control" and inputs[index] not in reviewed):
            raise ValueError((index, precise))
        if mode in ("forced", "quote", "rival"):
            raise ValueError((index, precise))
        if after[index, precise][0] == "RequiresMorphology" and inputs[index] not in reviewed:
            raise ValueError(("복합 질의 거절", index))
    for precise in [False, True]:
        print("음성 반환", precise, [i for i in range(45) if after[f"negative/{i}", precise][-1]])
    print("변경", Counter((i.split("/")[1], p, after[i, p][0]) for i, p in changed))
    for (index, p), row in after.items():
        if not p and index.startswith("control/"):
            print(index, [hit[1] for hit in row[-1]])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("comparison", "signed", "attached", "documents", "evidence", "resources", "old", "compounds"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--approval", nargs=2, required=True)
    parser.add_argument("--upgrade", nargs=2, required=True)
    args = parser.parse_args()
    history(args.comparison / "positions.jsonl", args.signed, args.attached, args.documents, args.evidence)
    resources(args.approval, args.resources, args.old)
    for path in [args.comparison / "examples.jsonl", args.compounds]:
        compare(args.upgrade, args.resources, path)
