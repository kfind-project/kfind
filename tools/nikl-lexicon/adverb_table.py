"""배포용 부사 어기와 용언의 결합을 검증하고 검색 표를 생성한다."""

import argparse
import csv
import re
from pathlib import Path


RULES = Path(__file__).resolve().parents[2] / "data/rules"
TABLE = RULES / "nikl-adverb-predicate-components.tsv"
OUTPUT = TABLE.with_suffix(".rs")
FIELDS = ["base", "suffix", "pos", "source", "decision"]
ORDER = {
    ("거리다", "VV"): "GEORIDA",
    ("대다", "VV"): "DAEDA",
    ("되다", "VV"): "DOEDA",
    ("되다", "VA"): "DOEDA_ADJECTIVE",
    ("이다", "VV"): "IDA_VERB",
    ("하다", "VV"): "HA_VERB",
    ("하다", "VA"): "HA_ADJECTIVE",
}
REF = r"[1-9][0-9]*(?:\.[1-9][0-9]*)?"


def render(rows):
    groups = {}
    seen = set()
    for number, row in enumerate(rows, 2):
        if len(row) != len(FIELDS):
            raise ValueError(f"{number}행의 열 수가 다릅니다.")
        base, suffix, pos, source, decision = row
        form = suffix, pos
        if not re.fullmatch("[가-힣]+", base) or form not in ORDER:
            raise ValueError(f"{number}행의 어기 또는 결합이 잘못되었습니다.")
        if decision != "accepted" or not re.fullmatch(
            rf"(stdict|krdict|opendict):{REF}>{REF}", source
        ):
            raise ValueError(f"{number}행의 채택 근거를 확인하세요.")
        evidence = base, form, source
        if evidence in seen:
            raise ValueError(f"{number}행의 근거가 중복됩니다.")
        seen.add(evidence)
        groups.setdefault(base, set()).add(form)
    if not groups:
        raise ValueError("부사 결합이 없습니다.")
    # 완성형 한글은 64자씩 UTF-8의 첫 두 바이트를 공유한다.
    starts = [0] * ((ord("힣") - ord("가")) // 64 + 2)
    ends = [[0] * 4 for _ in range(len(starts) - 1)]
    for base in groups:
        index = (ord(base[0]) - ord("가")) // 64
        starts[index + 1] += 1
        encoded = base.encode("utf-8")
        # 둘째 음절의 256자 구간에 따라 끝 바이트 마스크를 나눈다.
        group = (ord(base[1]) >> 8) & 3 if len(base) > 1 else 0
        ends[index][group] |= 1 << ((encoded[-1] + len(encoded)) % 64)
    for i in range(1, len(starts)):
        starts[i] += starts[i - 1]
    if len(ORDER) > 8:
        raise ValueError("접미사 결합이 8비트 범위를 초과합니다.")
    keys = sorted(groups)
    masks = [
        sum(1 << bit for bit, form in enumerate(ORDER) if form in groups[key])
        for key in keys
    ]
    lines = [
        "// tools/nikl-lexicon/adverb_table.py",
        "AdverbTable {",
        "    starts: [" + ", ".join(map(str, starts)) + "],",
        "    ends: [" + ", ".join(map(str, ends)) + "],",
        "    masks: &[" + ", ".join(map(str, masks)) + "],",
        "    suffixes: &[",
    ]
    used = set(masks)
    for mask in range(max(used) + 1):
        refs = ", ".join(
            "&" + name for bit, name in enumerate(ORDER.values())
            if mask in used and mask & (1 << bit)
        )
        lines.append(f"        &[{refs}],")
    lines.extend(["    ],", "    entries: &["])
    for base in keys:
        lines.append(f'        "{base}",')
    return ("\n".join(lines) + "\n    ],\n}\n").encode("utf-8")


def generate(table, output, check):
    with table.open(encoding="utf-8", newline="") as stream:
        rows = csv.reader(stream, delimiter="\t", strict=True)
        if next(rows, None) != FIELDS:
            raise ValueError("부사 결합 표의 머리글을 확인하세요.")
        content = render(rows)
    if check:
        if output.read_bytes() != content:
            raise ValueError("python3 tools/nikl-lexicon/adverb_table.py 로 다시 생성하세요.")
    else:
        output.write_bytes(content)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    generate(TABLE, OUTPUT, parser.parse_args().check)
