"""엔진 출력과 분리해 UD 어절 단위의 추가 표본을 봉인한다."""

from collections import defaultdict
import json
from pathlib import Path
import sys
import unicodedata

from dataset import parse_conllu
from samples import digest, row

FILES = (
    ("gsd", "train", "0bd96ceae934d1089ece599b8904b43b0074df75e41a8e07e4b72264337b39f8"),
    ("ksl", "dev", "b986979df5137ab1554e7c38a0d7257ce7182a7e76eb82b586610733a289e15b"),
)


def grams(text):
    key = "".join(c for c in unicodedata.normalize("NFC", text) if c.isalnum())
    return {key[i:i + 5] for i in range(max(1, len(key) - 4))}


def choose(sources, regression):
    authors = set()
    known = defaultdict(set)
    def register(text, check):
        parts = grams(text)
        if check:
            overlap = defaultdict(int)
            for part in parts:
                for other in known[part]:
                    overlap[other] += 1
            if max(overlap.values(), default=0) >= len(parts) * .8:
                return False
        for part in parts:
            known[part].add(text)
        return True

    for r in map(json.loads, regression.open()):
        if r["group"] == "negative":
            authors.add(r["id"].split("-")[1])
        register(r["text"], False)
    for name, split, checksum in FILES:
        path = sources / f"ko_{name}-ud-{split}.conllu"
        if digest(path.read_text()) != checksum:
            raise ValueError(path)
        docs, _ = parse_conllu("ud-korean-" + name, path)
        labels = {}
        vocab = defaultdict(set)
        for doc in docs:
            if not doc.fully_aligned or (name == "ksl" and doc.sent_id.split("-")[1] in authors):
                continue
            if not register(doc.text, True):
                continue
            allowed = defaultdict(set)
            for c in doc.candidates:
                prefix = {"verb": "v:", "noun": "n:", "adjective": "adj:"}.get(c.pos)
                if prefix:
                    q = prefix + c.query
                    allowed[q].add((c.byte_start, c.byte_end))
                    allowed[c.query].add((c.byte_start, c.byte_end))
                    vocab[c.raw_lemma].add(q)
            labels[doc.sent_id] = doc.text, allowed
        groups = defaultdict(list)
        lengths = sorted(set(map(len, vocab)))
        for sid, (text, allowed) in labels.items():
            negative = {q for i in range(len(text)) for n in lengths
                        for q in vocab.get(text[i:i+n], ()) if q not in allowed}
            for q in sorted(set(allowed) | negative):
                if q in negative:
                    kind = "overlap"
                elif ":" not in q:
                    kind = "plain"
                elif q.startswith("n:"):
                    kind = "noun"
                else:
                    kind = "predicate"
                key = digest(f"20261218|{name}|{sid}|{q}")
                groups[kind].append((key, sid, q))
        for kind, quota in zip(("overlap", "plain", "noun", "predicate"),
                               (600, 700, 600, 800) if name == "gsd" else (60, 80, 80, 80),
                               strict=True):
            seen = set()
            for key, sid, q in sorted(groups[kind]):
                if sid in seen:
                    continue
                text, allowed = labels[sid]
                yield dict(row(f"{name}-{kind}", sid, text, q, allowed[q]), token=key)
                seen.add(sid)
                if len(seen) == quota:
                    break
            if len(seen) != quota:
                raise ValueError((name, kind, len(seen), quota))


if __name__ == "__main__":
    folder, regression, output = map(Path, sys.argv[1:])
    output.mkdir(exist_ok=True)
    data = sorted(choose(folder, regression), key=lambda r: r["token"])
    with (output / "input.jsonl").open("w") as inputs, (output / "key.jsonl").open("w") as key:
        for index, r in enumerate(data):
            text = r.pop("text")
            print(json.dumps(dict(index=index, **r), ensure_ascii=False), file=key)
            print(json.dumps(dict(index=index, token=r["token"], query=r["query"], text=text),
                             ensure_ascii=False), file=inputs)
