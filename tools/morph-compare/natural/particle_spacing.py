"""분리 조사와 원래 명사 일치의 원문 좌표 회귀."""
from unicodedata import normalize

from observe import native

CASES = [
    ("영화", "영화", " ", "를", " 봤다", True),
    ("사람", "사람", " ", "이", " 많다", True),
    ("길", "길", "  ", "로", " 갔다", True),
    ("학교", "학교", " ", "에", " 갔다", True),
    ("학교", "학교", " ", "에는", " 사람이 있다", True),
    ("학교", "학교에", " ", "는", " 사람이 있다", True),
    ("사람", "사람", " ", "가", " 많다", False),
    ("사람", "사람", " ", "이", " 영화를 봤다", False),
    ("영화", "영화", "\n", "를", " 봤다", False),
    ("영화", "영화", ", ", "를", " 봤다", False),
]


def check(policy, form):
    requests, expected = [], []
    for query, left, gap, right, rest, join in CASES:
        text = normalize(form, left + gap + right + rest)
        requests.append(dict(query=query, text=text, scope="raw", derived=False))
        core, start, end = [len(normalize(form, s).encode())
                            for s in (query, left, left + gap + right)]
        values = [([0, core], [0, start], [])]
        if join and policy == "recall":
            values.append(([0, core], [0, end], [[start, start + len(gap)]]))
        expected.append(values)
    for request, wanted, result in zip(requests, expected, native(policy, requests), strict=True):
        actual = [(a["core"], a["token"], h["edits"]) for h in result["hits"] for a in h["atoms"]]
        if actual != wanted or result["verification"] != "complete":
            raise ValueError((policy, request, wanted, result))


if __name__ == "__main__":
    for policy in ("smart", "fuzzy", "recall"):
        for form in ("NFC", "NFD"):
            check(policy, form)
