"""등록된 합성 동사의 전망 인용형과 조사 경계를 독립 생성해 재생한다."""
import argparse
import json
import re
import subprocess
import unicodedata
from collections import Counter
from pathlib import Path

TABLE = Path(__file__).resolve().parents[3] / "data/rules/compound-verbs.rs"
ENTRY = re.compile(r'Compound::\w+\("([^"]+)", "([^"]+)", "([^"]+)", LexicalAlternation::(\w+)\),')


def prospective(lemma, alternation):
    stem = lemma.removesuffix("다")
    jong = (ord(stem[-1]) - ord("가")) % 28
    if alternation in ("Regular", "Ha", "ReuDoubleL"):
        return stem + ("으" if jong not in (0, 8) else "") + "리라고"
    expected, replacement, vowel = {
        "DToL": (7, 8, "으"), "DropS": (19, 0, "으"), "BToWo": (17, 0, "우")
    }[alternation]
    if jong != expected:
        raise ValueError((lemma, alternation))
    return stem[:-1] + chr(ord(stem[-1]) - jong + replacement) + vowel + "리라고"


def cases():
    table = TABLE.read_text(encoding="utf-8")
    entries = ENTRY.findall(table)
    if not entries or len(entries) != table.count("Compound::"):
        raise ValueError("합성 동사 표의 형식을 확인하세요.")
    for first, link, lemma, alt in entries:
        if not lemma.startswith(link):
            raise ValueError((link, lemma))
        head = lemma[len(link):]
        core = prospective(lemma, alt)
        # 딛다·뵙다는 모음으로 시작하는 어미를 받지 않는다.
        for tail in ("", "는", "도", "은", "를"):
            allowed = head not in ("딛다", "뵙다") and tail in ("", "는")
            for prefix in (len(core + tail), 0, 1):
                text = core + tail
                marked = text[:prefix] + unicodedata.normalize("NFD", text[prefix:])
                particle = tail if prefix == len(text) else unicodedata.normalize("NFD", tail)
                span = [[0, len(marked.removesuffix(particle).encode())]] if allowed else []
                yield first, lemma, head, tail, marked, span


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upgrade", type=Path)
    parser.add_argument("resources", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    rows = list(cases())
    data = "".join(json.dumps(dict(index=i, query="v:" + row[1], text=row[4])) + "\n"
                   for i, row in enumerate(rows))
    raw = subprocess.check_output([args.upgrade, args.resources, "audit"], input=data.encode())
    counts = Counter()
    pending = {(i, p) for i in range(len(rows)) for p in (False, True)}
    with args.output.open("x", encoding="utf-8") as out:
        for result in map(json.loads, raw.splitlines()):
            index, precise = result[:2]
            pending.remove((index, precise))
            row = rows[index]
            actual = [hit[0] for hit in result[6]]
            status = "일치" if actual == row[-1] else "차이"
            if result[2:4] != ["complete", "complete"]:
                status = "미완료"
            counts[status] += 1
            print(json.dumps([row, precise, status, result[6]], ensure_ascii=False), file=out)
    print(dict(counts))
    if pending or counts["미완료"]:
        raise SystemExit("누락 또는 미완료 응답이 있습니다.")


if __name__ == "__main__":
    main()
