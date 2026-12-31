"""세 사전과 mecab-ko-dic에서 규범 표기로만 연결되는 일반 부사를 추출한다."""

import argparse
import csv
import hashlib
import io
import re
from collections import defaultdict
from pathlib import Path

from nominal_boundaries import ROOT, direct_feat, entries, normalize_headword

MAG_SHA256 = "d9842fd7f1efc6398fb06c0d3b4c881571b49b91fb340017a8a688f7bd4a4785"


def redirects(heads, sources):
    # 표준국어대사전의 sense_code와 우리말샘의 target_code가 같은 뜻을 가리킨다.
    links = {source: defaultdict(set) for source in ("stdict", "opendict")}
    targets = {source: {} for source in links}
    excluded = set()
    for source, words in links.items():
        standard = source == "stdict"
        for entry in sources(source):
            word, _ = normalize_headword(entry.findtext(".//word", ""))
            for group in entry.iter("pos_info" if standard else "senseInfo"):
                if group.findtext("pos") != "부사":
                    continue
                for sense in group.iter("sense_info") if standard else [group]:
                    sid = (sense.findtext("sense_code") if standard
                           else entry.findtext("target_code"))
                    definition = sense.findtext("definition", "")
                    pointer = (definition.startswith("→") if standard
                               else "⇒규범 표기" in definition)
                    if not pointer:
                        excluded.add(word)
                        targets[source][sid] = word
                        continue
                    if word not in heads:
                        continue
                    ids = re.findall(r"<sense_no>([0-9]+)</sense_no>",
                                     sense.findtext("definition_original", ""))
                    if not sid or len(ids) != 1:
                        excluded.add(word)
                        continue
                    words[word].add((sid, ids[0]))
    for entry in sources("krdict"):
        if direct_feat(entry, "partOfSpeech") == "부사":
            word = direct_feat(entry.find("Lemma"), "writtenForm")
            excluded.add(normalize_headword(word)[0])
    for word in sorted(heads - excluded):
        pairs = links["stdict"].get(word)
        if not pairs or pairs != links["opendict"][word]:
            continue
        if all(targets["stdict"].get(target) not in (None, word)
               and targets["stdict"][target] == targets["opendict"].get(target)
               for _, target in pairs):
            yield word, "|".join(f"{sid}>{target}" for sid, target in sorted(pairs))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("mag", type=Path)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--output", type=Path,
                        default=ROOT / "data/rules/nikl-adverb-redirects.tsv")
    args = parser.parse_args()
    if hashlib.sha256(args.mag.read_bytes()).hexdigest() != MAG_SHA256:
        raise ValueError("MAG.csv 판본 불일치")
    with args.mag.open(encoding="utf-8", newline="") as stream:
        heads = {row[0] for row in csv.reader(stream) if row[4] == "MAG"}
    result = list(redirects(heads, lambda name: entries(args.cache, name)))
    stream = io.StringIO()
    writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
    writer.writerow(["표제어", "뜻번호>규범표기뜻번호"])
    writer.writerows(result)
    data = stream.getvalue().encode("utf-8")
    if args.check:
        if args.output.read_bytes() != data:
            raise ValueError("부사 규범 표기 연결 불일치")
    else:
        args.output.write_bytes(data)
    print(len(heads), len(result))


if __name__ == "__main__":
    main()
