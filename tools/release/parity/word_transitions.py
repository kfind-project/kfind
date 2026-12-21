"""단일 어절 전이표의 전체 UTF-8 범위와 경계 침범을 검사한다."""
import argparse
import csv
import json
import subprocess
import tempfile
import unicodedata
from collections import Counter
from pathlib import Path

from apart_review import read

TABLE = Path(__file__).with_suffix(".tsv")
PREFIX = {"동사": "v:", "명사": "n:", "대명사": "pro:", "보조": "aux:"}


def cases(full):
    with TABLE.open(encoding="utf-8") as source:
        for row in csv.DictReader(source, delimiter="\t"):
            pos, lemma = row["품사"], row["기본형"]
            tagged = PREFIX[pos] + lemma
            queries = [tagged, lemma] if full and pos != "보조" else [tagged]
            for query in queries:
                forms = [(k, row[k]) for k in ("허용", "불허", "보류") if row[k] != "-"]
                if full:
                    forms.extend(("경계", row["허용"] + tail) for tail in ("A", "1", "_", "지갑"))
                for kind, word in forms:
                    variants = [word]
                    if full:
                        variants += [unicodedata.normalize("NFD", word),
                                     word[0] + unicodedata.normalize("NFD", word[1:])]
                    for marked in dict.fromkeys(variants):
                        head, _, tail = marked.partition("|")
                        form = head + tail
                        # 관형형 뒤의 별도 어절은 원문 좌표 확인에만 사용한다.
                        prefix = "문장 " if full else ""
                        text = prefix + form + (" 음식" if row["전이"] == "과거+관형" else ".")
                        expected = [[len(prefix.encode()), len((prefix + head).encode())]]
                        yield row["전이"], query, text, kind, expected, pos, row["근거"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upgrade")
    parser.add_argument("resources")
    parser.add_argument("output", type=Path)
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    rows = list(cases(args.full))
    counts = Counter()
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "audit.jsonl"
        data = "".join(json.dumps(dict(index=i, query=q, text=t), ensure_ascii=False) + "\n"
                       for i, (_, q, t, *_) in enumerate(rows))
        with path.open("wb") as raw:
            subprocess.run([args.upgrade, args.resources, "audit"], input=data.encode(),
                           stdout=raw, check=True)
        pending = {(i, p) for i in range(len(rows)) for p in (False, True)}
        with args.output.open("x", encoding="utf-8") as out:
            for result in read(path):
                index, precise = result[:2]
                pending.remove((index, precise))
                transition, query, text, kind, span, pos, evidence = rows[index]
                actual = [h[0] for h in result[6]]
                expected = span if kind == "허용" else [] if kind != "보류" else None
                status = "보류" if expected is None else "일치" if expected == actual else "차이"
                # 체언 뒤의 이가 주격 조사로도 소비되면 그 짧은 후보를 별도 판독한다.
                if pos == "명사" and expected == [] and actual and all(
                    start == span[0][0] and end < len(text.encode()) - 1 for start, end in actual
                ):
                    status = "부분 반환"
                if result[2:4] != ["complete", "complete"]:
                    status = "미완료"
                counts[status] += 1
                print(json.dumps([transition, query, text, kind, precise, expected, actual,
                                  status, result[6], evidence], ensure_ascii=False), file=out)
        if pending:
            raise ValueError(f"응답 누락 {len(pending)}건")
    print(dict(counts))
    if counts["차이"] or counts["미완료"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
