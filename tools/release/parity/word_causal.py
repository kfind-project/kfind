"""사전 두 곳에서 독립적으로 확인한 활용으로 원인 연결형 뒤 지정사를 검사한다."""
import argparse
import csv
import json
import subprocess
import unicodedata
from collections import Counter
from pathlib import Path


def cases(records):
    by_source = {"krdict": set(), "stdict": set()}
    for row in records:
        source, pos, lemma = row["source"], row["pos"], row["lemma"]
        if source not in by_source or pos not in ("VV", "VA") or row["lexical_status"] != "일반어":
            continue
        if len(lemma) < 2 or not lemma.endswith("다"):
            continue
        final = unicodedata.normalize("NFD", lemma[-2])[-1]
        if final not in "ᆮᆸᆺᇂ":
            continue
        for form in row["conjugations"].split("|"):
            if form.endswith(("아", "어")) and form[:-1] == lemma[:-1]:
                by_source[source].add((form, pos))
    for base, pos in sorted(by_source["stdict"] & by_source["krdict"]):
        opposite = base[:-1] + ("어" if base.endswith("아") else "아")
        for valid, prefix in [(True, base + "서"), (False, opposite + "서")]:
            for nfd_host, nfd_tail in [(False, False), (True, True), (False, True)]:
                head = unicodedata.normalize("NFD", prefix) if nfd_host else prefix
                tail = unicodedata.normalize("NFD", "다") if nfd_tail else "다"
                text = head + tail
                yield base, pos, valid, text, [len(head.encode()), len(text.encode())]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("upgrade", "resources", "records", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    with args.records.open(encoding="utf-8", newline="") as source:
        rows = list(cases(csv.DictReader(source, delimiter="\t")))
    if not rows:
        raise SystemExit("두 사전의 공통 활용이 없습니다.")
    payload = "".join(json.dumps(dict(index=i, text=row[3], query="adj:이다")) + "\n"
                      for i, row in enumerate(rows))
    raw = subprocess.check_output([args.upgrade, args.resources, "audit"], input=payload.encode())
    counts = Counter()
    pending = {(i, mode) for i in range(len(rows)) for mode in (False, True)}
    with args.output.open("x", encoding="utf-8") as out:
        for result in map(json.loads, raw.splitlines()):
            index, precise = result[:2]
            pending.remove((index, precise))
            if result[2:4] != ["complete", "complete"]:
                raise SystemExit(f"미완료 응답 {index} {precise}")
            row = rows[index]
            actual = [h[0] for h in result[6]]
            if row[2]:
                key = "TP" if actual == [row[4]] else "FN"
            else:
                key = "FP" if actual else "TN"
            counts[key] += 1
            print(json.dumps([row, key, result[:-1]], ensure_ascii=False), file=out)
    print(dict(counts))
    if pending:
        raise SystemExit("응답 누락")


if __name__ == "__main__":
    main()
