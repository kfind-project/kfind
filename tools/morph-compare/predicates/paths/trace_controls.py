"""선주석 음성 반환과 기존 불성립 관계의 실제 검색 경로를 대조한다."""
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import sys

from freeze import read, sha, write
from probe import search
from restore import HERE, OUT, ROOT


def collect():
    inputs = defaultdict(list)
    rejected = {r["index"]: r for r in read(OUT / "candidate-evidence.tsv")
                if r["label"] == "불성립"}
    natural = {}
    folders = {"main": ROOT.parent / "grammar", "fresh": ROOT.parent / "grammar/fresh",
               "sealed": ROOT / "sealed", "reserve": ROOT / "reserve"}
    for name, folder in folders.items():
        path = folder / ("sentences.txt" if name in ("sealed", "reserve") else "hold.txt")
        texts = path.read_text().splitlines()
        for r in read(folder / "gold.tsv"):
            if r["expected"] != "-":
                continue
            key = "/".join(r[f] for f in ("line", "query", "start", "end"))
            text = texts[int(r["line"]) - 1]
            assert sha(text) == r["hash"]
            natural[name, key] = text, (int(r["start"]), int(r["end"]))
    texts = (ROOT.parent / "precision/gold.txt").read_text().splitlines()
    for r in read(HERE.parent / "precision/gold.tsv"):
        text = texts[int(r["line"]) - 1]
        assert sha(text) == r["hash"]
        natural["compound", r["card"]] = text, (0, len(text.encode()))
    for row in read(OUT / "crosscheck.tsv"):
        name, key, q = row["set"], row["key"], row["query"]
        if name == "candidate":
            audit = rejected.get(key.split("/")[0])
            if not audit:
                continue
            text = row["surface"]
            span = 0, len(text.encode())
            reason = audit["rationale"]
        elif name in folders or name == "compound":
            text, span = natural[name, key]
            reason = row["reason"]
        else:
            continue
        inputs[q].append((row, text, span, reason))
    return inputs


def trace(group):
    q, rows = group
    hits = search(sys.argv[1], sys.argv[2], q, [r[1] for r in rows])
    for (r, text, (a, b), reason), matches in zip(rows, hits, strict=True):
        selected = [m for m in matches if m["token"]["start"] < b and m["token"]["end"] > a]
        ranges = ",".join(f'{m["token"]["start"]}-{m["token"]["end"]}' for m in selected)
        paths = sorted({"+".join(o["rules"]) for m in selected for o in m["origins"]})
        yield (r["set"], r["key"], q, r["surface"], reason, sha(text), r["got"],
               ranges or "-", "|".join(paths) or "-")


if __name__ == "__main__":
    with ThreadPoolExecutor(4) as pool:
        rows = [r for batch in pool.map(lambda g: list(trace(g)), collect().items()) for r in batch]
    write(OUT / "trace-controls.tsv", "set key query surface reason hash old got paths", rows)
    print(Counter((r[0], r[6] == r[7], r[7] != "-") for r in rows))
