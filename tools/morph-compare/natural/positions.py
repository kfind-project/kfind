"""자연 원문 위치별 명사 검토 후보 v2. 출력은 검수 전 자료다."""
from collections import Counter, defaultdict
import json
import re
import sys
import unicodedata

from freeze import PAIRS, agrees, noun_cases


# 독립 검토 대상만 열거한다. 미등록 결합과 내부 출현은 판정을 보류한다.
SIMPLE = set("에서 에게 으로 까지 부터 에는 에도 은 는 이 가 을 를 과 와 의 에 로 도 만 "
             "엔 에선 한텐 에겐 까진 부턴 에서부터 에서든 에서든지 서든 서든지".split())
CHAINS = {"까지": {"가", "이", "을", "를", "는", "은"}, "만큼": {"의", "이나", "나"}}
for source in ("에서", "서", "에게서", "한테서", "부터"):
    CHAINS[source] = {"든", "든지", "이든", "이든지"}
SIMPLE.update(("부터는", "에서부턴", "에서부터는"))
WORDS = re.compile(r"\w+")
HANGUL = re.compile("[ᄀ-ᄒ][ᅡ-ᅵ][ᆨ-ᇂ]?|[가-힣][ᆨ-ᇂ]")
KNOWN = set(PAIRS)
BY_INITIAL = defaultdict(list)
for lemma in sorted(set(PAIRS)):
    BY_INITIAL[lemma[0]].append(lemma)


def classify(noun, tail):
    if tail.startswith("들"):
        noun += "들"
        tail = tail[1:]
    if not tail:
        return "candidate"
    for prefix, particles in CHAINS.items():
        if tail.startswith(prefix) and tail[len(prefix):] in particles:
            noun, tail = prefix, tail[len(prefix):]
            break
    if tail in {"이든", "든", "이든지", "든지", "이나", "나"}:
        valid = agrees(noun, "이" if tail.startswith("이") else "가")
    elif tail in SIMPLE:
        valid = agrees(noun, tail)
    else:
        return "review"
    return "candidate" if valid else "allomorph"


def normalized_positions(text):
    """현대 한글만 합치고 각 문자 끝의 원문 바이트 위치를 유지한다."""
    boundaries = [0]
    pieces = []
    last = 0
    for match in HANGUL.finditer(text):
        syllable = unicodedata.normalize("NFC", match.group())
        if len(syllable) != 1:
            continue
        piece = text[last:match.start()]
        pieces.extend((piece, syllable))
        for char in piece:
            boundaries.append(boundaries[-1] + len(char.encode()))
        boundaries.append(boundaries[-1] + len(match.group().encode()))
        last = match.end()
    pieces.append(text[last:])
    for char in pieces[-1]:
        boundaries.append(boundaries[-1] + len(char.encode()))
    return "".join(pieces), boundaries


def occurrences(text, nouns=()):
    rows = defaultdict(list)
    index = BY_INITIAL
    if nouns:
        index = dict(BY_INITIAL)
        for noun in sorted({unicodedata.normalize("NFC", n) for n in nouns} - KNOWN):
            if not noun:
                raise ValueError("빈 검토 명사")
            index[noun[0]] = index.get(noun[0], []) + [noun]
    text, boundaries = normalized_positions(text)
    for word in WORDS.finditer(text):
        for start in range(word.start(), word.end()):
            for noun in index.get(text[start], ()):
                if not text.startswith(noun, start):
                    continue
                end = start + len(noun)
                tail = text[end:word.end()]
                state = classify(noun, tail) if start == word.start() else "review"
                rows[noun].append(dict(core=[boundaries[start], boundaries[end]],
                                       token=[boundaries[word.start()], boundaries[word.end()]],
                                       state=state))
    return dict(rows)


def main():
    counts = Counter()
    old, new = set(), set()
    outside = Counter()
    for line in sys.stdin:
        row = json.loads(line)
        text = row["text"]
        before = {r["query"] for r in noun_cases(text, 0) if r["kind"] == "lemma"}
        old.update(before)
        counts["documents"] += 1
        counts["prior_pairs"] += len(before)
        matches = occurrences(text, row.get("nouns", ()))
        if not matches:
            counts["no_occurrences"] += 1
        for noun, positions in matches.items():
            if noun not in KNOWN:
                outside[noun] += len(positions)
            counts.update(p["state"] for p in positions)
            if all(p["state"] == "review" for p in positions):
                counts["review_only_pairs"] += 1
            if any(p["state"] == "candidate" for p in positions):
                new.add(noun)
                counts["pairs"] += 1
                counts["overlap"] += noun in before
            print(json.dumps(dict(id=row["id"], query=noun, positions=positions),
                             ensure_ascii=False))
    counts.update(lemmas=len(new), added_lemmas=len(new - old))
    print(json.dumps(dict(counts, extra_occurrences=outside), sort_keys=True,
                     ensure_ascii=False), file=sys.stderr)


if __name__ == "__main__":
    main()
