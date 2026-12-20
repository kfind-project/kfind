"""보류 원형과 대조 표기를 원문 위치와 연결한다. 문맥 판독 전의 빈도만 집계한다."""
from collections import Counter, defaultdict
import csv
import hashlib
import json
from pathlib import Path
import re
import sys


def scan(sources, precision, fresh, out):
    forms = defaultdict(set)
    with sources.open() as f:
        for key, lemma, _, _, inflections, dictionaries in map(json.loads, f):
            for word in [lemma, lemma[:-1] + "고", lemma[:-1] + "는", lemma[:-1] + "니",
                         *(row[1] for row in inflections),
                         *(form for entry in dictionaries for form in entry[5])]:
                if word:
                    forms[word].add(key)
    for word in ("가라사대 기르다 길러 그었 본떠 모자란 모자라는 모자란다 달라고 뛰쳐나가다 "
                 "붙여두었다 달려나갔다 드신 드셨던 드셔 드셨 드신다 드실까요").split():
        forms[word].add("대조")
    totals = Counter()
    with out.open("x") as result:
        for path, positions, expected in [
            (precision / "test.txt", precision / "locations.tsv",
             "e443add76e9fc84ab1baccd3069a00453191e0fe3b40a23253de8d2c99acc0bd"),
            (fresh / "hold.txt", fresh / "positions.tsv",
             "1d91d95ff333470005200b438620a612dc8ebc017de192f75758f31a5db25bde"),
        ]:
            with path.open("rb") as f:
                if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                    raise ValueError(path)
            with path.open() as text, positions.open() as ledger:
                locations = (r for r in csv.DictReader(ledger, delimiter="\t")
                             if r.get("split", "test") == "test")
                for i, line in enumerate(text, 1):
                    digest = hashlib.sha256(line.rstrip("\n").encode()).hexdigest()
                    meta = next(locations)
                    # UD 중복 제거 전 원장을 사용할 때도 같은 순서의 원문 해시만 연결한다.
                    while meta["hash"] != digest:
                        meta = next(locations)
                    for match in re.finditer("[가-힣]+", line):
                        word = match.group()
                        if word not in forms:
                            continue
                        totals[word] += 1
                        start = len(line[:match.start()].encode())
                        print(json.dumps([path.name, i, meta, word, sorted(forms[word]),
                                          start, start + len(word.encode())], ensure_ascii=False),
                              file=result)
    print(len(forms), len(totals), sum(totals.values()))


if __name__ == "__main__":
    scan(*map(Path, sys.argv[1:]))
