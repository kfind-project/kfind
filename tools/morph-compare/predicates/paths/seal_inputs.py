"""직접 표시한 어절을 원문 좌표와 연결하고 정밀도 분할을 분리한다."""
from collections import Counter, defaultdict
from hashlib import file_digest
import re

from freeze import read, write
from restore import OUT, ROOT

manual = defaultdict(list)
for r in read(OUT / "manual.tsv"):
    manual[r["doc"], r["part"]].append(r)
queries = {r["lemma"] for r in read(ROOT / "reserve/queries.tsv")}
hold = defaultdict(list)
gold = []
excluded = Counter()
for row in read(OUT / "inputs.tsv"):
    group, split, doc, part, digest, text = row.values()
    if split == "hold":
        if group == "prose" and not re.search(r"다[.!?]$", text):
            excluded[group] += 1
            continue
        hold[group].append((doc, part, digest, text))
        continue
    for r in manual.pop((doc, part), []):
        word = r["surface"]
        assert text.count(word) == 1
        a = len(text.partition(word)[0].encode())
        b = a + len(word.encode())
        for q, expected in ((r["yes"], f"{a}-{b}"), (r["no"], "-")):
            gold.append((group, doc, part, digest, q, a, b, expected))
            queries.add(q)
assert not manual
print("종결 부호 제외", dict(excluded))
write(OUT / "gold.tsv", "group doc part hash query a b expected", gold)
for group, rows in hold.items():
    folder = OUT / group
    folder.mkdir(exist_ok=True)
    write(folder / "positions.tsv", "doc part hash", (r[:3] for r in rows))
    write(folder / "queries.tsv", "lemma", ((q,) for q in sorted(queries)))
    with (folder / "hold.txt").open("w") as out:
        for r in rows:
            print(r[-1], file=out)
    print(group, len(rows), len({r[0] for r in rows}))
for path in sorted([OUT / "gold.tsv", *OUT.glob("*/positions.tsv"), *OUT.glob("*/queries.tsv")]):
    with path.open("rb") as stream:
        print(path, file_digest(stream, "sha256").hexdigest())
