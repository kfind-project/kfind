"""표준국어대사전의 어근 정의와 -하다 분절을 교차 검증한다."""

import argparse
import csv
from collections import defaultdict
from pathlib import Path

from audit_doeda_hosts import STDICT_SHA256, hosts, load_catalog_records, normalize_headword


def records(entry):
    for host, reference in hosts(entry, "stdict", "하다"):
        yield host, "predicate", reference.split(":")[1]
    info = entry.find("word_info")
    if info is None:
        return
    root, _ = normalize_headword(info.findtext("word", ""))
    for pos in info.findall("pos_info"):
        if pos.findtext("pos") != "품사 없음":
            continue
        for definition in pos.iter("definition"):
            text = definition.text or ""
            if text.startswith("‘") and text.endswith("’의 어근."):
                word = text[1:].removesuffix("’의 어근.").rstrip("0123456789")
                if word == root + "하다":
                    yield root, "root", entry.findtext("target_code")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ["stdict", "cache-dir", "mecab"]:
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    known = set()
    for name in ["NNG.csv", "XR.csv"]:
        with (args.mecab / name).open(encoding="utf-8", newline="") as stream:
            known.update(row[0] for row in csv.reader(stream))
    sources = defaultdict(lambda: defaultdict(set))
    for word, kind, reference in load_catalog_records(
        "stdict", args.stdict, STDICT_SHA256, "item", records, args.cache_dir
    ):
        if word not in known:
            sources[word][kind].add(reference)
    print("// 표준국어대사전 어근과 -하다 파생 용언의 표제어 번호.")
    print("&[")
    for word, refs in sorted(sources.items()):
        if refs["root"] and refs["predicate"]:
            roots = ",".join(sorted(refs["root"]))
            predicates = ",".join(sorted(refs["predicate"]))
            print(f'    "{word}", // {roots} / {predicates}')
    print("]")


if __name__ == "__main__":
    main()
