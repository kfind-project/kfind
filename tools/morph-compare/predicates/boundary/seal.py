"""제품 검색 전 고정한 위키낱말사전의 문서 분할과 검증용 어절."""
import re
import sys
from collections import defaultdict
from pathlib import Path
from freeze import OUT, SRC, sha, read, write
from gold import pairs
from population import documents, marks

ROOT = Path("target/boundary")
SEED = "boundary-c4b7e1e4/"
EXTRA = "부풀다 건너뛰다 반짝이다 끓이다 접다 달래다 헷갈리다 내다보다 씻다 쫓아가다".split()


def main():
    seen = set()
    for f in [*(SRC / (s + ".txt") for s in ("dev", "gold", "reserve", "test")),
              OUT / "fresh/hold.txt"]:
        with f.open() as source:
            for line in source:
                seen.update(marks(line))
    mapping = {s: (yes, no) for s, yes, no in
               (row.split() for row in pairs.strip().splitlines())}
    samples = []
    annotated = defaultdict(list)
    for doc, body in documents(ROOT / "kowiktionary.bz2"):
        key = sha(SEED + doc)
        for part, raw in enumerate(body.splitlines()):
            s = re.sub(r"\[\[(?:[^|\]]+\|)?([^\]]+)\]\]", r"\1", raw)
            s = s.replace("'''", "").strip().lstrip("*#:; ").strip()
            if not (12 <= len(s) <= 140 and " " in s and s.isprintable()):
                continue
            if re.search(r"[\[\]{}<>|@]|https?:|[0-9][0-9 -]{7,}|[ᄀ-ᇿ]", s):
                continue
            if len(re.findall("[가-힣]", s)) < len(s) * .55:
                continue
            hashes = marks(s)
            if not hashes or seen.intersection(hashes):
                continue
            seen.update(hashes)
            if key[0] in "01234567":
                samples.append((key, doc, part, s))
                break
            for m in re.finditer(r"(?<!\w)[가-힣]+(?!\w)", s):
                if m[0] in mapping:
                    a = len(s[:m.start()].encode())
                    annotated[m[0]].append((key, doc, part, s, a))
    samples.sort()
    # 후속 봉인에서는 같은 해시 순서로 앞서 사용한 문서를 건너뛴다.
    reserve = "--reserve" in sys.argv
    folder = ROOT / ("reserve" if reserve else "sealed")
    if reserve:
        old = ROOT / "sealed"
        docs_used = {r["doc"] for path in ["positions.tsv","gold.tsv"] for r in read(old/path)}
        samples = [r for r in samples if "kowiktionary/"+r[1] not in docs_used]
    folder.mkdir(exist_ok=True)
    with (folder / "hold.txt").open("w") as lines:
        for _, doc, part, s in samples[:12000]:
            print(s, file=lines)
    write(folder / "positions.tsv", "doc part hash",
          (("kowiktionary/" + doc, part, sha(s)) for _, doc, part, s in samples[:12000]))
    qs = [r["lemma"] for r in read(OUT / "queries.tsv")]
    print("기존 질의와 중복", set(qs) & set(EXTRA))
    write(folder / "queries.tsv", "lemma", ((q,) for q in dict.fromkeys(qs + EXTRA)))
    docs, gold = set(), []
    with (folder / "sentences.txt").open("w") as lines:
        for token, (yes, no) in mapping.items():
            count = 0
            for _, doc, part, s, a in sorted(annotated[token]):
                if doc in docs or (reserve and "kowiktionary/"+doc in docs_used):
                    continue
                docs.add(doc)
                print(s, file=lines)
                b = a + len(token.encode())
                for q in yes.split(",") + [no]:
                    if q != "-":
                        gold.append((len(docs), "kowiktionary/" + doc, part, sha(s), a, b,
                                     token, q, "-" if q == no else f"{a}-{b}"))
                count += 1
                if count == 50:
                    break
    write(folder / "gold.tsv", "line doc part hash start end surface query expected", gold)
    print(len(samples), len(docs), len(gold) - len(docs))


if __name__ == "__main__":
    main()
