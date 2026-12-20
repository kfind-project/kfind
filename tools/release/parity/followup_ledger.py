"""이전 원장과 현재 반환을 연결한다. 문장과 위치별 결과는 로컬에만 보관한다."""
import csv
import hashlib
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

from auto_review import cases, load


def rows(path):
    with path.open() as f:
        yield from map(json.loads, f)


def require(actual, expected):
    if actual != expected:
        raise ValueError((actual, expected))


def competitor(word, token):
    if word != "었다":
        if word == "올다":
            return {"나오셔": "나오다", "들어올리다": "들어올리다"}.get(token, "올리다")
        if word == "없었다" and token.startswith("틀림"):
            return "틀림없다"
        return {"있었다": "있다", "없었다": "없다", "와다": "완성하다", "만든다": "만들다"}[word]
    stem = token.partition("었")[0]
    if stem.endswith("이"):
        return "이다"
    if stem.endswith("했"):
        return stem[:-1] + "하다"
    if stem.endswith("됐"):
        return stem[:-1] + "되다"
    return {"걸": "걷다", "실": "싣다", "왔": "오다", "받았": "받다", "않았": "않다",
            "맡았": "맡다", "컸": "크다", "말씀드렸": "말씀드리다", "만있": "있다",
            "재있": "있다", "뒤져있": "있다", "묶어두": "두다", "넓혀주": "주다",
            "도와주": "주다"}.get(stem, stem + "다")


def changes(history, program, resources, out):
    documents = history / "after/documents.jsonl"
    require(hashlib.sha256(documents.read_bytes()).hexdigest(),
            "13f3da114fb5f9e5e64b75476d1dcdcdd1e4042dd9242156b38b8ecea63e712a")
    docs = {r["index"]: r["text"] for r in rows(documents)}
    evidence = list(rows(history / "replay/evidence.jsonl"))
    require(len({tuple(k) for k, *_ in evidence}), 1839)
    require(Counter(a[0] for _, a, *_ in evidence), {"삭제": 1721, "문자열": 118})
    require(Counter(r for _, _, r, _ in evidence), {"전체": 1447, "시작": 13, "부분": 61, "미관측": 318})
    pending = []
    for key, action, relation, data in evidence:
        _, _, i, a, b = key
        require(hashlib.sha256(docs[i].encode()).hexdigest(), data["sha256"])
        require(docs[i].encode()[a:b].decode(), data["boundary"][1])
        if relation != "전체":
            token = "".join(data["boundary"])
            query = competitor(data["query"], token)
            pending.append(dict(index=len(pending), query=query, text=docs[i], key=key,
                                relation=relation, token=token, old=action))
    stream = "".join(json.dumps(r) + "\n" for r in pending)
    result = subprocess.check_output([program, resources, "audit"], input=stream, text=True)
    counts = Counter()
    with (out / "rivals.jsonl").open("x") as f:
        for r, line in zip((r for r in pending for _ in range(2)), result.splitlines(), strict=True):
            i, mode, status, progress, _, _, hits, _ = json.loads(line)
            require(i, r["index"])
            _, _, _, a, b = r["key"]
            cover = any(l <= a and b <= h for (l, h), *_ in hits)
            counts[mode, status, progress, cover] += 1
            print(json.dumps([r, mode, status, progress, hits, cover], ensure_ascii=False), file=f)
    print("대조 재검색", counts)


def positions(history, signed, final):
    keys = [row[0] for row, _, _ in cases()]
    require(len(set(keys)), 44)
    with signed.open() as f:
        next(f)
        labels = {(s, m, int(i), int(a), int(b)): label
                  for s, i, a, b, m, label, *_ in csv.reader(f, delimiter="\t")}
    require(len(labels), 7839)
    with (history / "after/routes.jsonl").open() as f:
        baseline = load(f)
    with (final / "routes.jsonl").open() as f:
        candidate = load(f)
    require(len(baseline), 6118)
    require({k: candidate.get(k) for k in baseline}, baseline)
    require(len(candidate), len(baseline) + 2)
    require({k[1:] for k in candidate.keys() - baseline.keys()},
            {(mode, 5613, 20, 35) for mode in ["auto", "forced"]})
    print("생존", Counter((k[1], labels[k]) for k in baseline))
    for variant in ["clean", "VA", "VV", "both"]:
        with (history / ("dual-" + variant + ".routes")).open() as f:
            routes = load(f)
        forced = {k: v for k, v in routes.items() if k[1] == "forced"}
        if variant == "clean":
            reference = forced
        require(forced, reference)
        print(variant, len(forced), len(routes) - len(forced),
              sum(len(v) for k, v in routes.items() if k[1] == "auto"))


def ranges(inputs, start, final, out):
    for group, n in [("ud", 17000), ("standard", 414), ("cards", 18000), ("compounds", 12336)]:
        data = list(rows(inputs / (group + ".jsonl")))
        require(len(data), n)
        seen = set()
        limits = set()
        counts = Counter()
        with (out / (group + ".jsonl")).open("x") as f:
            for (r, mode), a, b in zip(((r, m) for r in data for m in [False, True]),
                                      rows(start / group), rows(final / group), strict=True):
                require(a[:2], [r["index"], mode])
                require(b[:2], a[:2])
                key = (r.get("id", r["index"]) if group in ("standard", "ud") else r["index"],
                       r["query"], mode)
                seen.add(key)
                if a[3] == "verification-limit":
                    limits.add(r["index"])
                gold = set(map(tuple, r.get("spans", [])))
                found = {tuple(hit[0]) for hit in b[6]}
                fn, fp = (gold - found, found - gold) if "spans" in r else (set(), set())
                partial = [(i, j) for i in fn for j in fp if max(i[0], j[0]) < min(i[1], j[1])]
                counts[mode, "FN"] += len(fn)
                counts[mode, "FP"] += len(fp)
                counts[mode, "겹침 쌍"] += len(partial)
                if a[:-1] != b[:-1] or a[3] != "complete" or fn or fp:
                    print(json.dumps([key, a[:-1], b[:-1], sorted(fn), sorted(fp), partial,
                                      len(r["text"].encode()), len(r["text"]), len(r["text"].split())],
                                     ensure_ascii=False), file=f)
        if group == "ud":
            require(limits, {9358, 6371, 980, 5834, 8595, 9357, 12073, 12063, 9230, 15158,
                             12058, 12055, 12057, 111, 12056, 6300, 12061, 12050, 4254,
                             12985, 12062, 550, 4847, 6903, 7815, 12051})
        print(group, len(seen), counts)


if __name__ == "__main__":
    history, signed, inputs, program, resources, target, out = map(Path, sys.argv[1:])
    out.mkdir()
    positions(history, signed, target / "F-res")
    changes(history, program, resources, out)
    ranges(inputs, target / "start", target / "final", out)
