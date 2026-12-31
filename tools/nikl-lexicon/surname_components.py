"""표준국어대사전의 성씨와 문중 접미사로 기존 성분 CSV의 성씨 구간을 생성한다."""

import argparse
from collections import defaultdict
from pathlib import Path
import re
import sys

from nominal_boundaries import ROOT, entries

TABLE = ROOT / "data/rules/attested-nominal-compound-components.csv"
SURNAME = re.compile(r"우리나라의? 성(?:\(姓\))?의 하나\.")
COMPONENT_END = "/NNP/인명+씨/XSN/*"


def components(items):
    names = defaultdict(list)
    suffixes = []
    for item in items:
        info = item.find("word_info")
        head = info.findtext("word")
        word = re.sub(r"[0-9]+$", "", head)
        for pos in info.findall("pos_info"):
            tag = pos.findtext("pos")
            if tag == "명사" and any(
                SURNAME.match(node.text or "") for node in pos.iter("definition")
            ):
                names[word].append((head, item.findtext("target_code")))
            elif tag == "접사" and word == "-씨":
                for pattern in pos.findall("comm_pattern_info"):
                    if (pattern.findtext("grammar_info/grammar") == "인명에서 성을 나타내는 명사 뒤에 붙어"
                            and any("성씨의 가문이나 문중" in (d.text or "")
                                    for d in pattern.iter("definition"))):
                        suffixes.append(item.findtext("target_code"))

    if len(suffixes) != 1 or not names:
        raise ValueError("성씨 명사 또는 문중 접미사 근거를 확인할 수 없습니다.")
    for name, sources in sorted(names.items()):
        codes = "|".join([code for _, code in sorted(sources)] + suffixes)
        yield (f"{name}씨,0,0,0,NNP,stdict:{codes},F,{name}씨,Compound,NNP,XSN,"
               f"{name}/NNP/인명+씨/XSN/*\n")


def regenerate(table, items):
    lines = table.splitlines(keepends=True)
    indices = [i for i, line in enumerate(lines) if line.rstrip().endswith(COMPONENT_END)]
    if not indices:
        raise ValueError("성씨 구간을 찾을 수 없습니다.")
    start, stop = indices[0], indices[-1] + 1
    if stop - start != len(indices):
        raise ValueError("성씨 구간에 다른 성분이 섞였습니다.")
    lines[start:stop] = components(items)
    return "".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    original = TABLE.read_bytes()
    result = regenerate(original.decode(), entries(args.cache, "stdict")).encode()
    if args.check:
        if original != result:
            parser.error("성씨 성분과 고정 사전의 생성 결과가 다릅니다.")
    else:
        sys.stdout.buffer.write(result)


if __name__ == "__main__":
    main()
