"""검토된 관계만 연결형 순으로 배포한다."""
import argparse
import csv
import re
import unicodedata
from pathlib import Path

TABLE = Path("data/rules/compound-verbs.tsv")
SOURCES = {
    "1716": r"MeCab:VV",
    "B": r"stdict:\d+:\d+",
    "Inflect": r"stdict:\d+:\d+\+Inflect:\d+",
    "Supplement": r"stdict:\d+:\d+\+krdict:\d+",
}


def valid_link(first, link, group):
    if re.fullmatch("[가-힣]+[아어여]", link):
        return True
    # 받침 없는 ㅣ 어간의 ㅣ + 어 → ㅕ 축약을 원래 초성과 대조한다.
    if group != "Inflect" or not re.fullmatch("[가-힣]+", link):
        return False
    stem = unicodedata.normalize("NFD", first[:-1])
    return stem.endswith("ᅵ") and unicodedata.normalize("NFD", link) == stem[:-1] + "ᅧ"


def render(rows):
    entries = {}
    for r in rows:
        first, link, head, alt = (r[k] for k in ("first", "link", "head", "alternation"))
        key = link, first, head
        if (key in entries or not r["reason"].strip()
                or not re.fullmatch("[가-힣]+다", first)
                or not re.fullmatch("[가-힣]+다", head)
                or not valid_link(first, link, r["group"])
                or alt not in {"Regular", "DToL", "ReuDoubleL", "DropS", "BToWo"}
                or r["group"] not in SOURCES
                or not re.fullmatch(SOURCES[r["group"]], r["source"])):
            raise ValueError(key)
        constructor = "supplement" if r["group"] == "Supplement" else "new"
        entries[key] = f'    Compound::{constructor}("{first}", "{link}", "{link}{head}", LexicalAlternation::{alt}),'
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
