"""세 사전의 활용 표기와 교정 표기를 같은 질의로 따로 재생한다."""
import argparse
import csv
import json
import re
import subprocess
from collections import Counter, defaultdict
from pathlib import Path

# 고정 원천의 활용란 표기 오류를 표제어 및 다른 활용과 대조한 교정표.
# 원문 행을 먼저 채점하고, 교정 결과도 같은 행 번호로 기록한다.
CORRECTIONS = {
    ("뜻깊다", "뜯깊었"): "뜻깊었",
    ("삐뚤삐뚤하다", "삐뚤빼뚤하였"): "삐뚤삐뚤하였",
    ("고폐되다", "고폐뙤었"): "고폐되었",
    ("꿉실대다", "꿉씰대었"): "꿉실대었",
    ("뒤얽히다", "뒤얽히였"): "뒤얽히었",
    ("몰아치다", "모라치었"): "몰아치었",
    ("몰이하다", "모리하였"): "몰이하였",
    ("묵배하다", "묵배해였"): "묵배하였",
    ("불러내다", "블러내었"): "불러내었",
    ("쌔근팔딱이다", "쌔근발딱였"): "쌔근팔딱였",
    ("쌔근팔딱이다", "쌔근발딱이었"): "쌔근팔딱이었",
    ("졸아들다", "조라들었"): "졸아들었",
    ("찢어지다", "찌저지었"): "찢어지었",
    ("희끈대다", "히끈대었"): "희끈대었",
}


def forms(records):
    sources = defaultdict(set)
    for row in records:
        if row["lexical_status"] != "일반어" or row["pos"] not in ("VV", "VA"):
            continue
        lemma = row["lemma"]
        query = ("v:" if row["pos"] == "VV" else "adj:") + lemma
        for form in row["conjugations"].split("|"):
            if form.endswith(("아", "어", "여")) and re.fullmatch("[가-힣]+", lemma + form):
                # 모음으로 끝나는 진단형에 종성 ㅆ을 더한다.
                past = form[:-1] + chr(ord(form[-1]) + ord("았") - ord("아"))
                sources[query, past].add(row["source"][0] + row["source_id"])
    for (query, past), ids in sorted(sources.items()):
        correction = CORRECTIONS.get((query.split(":")[1], past))
        for tail in ("더라면야", "다고까지", "다고까지는", "다고까지도"):
            yield query, past + tail, sorted(ids), correction and correction + tail


def evaluate(args, rows, out, counts):
    data = "".join(json.dumps(dict(index=i, query=q, text=t), ensure_ascii=False) + "\n"
                   for i, q, t, _, _ in rows)
    proc = subprocess.run([args.upgrade, args.resources, "audit"], input=data.encode(),
                          stdout=subprocess.PIPE, check=True)
    pending = {(i, p): (q, t, ids, corrected) for i, q, t, ids, corrected in rows
               for p in (False, True)}
    for result in map(json.loads, proc.stdout.splitlines()):
        index, precise = result[:2]
        query, text, ids, corrected = pending.pop((index, precise))
        hits = [h[0] for h in result[6]]
        expected = [[0, len(text.encode())]]
        complete = result[2:4] == ["complete", "complete"]
        counts[corrected, complete, hits == expected] += 1
        print(json.dumps([index, precise, query, text, ids, corrected, expected, hits,
                          result[2:6], result[6]], ensure_ascii=False), file=out)
    if pending:
        raise ValueError(f"응답 누락 {len(pending)}건")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upgrade")
    parser.add_argument("resources")
    parser.add_argument("records", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    counts = Counter()
    rows, corrections = [], []
    with args.records.open(encoding="utf-8") as source, args.output.open("x", encoding="utf-8") as out:
        for i, (q, text, ids, fixed) in enumerate(forms(csv.DictReader(source, delimiter="\t"))):
            rows.append((i, q, text, ids, False))
            if fixed:
                corrections.append((i, q, fixed, ids, True))
            if len(rows) == 8000:
                evaluate(args, rows, out, counts)
                rows.clear()
        for batch in (rows, corrections):
            if batch:
                evaluate(args, batch, out, counts)
    print("교정 여부, 검증 완료, 전체 범위 일치", counts)


if __name__ == "__main__":
    main()
