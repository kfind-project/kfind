"""성분 자료를 탑재한 release natural-search의 원문 경쟁 회귀."""
from unicodedata import normalize

from observe import native

CASES = [
    ("영화", "영화과 학생인 선배", []),
    ("연기", "연기과 학생", []),
    ("영화", "영화와 학생", [("영화와", False)]),
    ("사람", "사람가 많다", [("사람가", True)]),
    ("v:오다", "보았습니다", []),
    ("v:가다", "하는데", []),
    ("v:가다", "미소가 지어졌다", []),
    ("v:늘다", "느리지만", []),
    ("v:벌다", "버리지만", []),
    ("v:들다", "드리지만", []),
    ("v:늘다", "느시지만", [("느시지만", False)]),
    ("v:벌다", "버시지만", [("버시지만", False)]),
    ("v:늘다", "느디지만", [("느디지만", True)]),
    ("v:읽다", "일구었습니다", [("일구었습니다", True)]),
    ("v:내리다", "내리보니다", [("내리보니다", True)]),
    ("v:소통하다", "고통한다", [("고통한다", True)]),
    ("v:정하다", "정해야", [("정해야", False)]),
]


def verify(mode, form):
    requests = [dict(query=q, text=normalize(form, text), scope="raw", derived=False)
                for q, text, _ in CASES]
    for request, (_, _, wanted), result in zip(requests, CASES, native(mode, requests), strict=True):
        expected = [([0, len(normalize(form, word).encode())], recovered)
                    for word, recovered in wanted]
        actual = [(h["span"], h["recovered"]) for h in result["hits"]]
        if actual != expected or result["verification"] != "complete":
            raise ValueError((mode, form, request, expected, result))


if __name__ == "__main__":
    for policy in ("fuzzy", "recall"):
        for normalization in ("NFC", "NFD"):
            verify(policy, normalization)
