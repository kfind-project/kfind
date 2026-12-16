"""후행 체언과 부정 지정사 분석이 겹치는 문맥에서 동사 관형형 범위를 확인한다."""
import sys
from unicodedata import normalize

from limits import run

cases = [
    ("가다", "이어", "가는", "일"),
    ("주다", "이어", "주는", "접속 조사"),
    ("먹다", "이어", "먹는", "음식"),
    ("쓰다", "이어", "쓰는", "글"),
    ("가다", "걸어", "가는", "일"),
    ("주다", "도와", "주는", "사람"),
    ("주다", "아이는", "주는", "대로 빵을 텁석거리며 먹는다"),
    ("가다", "아이가", "가는", "대로 따라갔다"),
    ("쓰다", "아이도", "쓰는", "대로 읽었다"),
    ("보다", "이는", "보는", "사람에 따라 다르다"),
    ("사다", "학생은", "사는", "대로 보냈다"),
]
failed = 0
for q, left, target, right in cases:
    texts, expected = [], []
    for norm in ("NFC", "NFD"):
        prefix, word, head = (normalize(norm, s) for s in (left + " ", target, right))
        a = len(prefix.encode())
        for tail in ("", " " + head, " " + head + "."):
            texts.append(prefix + word + tail)
            expected.append([(a, a + len(word.encode()))])
            if tail and right.endswith("따라갔다"):
                # 따라가다의 후행 동사도 같은 문장에서 검색된다.
                start = len((prefix + word + " " + normalize(norm, "대로 따라")).encode())
                expected[-1].append((start, start + len(normalize(norm, "갔다").encode())))
    status, hits, _ = run(q, texts, *sys.argv[1:])
    assert status in (0, 1)
    for i, goal in enumerate(expected, 1):
        got = [(a, b) for a, b, _ in hits.get(i, [])]
        if got != goal:
            print(q, texts[i-1], goal, got)
            failed += 1
print(len(cases) * 6, failed)
sys.exit(bool(failed))
