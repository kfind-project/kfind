"""두 사전에서 받침을 유지하는 모음 연결형을 대조해 Rust 표를 출력한다."""

import argparse
import csv
from collections import defaultdict
from pathlib import Path


def shared_forms(records):
    sources = defaultdict(set)
    for row in records:
        if row["source"] not in {"krdict", "stdict"} or row["lexical_status"] != "일반어":
            continue
        pos = row["pos"]
        if pos not in {"VV", "VA"} or not row["lemma"].endswith("다"):
            continue
        stem = row["lemma"][:-1]
        if not stem or not "가" <= stem[-1] <= "힣":
            continue
        # 모음 앞에서 ㄷ·ㅂ·ㅅ·ㅎ 교체 여부가 어휘에 따라 달라진다.
        if (ord(stem[-1]) - ord("가")) % 28 not in {7, 17, 19, 27}:
            continue
        for form in row["conjugations"].split("|"):
            if form in (stem + "아", stem + "어"):
                sources[form, pos].add(row["source"])
    return sorted(key for key, evidence in sources.items() if len(evidence) == 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("records", type=Path)
    args = parser.parse_args()
    with args.records.open(encoding="utf-8", newline="") as source:
        forms = shared_forms(csv.DictReader(source, delimiter="\t"))
    print("// tools/nikl-lexicon/regular_connectives.py와 고정 records.tsv로 생성한다.")
    for pos in ("VV", "VA"):
        print(f"const REGULAR_{pos}_CONNECTIVES: &[&str] = &[")
        for form, tag in forms:
            if tag == pos:
                print(f'    "{form}",')
        print("];")


if __name__ == "__main__":
    main()
