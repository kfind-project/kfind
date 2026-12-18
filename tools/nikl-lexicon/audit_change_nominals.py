"""우리말샘에서 -화(化)로 분절된 일반어 명사를 추출한다."""

import argparse
import csv
import re
from collections import defaultdict
from pathlib import Path

from audit_doeda_hosts import OPENDICT_SHA256, load_catalog_records


def records(entry):
    info = entry.find("wordInfo")
    if info is None or info.findtext("word_unit") != "어휘":
        return
    match = re.fullmatch("([가-힣]+)-화", info.findtext("word", ""))
    if not match:
        return
    origins = info.findall("original_language_info")
    if not origins or origins[-1].findtext("original_language") != "化":
        return
    for sense in entry.findall("senseInfo"):
        if sense.findtext("pos") == "명사" and sense.findtext("type") == "일반어":
            yield match[1], entry.findtext("target_code")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ["opendict", "cache-dir", "mecab"]:
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    known = set()
    for path in args.mecab.glob("*.csv"):
        with path.open(encoding="utf-8", newline="") as stream:
            known.update(row[0] for row in csv.reader(stream) if row[4] in {"NNG", "NNP"})
    sources = defaultdict(set)
    for base, ref in load_catalog_records(
        "opendict", args.opendict, OPENDICT_SHA256, "item", records, args.cache_dir
    ):
        if base not in known and base + "화" not in known:
            sources[base].add(ref)
    print("// 우리말샘 일반어 명사의 -화(化) 분절과 뜻풀이 번호.")
    print("&[")
    for base, refs in sorted(sources.items()):
        print(f'    "{base}화", // {",".join(sorted(refs))}')
    print("]")


if __name__ == "__main__":
    main()
