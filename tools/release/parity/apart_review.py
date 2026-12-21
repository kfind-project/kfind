"""혼합군의 분리 위치를 고정하고 원문이 없는 판독 원장을 대조한다."""
import argparse
import csv
import hashlib
import json
from collections import Counter
from pathlib import Path


def read(path):
    with path.open(encoding="utf-8") as source:
        for line in source:
            yield json.loads(line)


def audit(inputs, output):
    counts = Counter()
    seen = set()
    separate = set()
    for index, precise, _, _, _, _, hits, _ in read(output):
        key = index, precise
        if type(precise) is not bool or key in seen:
            raise ValueError(key)
        seen.add(key)
        doc = inputs[index]
        raw = doc["text"].encode()
        expected = set(map(tuple, doc["spans"]))
        found = set()
        for span, text, *_ in hits:
            left, right = span
            if not 0 <= left < right <= len(raw) or raw[left:right].decode() != text:
                raise ValueError((key, span))
            found.add(tuple(span))
        counts[precise, "TP"] += len(expected & found)
        counts[precise, "TN"] += int(not expected and not found)
        for kind, diff, other in (
            ("FN", expected - found, found - expected),
            ("FP", found - expected, expected - found),
        ):
            counts[precise, kind] += len(diff)
            if not precise:
                for a, b in diff:
                    if not any(c < b and a < d for c, d in other):
                        separate.add((index, kind, a, b))
    if len(seen) != 2 * len(inputs):
        raise ValueError("모드 또는 입력 누락")
    for mode in (False, True):
        print("Precise" if mode else "Smart",
              *(counts[mode, label] for label in ("TP", "FP", "FN", "TN")))
    return separate


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("ledger", type=Path)
    args = parser.parse_args()
    with args.input.open("rb") as source:
        if hashlib.file_digest(source, "sha256").hexdigest() != (
            "82089e23b913e742835ca6c4ca4ad17cd1e5d43fc3528b154c2f50e6fe92ec7d"
        ):
            raise ValueError("혼합 입력 해시 불일치")
    inputs = {doc["index"]: doc for doc in read(args.input)}
    if set(inputs) != set(range(17000)):
        raise ValueError("혼합 입력 ID 불일치")
    before = audit(inputs, args.baseline)
    after = audit(inputs, args.candidate)
    decisions = Counter()
    with args.ledger.open(encoding="utf-8") as source:
        for row in csv.DictReader(source, delimiter="\t"):
            key = int(row["행ID"]), row["차이"], int(row["시작B"]), int(row["끝B"])
            before.remove(key)
            decisions[row["판정"]] += 1
            if key in after:
                after.remove(key)
            else:
                print("분리 해소", *key)
    if before:
        raise ValueError(f"누락 위치 {len(before)}")
    print("판정", decisions)
    print("추가 분리", sorted(after))


if __name__ == "__main__":
    main()
