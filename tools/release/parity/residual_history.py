"""#1829 전후의 고정 판정과 61개 제거만 재생한다."""
import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import json
from pathlib import Path

from residual import REPORT, positions, query_modes

BASE = "5befb2f9098cfa0176e103f5d47462cbebc899587be8e51fbc987a4732cd9fad"


def reviews(rows, observed):
    result = {}
    for row in rows:
        key = row["원천"], int(row["문서"]), int(row["시작"]), int(row["끝"])
        if key in result or key not in observed or not row["근거"].strip():
            raise ValueError(f"중복, 미관측 또는 근거 누락 {key}")
        if row["자동"] not in {"본품사", "허용 동형", "표기", "구조 오귀속"}:
            raise ValueError(row)
        result[key] = row["자동"], row["근거"]
    return result


def paths(directory):
    manifest = query_modes(map(json.loads, (directory / "queries.jsonl").read_bytes().splitlines()))
    with (directory / "hits.jsonl").open("rb") as source:
        expected = positions(map(json.loads, source), manifest)
    modes = {}, {}
    with (directory / "routes.jsonl").open("rb") as source:
        for s, q, i, a, b, origins, enumeration, verification in map(json.loads, source):
            group = modes[manifest[s, q] == "forced"]
            key = s, i, a, b
            if key in group or not origins or (enumeration, verification) != ("complete", "complete"):
                raise ValueError((key, q, enumeration, verification))
            group[key] = origins
    if tuple(map(set, modes)) != expected:
        raise ValueError("상세 경로와 반환 범위 불일치")
    return modes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    for name in ("queries.jsonl", "documents.jsonl"):
        if (args.before / name).read_bytes() != (args.after / name).read_bytes():
            raise ValueError(name)
    if hashlib.sha256((args.before / "routes.jsonl").read_bytes()).hexdigest() != BASE:
        raise ValueError("판정 기준 경로 불일치")
    auto, forced = paths(args.before)
    current, tagged = paths(args.after)
    with (REPORT / "2026-12-20-residual-positions.tsv").open(encoding="utf8") as source:
        review = reviews(csv.DictReader(source, delimiter="\t"), auto)
    removed = {k for k, (label, _) in review.items() if label in {"표기", "구조 오귀속"}}
    if forced != tagged or current != {k: v for k, v in auto.items() if k not in removed}:
        raise ValueError("예상 밖의 범위 또는 분석 경로 차이")
    with (args.before / "queries.jsonl").open("rb") as source:
        queries = {s: (w, pos) for s, w, pos in map(json.loads, source)}
    counts = defaultdict(Counter)
    with args.output.open("x", encoding="utf8") as output:
        for key in sorted(auto.keys() | forced.keys()):
            s = key[0]
            count = counts[s]
            count["자동"] += key in auto
            count["지정"] += key in forced
            count["공통"] += key in auto and key in forced
            label, reason = review.get(key, ("근거 부족", "독립 원형 또는 앞뒤 결합 미확인"))
            count[label] += 1
            # 지정 후보의 원형 근거는 같은 위치의 인명 분석과 구별한다.
            forced_label = "본품사" if label == "본품사" else "근거 부족"
            row = dict(key=key, query=queries[s], reason=reason,
                       auto=[auto.get(key), label if key in auto else None],
                       forced=[forced.get(key), forced_label if key in forced else None],
                       retained=key in current or key in tagged)
            print(json.dumps(row, ensure_ascii=False), file=output)
    fields = ["자동", "지정", "공통", "본품사", "허용 동형", "구조 오귀속", "표기", "근거 부족"]
    print("원천", "원형", "품사", *fields, sep="\t")
    for s, count in counts.items():
        print(s, *queries[s], *(count[f] for f in fields), sep="\t")


if __name__ == "__main__":
    main()
