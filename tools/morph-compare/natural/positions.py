"""자연 원문 위치별 명사 검토 후보 v2. 출력은 검수 전 자료다."""
from collections import Counter, defaultdict
import json
import re
import sys

from freeze import PAIRS, agrees, noun_cases, offset


# 독립 검토 대상만 열거한다. 미등록 결합과 내부 출현은 판정을 보류한다.
SIMPLE = set("에서 에게 으로 까지 부터 에는 에도 은 는 이 가 을 를 과 와 의 에 로 도 만 "
             "엔 에선 한텐 에겐 까진 부턴 에서부터 에서든 에서든지 서든 서든지".split())
CHAINS = {"까지": {"가", "이", "을", "를"}, "만큼": {"의", "이나", "나"}}
WORDS = re.compile(r"\w+")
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


def occurrences(text):
    rows = defaultdict(list)
    for word in WORDS.finditer(text):
        for start in range(word.start(), word.end()):
            for noun in BY_INITIAL.get(text[start], ()):
                if not text.startswith(noun, start):
                    continue
                end = start + len(noun)
                tail = text[end:word.end()]
                state = classify(noun, tail) if start == word.start() else "review"
                rows[noun].append(dict(core=offset(text, start, end),
                                       token=offset(text, *word.span()), state=state))
    return dict(rows)


def main():
    counts = Counter()
    old, new = set(), set()
    for line in sys.stdin:
        row = json.loads(line)
        text = row["text"]
        before = {r["query"] for r in noun_cases(text, 0) if r["kind"] == "lemma"}
        old.update(before)
        counts["documents"] += 1
        counts["prior_pairs"] += len(before)
        for noun, positions in occurrences(text).items():
            counts.update(p["state"] for p in positions)
            if any(p["state"] == "candidate" for p in positions):
                new.add(noun)
                counts["pairs"] += 1
                counts["overlap"] += noun in before
            print(json.dumps(dict(id=row["id"], query=noun, positions=positions),
                             ensure_ascii=False))
    counts.update(lemmas=len(new), added_lemmas=len(new - old))
    print(json.dumps(counts, sort_keys=True), file=sys.stderr)


if __name__ == "__main__":
    main()
