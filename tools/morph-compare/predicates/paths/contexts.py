"""가림 재검수에 필요한 문서 위치와 인접 원문을 복원한다."""
from collections import defaultdict
import json
from pathlib import Path
import re

from freeze import read, sha
from population import documents
from restore import HERE, ROOT, OUT


def positions():
    grammar = ROOT.parent / "grammar"
    for name, folder in (("main", grammar), ("fresh", grammar / "fresh"),
                         ("sealed", ROOT / "sealed"), ("reserve", ROOT / "reserve")):
        rows = list(read(folder / "gold.tsv"))
        if name in ("main", "fresh"):
            wanted = {int(r["line"]) for r in rows}
            loc = {n: r for n, r in enumerate(read(folder / "positions.tsv"), 1) if n in wanted}
            for r in rows:
                source = loc[int(r["line"])]
                if (source["doc"], source["hash"]) != (r["doc"], r["hash"]):
                    raise ValueError(r["line"])
                r["part"] = source["part"]
        for r in rows:
            yield name, r, int(r["start"]), int(r["end"])
    rows = list(read(HERE.parent / "precision/gold.tsv"))
    targets = {r["card"]: r["expected"] for r in rows if r["role"] in ("W", "U")}
    for r in rows:
        a, b = map(int, targets[r["card"]].split("-"))
        yield "compound", r, a, b
    for r in read(OUT / "gold.tsv"):
        yield "manual", r, int(r["a"]), int(r["b"])


def restore():
    pending = defaultdict(list)
    for name, r, a, b in positions():
        pending[r["doc"]].append((name, r, a, b))
    sources = [ROOT / "kowiktionary.bz2", ROOT.parent / "precision/petition.csv"]
    for folder in ("precision", "grammar/fresh"):
        sources.extend(sorted((ROOT.parent / folder).glob("*.bz2")))
    for path in sources:
        for number, body in documents(path):
            doc = path.stem + "/" + number
            if doc not in pending:
                continue
            sentences = re.split(r"(?<=[.!?。])\s+|\n+", body)
            lines = body.splitlines()
            for name, r, a, b in pending.pop(doc):
                i = int(r["part"])
                parts = lines if name in ("manual", "sealed", "reserve") else sentences
                text = parts[i].strip()
                if parts is lines:
                    text = re.sub(r"\[\[(?:[^|\]]+\|)?([^\]]+)\]\]", r"\1", text)
                    text = text.replace(chr(39) * 3, "").strip()
                if parts is lines or name == "fresh":
                    text = text.lstrip("*#:; ").strip()
                surface = text.encode()[a:b].decode()
                if sha(text) != r["hash"] or not surface or surface != r.get("surface", surface):
                    raise ValueError((doc, i, name))
                ident = sha(f'{name}/{doc}/{i}/{a}/{b}/{r["query"]}')
                yield dict(id=ident, doc=doc, part=i, query=r["query"], start=a, end=b,
                           text=text, before=parts[max(0, i-2):i], raw=parts[i], after=parts[i+1:i+3])
    if pending:
        raise ValueError(list(pending)[:5])


if __name__ == "__main__":
    cards = sorted(restore(), key=lambda r: r["id"])
    if len(cards) != len({r["id"] for r in cards}):
        raise ValueError("중복 위치")
    with (OUT / "review.jsonl").open("w") as stream:
        for card in cards:
            print(json.dumps(card, ensure_ascii=False), file=stream)
    print(len(cards))
