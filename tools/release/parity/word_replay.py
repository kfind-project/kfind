"""고정 혼합군 원문과 교정문을 검증하고 각 빌드의 반환을 대조한다."""
import argparse
import hashlib
import json
import subprocess
from collections import Counter
from pathlib import Path

from apart_review import audit, read


def inputs(path, digest):
    with path.open("rb") as file:
        if hashlib.file_digest(file, "sha256").hexdigest() != digest:
            raise ValueError(f"{path} 입력 해시 불일치")
    return {row["index"]: row for row in read(path)}


def compare(before, after, report):
    counts = Counter()
    with report.open("x", encoding="utf-8") as out:
        for a, b in zip(read(before), read(after), strict=True):
            if a[:2] != b[:2]:
                raise ValueError("비교 순서 불일치")
            if a[:-1] == b[:-1]:
                continue
            left, right = [{tuple(h[0]) for h in r[6]} for r in (a, b)]
            if left - right and right - left:
                kind = "교체"
            elif right - left:
                kind = "추가"
            elif left - right:
                kind = "소실"
            else:
                kind = "근거" if a[6] != b[6] else "상태"
            counts[kind] += 1
            print(json.dumps([*a[:2], kind, sorted(left), sorted(right)], ensure_ascii=False),
                  file=out)
    print(report.name, dict(counts))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("corrected", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--build", action="append", nargs=3, required=True,
                        metavar=("LABEL", "UPGRADE", "RESOURCES"))
    args = parser.parse_args()
    original = inputs(args.original, "82089e23b913e742835ca6c4ca4ad17cd1e5d43fc3528b154c2f50e6fe92ec7d")
    corrected = inputs(args.corrected, "668eea16379883f490dd52ce2c9c51d6eced70c26e8cf080b259258ed8733137")
    if original.keys() != corrected.keys() or set(original) != set(range(17000)):
        raise ValueError("혼합군 ID 불일치")
    print("교정 행", sum(original[i] != corrected[i] for i in original))
    args.output.mkdir(parents=True, exist_ok=False)
    for name, path, docs in (("review-input", args.original, original),
                             ("standardized", args.corrected, corrected)):
        baseline = None
        for label, exe, resources in args.build:
            dest = args.output / f"{name}-{label}.raw"
            with path.open("rb") as source, dest.open("xb") as out:
                subprocess.run([exe, resources, "audit"], stdin=source, stdout=out, check=True)
            print(dest.name)
            audit(docs, dest)
            if baseline is None:
                baseline = dest
            else:
                compare(baseline, dest, dest.with_suffix(".diff"))


if __name__ == "__main__":
    main()
