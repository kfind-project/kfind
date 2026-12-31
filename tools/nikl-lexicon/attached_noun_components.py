"""앞 명사에 붙여 쓰는 명사의 성분 구간을 고정 사전에서 재생성한다."""

import argparse
from collections import defaultdict
from pathlib import Path
import sys

from audit_bound_nominal_suffixes import aligned_mecab_nouns
from nominal_boundaries import entries, normalize_headword
from surname_components import TABLE


def attached_noun(items, sense_id):
    matches = []
    for item in items:
        info = item.find("word_info")
        for group in info.findall("pos_info"):
            if group.findtext("pos") != "명사":
                continue
            for sense in group.iter("sense_info"):
                if sense.findtext("sense_code") != sense_id:
                    continue
                if (sense.findtext("sense_grammar_info/grammar") != "일부 명사 뒤에 붙어"
                        or not any("앞말에 붙여 쓴다" in (note.text or "")
                                   for note in info.findall("study_info/study_def"))):
                    raise ValueError("선행 명사 결합 조건을 확인하세요.")
                word, _ = normalize_headword(info.findtext("word"))
                origin = info.findtext("original_language_info/original_language")
                if not word or not origin:
                    raise ValueError("명사 표기와 원어를 확인하세요.")
                matches.append((word, origin))
    if len(matches) != 1:
        raise ValueError("대상 명사의 뜻을 하나로 확정할 수 없습니다.")
    return matches[0]


def components(items, nouns, tail, origin):
    words = defaultdict(set)
    for item in items:
        info = item.find("wordInfo")
        raw = info.findtext("word", "")
        if not raw.endswith("-" + tail) or item.findtext("senseInfo/pos") != "명사":
            continue
        base = raw.removesuffix("-" + tail)
        if not base or not all("가" <= char <= "힣" for char in base):
            continue
        parts = info.findall("original_language_info/original_language")
        if parts and (parts[-1].text or "").endswith(origin):
            words[base + tail].add(item.findtext("target_code"))
    existing = aligned_mecab_nouns(nouns, tail, words)
    final = "T" if (ord(tail[-1]) - ord("가")) % 28 else "F"
    for word in sorted(words.keys() - existing):
        code = min(words[word], key=int)
        yield (f"{word},0,0,0,NNG,opendict:{code},{final},{word},Compound,NNG,NNG,"
               f"{word.removesuffix(tail)}/NNG/*+{tail}/NNG/*\n")


def regenerate(table, cache, nouns):
    # 표준국어대사전 485883의 직무·직위 명사 용법.
    tail, origin = attached_noun(entries(cache, "stdict"), "594415")
    lines = table.splitlines(keepends=True)
    indices = [i for i, line in enumerate(lines)
               if ",NNG,opendict:" in line and line.rstrip().endswith(f"+{tail}/NNG/*")]
    if not indices or len(indices) != indices[-1] - indices[0] + 1:
        raise ValueError("붙임 명사 구간을 하나로 확정할 수 없습니다.")
    generated = list(components(entries(cache, "opendict"), nouns, tail, origin))
    if not generated:
        raise ValueError("추출한 명사 성분이 없습니다.")
    lines[indices[0]:indices[-1] + 1] = generated
    return "".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("nouns", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    original = TABLE.read_bytes()
    result = regenerate(original.decode(), args.cache, args.nouns).encode()
    if args.check:
        if result != original:
            parser.error("고정 사전의 붙임 명사 성분과 CSV가 다릅니다.")
    else:
        sys.stdout.buffer.write(result)


if __name__ == "__main__":
    main()
