"""봉인된 UD 원본과 판독 원장에서 업그레이드 비교 입력을 복원한다."""

from collections import defaultdict
from hashlib import sha256
from html import unescape
import json
from pathlib import Path
import re
import sys
import unicodedata

from dataset import conllu_sentences, parse_conllu

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "tools/morph-compare/sources.json"
LEDGER = ROOT / "docs/benchmarks/2026-12-17-reading-ledger.md"
HASHES = (
    "52aa30d5e27fa08ad09a58a89158dd6f6f88650e106b3843d036b2e1ebc2dd8f",
    "3aed5d8b8d5681222afc3869363b25b9c1c95d355d17c1ec0003242e0a3ff94c",
    "12d347ef4e75664151b3e8f4054d96d5ff5c4b0b7c773334839abe4683317d48",
)


def digest(text):
    return sha256(text.encode()).hexdigest()


def row(group, sid, text, query, spans):
    return dict(group=group, id=sid, text=text, sha256=digest(text),
                query=query, spans=sorted(spans))


def annotated(folder):
    sources = json.loads(SOURCE.read_text())["sources"]
    seen = set()
    prefixes = {"verb": "v:", "noun": "n:", "adjective": "adj:"}
    for source, split, group, count in (
        (sources[0], "dev", "dev", 10000),
        (sources[1], "test", "negative", 2000),
    ):
        meta = source["splits"][split]
        path = folder / meta["data_file"]
        if sha256(path.read_bytes()).hexdigest() != meta["data_sha256"]:
            raise ValueError(path)
        sentences, _ = parse_conllu(source["name"], path)
        typo = {sid for sid, _, rows in conllu_sentences(path)
                if any("Typo=Yes" in fields[5] for fields in rows)}
        docs = []
        vocab = defaultdict(set)
        for s in sentences:
            key = "".join(c for c in unicodedata.normalize("NFC", s.text) if c.isalnum())
            if not s.fully_aligned or s.sent_id in typo or not key or key in seen:
                continue
            seen.add(key)
            labels = defaultdict(set)
            for c in s.candidates:
                if c.pos in prefixes:
                    q = prefixes[c.pos] + c.query
                    labels[q].add((c.byte_start, c.byte_end))
                    vocab[c.raw_lemma].add(q)
            docs.append((s, labels))
        lengths = {len(word) for word in vocab}
        pairs = []
        for s, labels in docs:
            choices = set(labels)
            if group == "negative":
                choices = {
                    q for i in range(len(s.text)) for n in lengths
                    for q in vocab.get(s.text[i:i + n], ()) if q not in labels
                }
            for q in choices:
                pairs.append((digest(f"20261217|{s.sent_id}|{q}"), s, q, labels.get(q, ())))
        for _, s, q, spans in sorted(pairs, key=lambda r: r[0])[:count]:
            yield row(group, s.sent_id, s.text, q, spans)


def reading(path, group, title, pattern, boundary):
    source = path.read_text(encoding="utf-8")
    texts = {}
    for block in re.findall(pattern, source, re.S):
        plain = unescape(re.sub("<[^>]*>", "", block)).strip()
        for text in re.split(boundary, plain):
            texts[digest(text)] = text
    section = LEDGER.read_text().split("### " + title + "\n", 1)[1]
    queries, block = section.split("```text", 1)
    for line in block.split("```", 1)[0].strip().splitlines():
        sid, sha, *entries = line.split()
        if sha not in texts:
            raise ValueError(f"{group} {sid} {sha}")
        spans = defaultdict(list)
        for item in entries:
            index, interval = item.split("@")
            spans[int(index)].append(list(map(int, interval.split("-"))))
        for i, lemma in enumerate(queries.split(), 1):
            yield row(group, int(sid), texts[sha], "v:" + lemma, spans[i])


def samples(folder, water, rights):
    rows = []
    for expected, group in zip(HASHES, (
        annotated(folder),
        reading(water, "water", "물레방아", r"<p>(.*?)</p>", r"(?<=[.!?])\s+"),
        reading(rights, "rights", "세계인권선언", r"<(?:dd|li)>(.*?)</(?:dd|li)>", r"(?<=\.)\s+"),
    ), strict=True):
        checksum = sha256()
        for r in group:
            checksum.update((json.dumps(r, ensure_ascii=False, sort_keys=True) + "\n").encode())
            rows.append(r)
        if checksum.hexdigest() != expected:
            raise ValueError((expected, checksum.hexdigest()))
    return rows


if __name__ == "__main__":
    data = samples(*map(Path, sys.argv[1:]))
    for index, entry in sorted(enumerate(data), key=lambda pair: pair[1]["query"]):
        print(json.dumps(dict(index=index, **entry), ensure_ascii=False))
