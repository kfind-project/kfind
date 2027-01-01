"""명사 경계 대조의 입력과 실행을 연결하고 목표 밖의 범위까지 비교한다."""

import argparse
from collections import Counter
import csv
from itertools import pairwise
import json
from pathlib import Path

from location_review import rows


def targets(table):
    for word, kind, offsets, *_ in table:
        if kind == "letter":
            if len(offsets) != 1 or not "A" <= offsets <= "Z":
                raise ValueError(f"영어 자모 코드 오류: {word}")
            continue
        if kind == "particle-loan":
            # 후행 명사까지 있어야 판정할 수 있어 별도 결합 시험에서 대조한다.
            cuts = list(map(int, offsets.split(",")))
            if cuts != sorted(set(cuts)) or not 0 < cuts[0] <= cuts[-1] < len(word):
                raise ValueError(f"차용어의 조사 경계 오류: {word}")
            continue
        if kind == "numeral-prefix":
            if offsets != "-":
                raise ValueError(f"수사 접두사에 내부 경계가 있습니다: {word}")
            continue
        edges = [0, *map(int, offsets.split(",")), len(word)]
        yield word, kind, "whole", 0, len(word)
        if kind == "loan":
            for n in edges[1:-1]:
                yield word, kind, "cross", 0, n
                yield word, kind, "cross", n, len(word)
        elif kind == "phrase":
            for left, right in pairwise(edges):
                yield word, kind, "part", left, right
            for left in range(1, len(word)):
                for right in range(left + 1, len(word)):
                    if left not in edges and right not in edges and any(
                        left < cut < right for cut in edges
                    ):
                        yield word, kind, "cross", left, right
        else:
            raise ValueError(f"알 수 없는 자료 종류 {kind}")


def classify(before, after):
    if before == after:
        return "same"
    if before[2:6] != after[2:6]:
        return "diagnostic"
    if not after[6] and before[6]:
        return "removed"
    if not before[6] and after[6]:
        return "added"
    if [h[0] for h in before[6]] != [h[0] for h in after[6]]:
        return "ranges"
    if before[6] != after[6]:
        return "alternatives"
    return "details"


def compare(table, executions, detail=None):
    cases = list(targets(table))
    pending = {
        (suffix, mode, index, precise)
        for suffix in ("", "of-")
        for mode in ("replay", "derived")
        for index in range(len(cases))
        for precise in (False, True)
    }
    counts = Counter()
    extended = set()
    for key, case, before, after in executions:
        suffix, mode, index, precise = key
        if type(index) is not int or type(precise) is not bool or tuple(key) not in pending:
            raise ValueError(f"중복 또는 미등록 실행 {key}")
        pending.remove(tuple(key))
        word, kind, role, left, right = cases[index]
        text = word + ("의" if suffix else "")
        end = len(text) if right == len(word) else right
        span = [len(text[:left].encode()), len(text[:end].encode())]
        if case != dict(index=index, text=text, query=word[left:right],
                        kind=kind, role=role, span=span):
            raise ValueError(f"입력 불일치 {key}")
        for answer in (before, after):
            if (answer[:2] != [index, precise] or len(answer) != 8
                    or type(answer[1]) is not bool):
                raise ValueError(f"응답 불일치 {key}")
        change = classify(before, after)
        counts[change] += 1
        old = {tuple(h[0]) for h in before[6]}
        new = {tuple(h[0]) for h in after[6]}
        target = tuple(span)
        if role != "cross" and target in old - new:
            counts["lost-positive"] += 1
        if role == "part" and target not in old | new:
            counts["missing-part"] += 1
        if role == "cross" and target in old & new:
            counts["retained-cross"] += 1
        longer = sorted((a, b) for a, b in old - new if a == span[0] and b > span[1])
        if longer:
            counts["extended-of" if suffix else "extended"] += 1
            extended.add((text, case["query"]))
        if detail is not None and (change != "same" or (target in new) == (role == "cross")):
            print(json.dumps([key, change, longer, case, before, after], ensure_ascii=False),
                  file=detail)
    if pending:
        raise ValueError(f"누락 실행 {len(pending)}개, 첫 키 {min(pending)}")
    return dict(counts, targets=len(cases), extended_pairs=len(extended))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executions", type=Path)
    parser.add_argument("--table", type=Path,
                        default=Path("data/rules/nikl-nominal-boundaries.tsv"))
    parser.add_argument("--detail", type=Path)
    args = parser.parse_args()
    with args.table.open(encoding="utf-8") as f:
        table = csv.reader(f, delimiter="\t")
        if args.detail:
            with args.detail.open("x", encoding="utf-8") as out:
                report = compare(table, rows(args.executions), out)
        else:
            report = compare(table, rows(args.executions))
    print(json.dumps(report, sort_keys=True))


if __name__ == "__main__":
    main()
