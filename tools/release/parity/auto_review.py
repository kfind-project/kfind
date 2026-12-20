"""자동 승인 변경을 질의별로 격리하고 전수 재생과 대조한다."""
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import unicodedata

ROOT = Path(__file__).resolve().parents[3]
REPORT = ROOT / "docs/benchmarks"
REVIEWS = ROOT / "data/rules/auto-predicate-reviews.tsv"


def load(lines):
    result = {}
    for s, q, d, a, b, routes, enumeration, verification in map(json.loads, lines):
        key = s, "forced" if ":" in q else "auto", d, a, b
        if key in result or (enumeration, verification) != ("complete", "complete"):
            raise ValueError(key)
        result[key] = routes
    return result


def cases():
    with REVIEWS.open() as f:
        next(f)
        for tag, n, word, ref, boundary, rival, joint, other in csv.reader(f, delimiter="\t"):
            source = f"{tag}.csv#{n}"
            stem = word[:-1]
            text = (f"{word} {joint} {other} {rival} {stem}고 {stem}었고 {stem}시며 "
                    f"{stem}지 않았다 {stem}음 {stem}는 {stem}지만 걸었다")
            yield [source, word, tag], rival, text


def probes(out):
    controls = [
        ("있다", "있었고 있었지만 있었다"), ("없다", "없었다 없었고"),
        ("듣다", "들어 들었다 들으시다"), ("보이다", "보일 때 보였다"),
        ("뚫리다", "뚫리냐 뚫렸다"), ("이다", "학생입니다"),
        ("니다", "학생입니다 니다 님"), ("간다", "간다 간다는 간다에서"),
        ("가다", "간다 가서"), ("갈다", "간다 갈았다"),
        ("하다", "읽어야 한다"), ("만들다", "만들어진 만든 만든다"),
        ("만들어지다", "만들어진"), ("질다", "진 밥"), ("지다", "경기에서 진 선수"),
        ("보여주다", "보여줬다"), ("알려주다", "알려줬다"), ("부탁드리다", "부탁드렸다"),
        ("보시다", "보셨다"), ("오시다", "오셨다"), ("드시다", "드셨다"),
        ("걸어다니다", "걸어다녔다"), ("들어올리다", "들어올렸다"),
        ("n:와다", "와다 씨와 와다는"), ("따르다", "따라 따라서"),
        ("받다", "받으면 받았다"), ("어떻다", "어떠한 어떤 어땠다"),
        ("시키다", "시켰다 시켰던"), ("알다", "알았다 알았지만"),
        ("들다", "들어 들었다"), ("어떠하다", "어떠한 어떠한지"),
        ("없었다", "없었다 없었고"),
        ("있었다", "있었다 있었고 있었지만"),
    ]
    tags = dict(noun="n:", verb="v:", adjective="adj:", adverb="adv:", numeral="num:")
    with (ROOT / "tools/morph-compare/hard-negatives.jsonl").open() as f:
        negatives = [(tags[r["pos"]] + r["query"], r["text"]) for r in map(json.loads, f)]
    with (out / "changed.jsonl").open("x") as cost, (out / "examples.jsonl").open("x") as audit:
        def emit(stream, index, query, text):
            print(json.dumps(dict(index=index, query=query, text=text)), file=stream)

        for group, pairs in [("control", controls), ("negative", negatives)]:
            for i, (q, text) in enumerate(pairs):
                emit(audit, f"{group}/{i}", q, text)
        for (source, word, tag), rival, text in cases():
            forced = ("v:" if tag == "VV" else "adj:") + word
            queries = dict(auto=word, forced=forced, rival=rival, quote=f'"{word}"',
                           either=f"{word} | v:걷다", sequence=f"{word} v:걷다",
                           negative=f"{word} 않다")
            for name, q in queries.items():
                for form, value in [("NFC", text), ("NFD", unicodedata.normalize("NFD", text)),
                                    ("mixed", unicodedata.normalize("NFD", word) + text[len(word):])]:
                    emit(audit, f"{source}/{name}/{form}", q, value)
            for n in range(10):
                emit(cost, f"{source}/{n}", queries["either"], text)


def main(before, after, baseline, candidate, resources, out):
    out.mkdir()
    probes(out)
    for name in ["queries.jsonl", "documents.jsonl", "resources.json"]:
        if (before / name).read_bytes() != (after / name).read_bytes():
            raise ValueError(name)
    docs = before / "documents.jsonl"
    if hashlib.sha256(docs.read_bytes()).hexdigest() != "13f3da114fb5f9e5e64b75476d1dcdcdd1e4042dd9242156b38b8ecea63e712a":
        raise ValueError("문서 순서 불일치")
    keys = [key for key, _, _ in cases()]
    selected = {s: w for s, w, tag in keys}
    if len(selected) != len(set(selected.values())):
        raise ValueError("동일 표기의 복수 품사는 별도 격리 필요")
    words = out / "selected.jsonl"
    with words.open("x") as f:
        for key in keys:
            print(json.dumps(key), file=f)
    results = []
    for label, directory, program in [("before", before, baseline), ("after", after, candidate)]:
        full = load((directory / "routes.jsonl").read_bytes().splitlines())
        # residual compiles a fresh single atom for each key. No other reviewed
        # spelling participates in that exact Full POS lookup.
        routes = out / (label + ".routes")
        with docs.open("rb") as f:
            subprocess.run([program, resources, "residual", words, routes],
                           stdin=f, stdout=subprocess.DEVNULL, check=True)
        if load(routes.read_bytes().splitlines()) != {k: v for k, v in full.items() if k[0] in selected}:
            raise ValueError("단일 키와 전체 실행 불일치")
        results.append(full)
    old, new = results
    counts = Counter()
    documents = list(map(json.loads, docs.read_bytes().splitlines()))
    texts = [r["text"].encode() for r in documents]
    # Replay the matched documents with the public detailed result, including
    # each VerifiedSpan's core, token, analysis indices and alternative routes.
    requests = out / "trace.jsonl"
    tags = {s: "v:" if tag == "VV" else "adj:" for s, _, tag in keys}
    with requests.open("x") as stream:
        for s, mode, d in sorted({key[:3] for key in old.keys() | new.keys() if key[0] in selected}):
            q = (tags[s] if mode == "forced" else "") + selected[s]
            print(json.dumps(dict(index=[s, mode, d], query=q, text=documents[d]["text"])), file=stream)
    for label, program in [("before", baseline), ("after", candidate)]:
        with requests.open("rb") as src, (out / (label + ".debug")).open("xb") as dst:
            subprocess.run([program, resources, "debug"], stdin=src, stdout=dst, check=True)
    with (out / "positions.jsonl").open("x") as ledger:
        for key in sorted(old.keys() | new.keys()):
            s, mode, d, a, b = key
            if old.get(key) == new.get(key):
                action = "유지"
            elif key not in old:
                action = "추가"
            elif key not in new:
                action = "삭제"
            elif new[key] == [[selected.get(s), "Literal", "heuristic", []]]:
                action = "문자열"
            else:
                action = "기타 경로"
            if action != "유지" and (s not in selected or mode != "auto" or action not in ("삭제", "문자열")):
                raise ValueError((key, action))
            counts[s, mode, action] += 1
            print(json.dumps([key, action, texts[d][a:b].decode(), old.get(key), new.get(key)]), file=ledger)
    for s, word in selected.items():
        print(s, word, *(counts[s, "auto", a] for a in ["유지", "삭제", "문자열"]),
              counts[s, "forced", "유지"])


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
