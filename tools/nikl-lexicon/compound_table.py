"""검토된 관계만 연결형 순으로 배포한다."""
import argparse
import csv
import re
from pathlib import Path

TABLE = Path("data/rules/compound-verbs.tsv")


def render(rows):
    entries = {}
    for r in rows:
        first, link, head, alt = (r[k] for k in ("first", "link", "head", "alternation"))
        key = link, first, head
        if (key in entries or not r["reason"].strip()
                or not re.fullmatch("[가-힣]+다", first)
                or not re.fullmatch("[가-힣]+다", head)
                or not re.fullmatch("[가-힣]+[아어여]", link)
                or alt not in {"Regular", "DToL", "ReuDoubleL", "DropS", "BToWo"}
                or (r["group"], r["source"]) != ("1716", "MeCab:VV")
                and not (r["group"] == "B" and re.fullmatch(r"stdict:\d+:\d+", r["source"]))):
            raise ValueError(key)
        entries[key] = f'    Compound::new("{first}", "{link}", "{link}{head}", LexicalAlternation::{alt}),'
    return "\n".join(["// tools/nikl-lexicon/compound_table.py",
                      f"static COMPOUNDS: [Compound; {len(entries)}] = [",
                      *(entries[k] for k in sorted(entries)), "];", ""])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    with TABLE.open(encoding="utf8") as stream:
        data = render(csv.DictReader(stream, delimiter="\t"))
    target = TABLE.with_suffix(".rs")
    if args.check:
        if target.read_text() != data:
            raise SystemExit("compound-verbs.tsv와 배포 표가 다릅니다.")
    else:
        target.write_text(data)
