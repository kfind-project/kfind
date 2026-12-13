"""Project KoLLA consensus spellings into original and corrected sentence searches."""

import csv
import json
import sys
from pathlib import Path

from kolla_consensus import read_consensus
from kolla_document_holdout import canonical
from ksl_fixture import DIGESTS, source_rows
from ksl_recovery_trace import POSITIONS


# Record, zero-based token, corrected form, positive query, same-POS control.
TARGETS = """1185 1 계속 adv:계속 갑자기
1193 0 그러니까 adv:그러니까 하지만
1195 1 때문에 n:때문 까닭
1196 5 가족이랑 n:가족 동료
1197 4 부모님들하고 n:부모님 선생님
1199 6 자꾸 adv:자꾸 벌써
1211 1 사회에서 n:사회 직장
1213 7 다르지요 adj:다르다 많다
1221 4 유익하지요 adj:유익하다 적합하다
1226 0 할머니와 n:할머니 언니
1242 6 회계사가 n:회계사 의사
1245 2 회계사 n:회계사 변호사
1271 1 제일이라고 adv:제일 가장
1273 0 원래 adv:원래 바로
1282 0 세상을 n:세상 지구
1285 6 들었던 v:들다 가다
1287 12 쌓인다 v:쌓이다 풀리다
1288 6 피로를 n:피로 고통
1290 2 똑같은 adj:똑같다 비슷하다
1292 1 번째는 n:번째 차례
1295 0 특히 adv:특히 대신
1296 9 즐길 v:즐기다 배우다
1297 1 음악이 n:음악 공연
1299 1 특징은 n:특징 장점
1307 10 풍부하게 adj:풍부하다 다양하다
1320 2 밥을 n:밥 죽
1323 4 밥을 n:밥 국
1324 2 이번 n:이번 저번
1327 6 박물관의 n:박물관 도서관
1329 1 학기에 n:학기 방학
1333 0 그런데 adv:그런데 그러나
1335 7 결정해야 v:결정하다 정하다
1339 2 비자가 n:비자 여권
1344 10 같습니다 adj:같다 비슷하다
1351 1 후회를 n:후회 실수
1354 3 바보라고 n:바보 천재
1355 10 찾는 v:찾다 잊다
1358 1 자라도 v:자라다 살다
1360 4 싶다 adj:싶다 좋다
1379 0 그러니까 adv:그러니까 그래도
1382 2 하려고 v:하다 보다
1387 2 얘기만 n:얘기 숙제
1397 0 그래서 adv:그래서 하지만
1400 3 결심했다 v:결심하다 포기하다
1405 2 오랫동안 adv:오랫동안 잠시
1407 10 특히 adv:특히 갑자기
1411 5 처음보다 n:처음 나중"""


def main(corpus, m2, variant):
    sentences, corrections, _ = read_consensus(m2)
    seen = {canonical(text) for split in DIGESTS for text in source_rows(corpus, split)[1].values()}
    for manifest in Path(__file__).parent.glob("kolla-*.tsv"):
        with manifest.open(encoding="utf-8") as stream:
            for row in csv.DictReader(stream, delimiter="\t"):
                seen.add(canonical(sentences[int(row["record"]) - 1]))
    for line in TARGETS.splitlines():
        record, token, correction, tagged, negative = line.split()
        text = sentences[int(record) - 1]
        index = int(token)
        if canonical(text) in seen or corrections[int(record), index] != correction:
            raise ValueError(line)
        seen.add(canonical(text))
        tokens = text.split(" ")
        if variant == "corrected":
            tokens[index] = correction
        elif variant != "original":
            raise ValueError(variant)
        start = sum(len(word.encode()) + 1 for word in tokens[:index])
        pos, query = tagged.split(":")
        for expected, lemma in ((True, query), (False, negative)):
            row = dict(id=f"{record}/{expected}", text=" ".join(tokens),
                       query=lemma, pos=POSITIONS[pos], expected=expected)
            if expected:
                row.update(gold_byte_start=start, gold_byte_end=start + len(tokens[index].encode()))
            print(json.dumps(row, ensure_ascii=False))


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
