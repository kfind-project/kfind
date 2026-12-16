"""과거 분할과 문서가 겹치지 않는 평가 후보를 원문 검색 전에 고른다."""
import re
from collections import Counter
from hashlib import file_digest
from pathlib import Path

from freeze import SRC, read, sha, write
from population import documents, marks
from restore import ROOT, OUT

SEED = "paths-cb5f/"
FRESH = Path("target/grammar/fresh")
SOURCES = {"prose": FRESH / "kowikibooks.bz2", "speech": FRESH / "kowikiquote.bz2",
           "dictionary": ROOT / "kowiktionary.bz2"}


def select():
    seen, used = set(), set()
    for folder in (FRESH, ROOT / "sealed", ROOT / "reserve"):
        for file in ("positions.tsv", "gold.tsv"):
            used.update(r["doc"] for r in read(folder / file))
        with (folder / "hold.txt").open() as lines:
            for line in lines:
                seen.update(marks(line))
        if folder != FRESH:
            for line in (folder / "sentences.txt").read_text().splitlines():
                seen.update(marks(line))
    for split in ("dev", "gold", "reserve", "test"):
        with (SRC / (split + ".txt")).open() as lines:
            for line in lines:
                seen.update(marks(line))
    for group, path in SOURCES.items():
        counts = Counter()
        with path.open("rb") as stream:
            print(path, file_digest(stream, "sha256").hexdigest())
        for number, body in documents(path):
            counts["documents"] += 1
            doc = path.stem + "/" + number
            if doc in used:
                counts["used"] += 1
                continue
            split = "gold" if sha(SEED + doc)[0] in "01234567" else "hold"
            for part, raw in enumerate(body.splitlines()):
                counts["lines"] += 1
                text = re.sub(r"\[\[(?:[^|\]]+\|)?([^\]]+)\]\]", r"\1", raw)
                text = text.replace("'''", "").strip().lstrip("*#:; ").strip()
                if not 12 <= len(text) <= 220:
                    counts["length"] += 1
                    continue
                if not (" " in text and text.isprintable()):
                    counts["format"] += 1
                    continue
                if re.search(r"[\[\]{}<>|@]|https?:|[0-9][0-9 -]{7,}", text):
                    counts["markup"] += 1
                    continue
                if len(re.findall("[가-힣]", text)) < len(text) * .55:
                    counts["language"] += 1
                    continue
                if group == "speech" and not re.search(r"(요|죠|니|까|어|네|야|지)[.!?…]", text):
                    counts["ending"] += 1
                    continue
                keys = marks(text)
                if not keys or seen.intersection(keys):
                    counts["duplicate" if keys else "shortKey"] += 1
                    continue
                seen.update(keys)
                counts[split] += 1
                yield group, split, doc, part, sha(text), text
        print(group, dict(counts))


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    write(OUT / "inputs.tsv", "group split doc part hash text", select())
