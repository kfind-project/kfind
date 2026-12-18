"""기존 문서를 제외해 원문과 검토용 질의를 봉인한다."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re

import corpus
from freeze import PRIVATE, additional, noun_cases, offset
from positions import occurrences


def proposals(text, number):
    for case in [*additional(text), *noun_cases(text, number)]:
        yield case["query"], [item["span"] for item in case["gold"]], case["kind"]
    for noun, places in occurrences(text).items():
        if len(places) != 1 or places[0]["state"] != "candidate":
            continue
        a, b = places[0]["token"]
        word = text.encode()[a:b].decode()
        if word.endswith(("에서는", "에선", "까지는", "까진", "부터는", "부턴",
                          "에서든지", "만큼이나", "에게서든", "까지가", "까지를")):
            yield "n:" + noun, [[a, b]], "chain"
    for m in re.finditer(r"(?<!\w)(읽|먹|찾|받|잡|남|놓|보)(고선|고서는|자니|자니까|고|으면|는다|는)(?!\w)", text):
        if text.count(m[1]) == 1 and not (m[1] == "보" and m[2] in ("으면", "는다")):
            yield "v:" + m[1] + "다", [offset(text, *m.span())], "verb"


def generate(cache, history, folder):
    corpus.WORK = cache
    leak = corpus.Leakage()
    docs, queries = set(), set()
    for path in history:
        with path.open() as stream:
            for row in map(json.loads, stream):
                docs.add(row.get("document", row.get("id")))
                leak.insert([row[k] for k in ("text", "raw", "original", "corrected")
                             if isinstance(row.get(k), str)], history=True)
                queries.update(c["query"] for c in row.get("cases", [row]) if "query" in c)
    folder.mkdir()
    counts = Counter()
    with (folder / "blind.jsonl").open("x") as blind, (folder / "key.jsonl").open("x") as key:
        for name in ("tf.tar.gz", "klue-nli.json", "ynat.json", "nsmc.tsv"):
            for genre, doc, lines in corpus.units(name):
                ident = name + "/" + doc
                if ident in docs or counts[genre] >= 2000 or genre == "encyclopedia":
                    continue
                for loc, raw, scope in lines:
                    text = raw.strip()
                    if not 10 <= len(text) <= 350 or PRIVATE.search(text):
                        continue
                    cases = {}
                    for query, spans, kind in proposals(text, counts.total()):
                        cases.setdefault(query, (spans, kind))
                    if not cases or not leak.insert([text]):
                        continue
                    docs.add(ident)
                    for query, (spans, kind) in cases.items():
                        if counts[genre] == 2000:
                            break
                        index = counts.total()
                        record = dict(index=index, id=ident, group=genre, location=loc,
                                      scope=scope, text=text, query=query,
                                      sha256=hashlib.sha256(text.encode()).hexdigest())
                        print(json.dumps(record, ensure_ascii=False), file=blind)
                        print(json.dumps(dict(index=index, spans=spans, kind=kind,
                                              seen=query in queries, review="pending"),
                                         ensure_ascii=False), file=key)
                        counts[genre] += 1
                    break
    manifest = dict(counts=counts, leakage=leak.counts,
                    history=[corpus.sha256(p) for p in history],
                    packets={p.name: corpus.sha256(p) for p in folder.glob("*.jsonl")})
    with (folder / "manifest.json").open("x") as out:
        json.dump(manifest, out, indent=2)
    print(counts, manifest["packets"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("history", type=Path, nargs="+")
    parser.add_argument("--cache", type=Path, default=corpus.WORK)
    args = parser.parse_args()
    generate(args.cache, args.history, args.folder)
