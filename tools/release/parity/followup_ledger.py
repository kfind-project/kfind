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


def corrected(docs, program, resources, out):
    edits = {
        2412: ("놀다", "놀았기", [("바빠지만", "바빴지만"), ("놀었기", "놀았기")]),
        3627: ("있다", "있었을", [("잇었을", "있었을")]),
        5491: ("있다", "있었으면", [("경쟁 만있었으면", "경쟁만 있었으면")]),
        5550: ("놓다", "놓았습니다", [("소포을", "소포를"), ("놓었습니다", "놓았습니다")]),
        652: ("드시다", "드신", []),
        1629: ("드시다", "드셨던", []),
        1127: ("나오다", "나오셔", []),
    }
    probes = []
    for i, (query, form, replacements) in edits.items():
        text = docs[i]
        for old, new in replacements:
            require(text.count(old), 1)
            text = text.replace(old, new)
        require(text.count(form), 1)
        start = len(text.partition(form)[0].encode())
        probes.append(dict(index=i, query=query, text=text, span=[start, start + len(form.encode())],
                           sha256=hashlib.sha256(text.encode()).hexdigest()))
    stream = "".join(json.dumps(r) + "\n" for r in probes)
    result = subprocess.check_output([program, resources, "audit"], input=stream, text=True)
    with (out / "corrections.jsonl").open("x") as f:
        for r, line in zip((r for r in probes for _ in range(2)), result.splitlines(), strict=True):
            i, mode, status, progress, _, _, hits, _ = json.loads(line)
            require(i, r["index"])
            require([h[0] for h in hits], [r["span"]])
            print(json.dumps([r, mode, status, progress, hits], ensure_ascii=False), file=f)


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
    require(len(pending), 392)
    require(sum(n for (mode, _, _, cover), n in counts.items() if not mode and cover), 384)
    print("대조 재검색", counts)
    corrected(docs, program, resources, out)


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
    require(candidate.keys() - baseline.keys(),
            {("VV.csv#366", mode, *span) for mode in ["auto", "forced"]
             for span in [(5613, 20, 35), (7449, 28, 34)]})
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
        remaining = set()
        if group == "cards":
            protected = {i for i, r in enumerate(rows(inputs / "reviews.jsonl"))
                         if r["original"]["review"] == "보호"}
            require(len(protected), 3177)
            missed = {False: set(), True: set()}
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
                if b[3] == "verification-limit":
                    remaining.add(r["index"])
                gold = set(map(tuple, r.get("spans", [])))
                if group == "cards" and r["index"] in protected:
                    before, after = [gold - {tuple(h[0]) for h in run[6]} for run in (a, b)]
                    require(after, before)
                    if after:
                        missed[mode].add(r["index"])
                found = {tuple(hit[0]) for hit in b[6]}
                fn, fp = (gold - found, found - gold) if "spans" in r else (set(), set())
                partial = [(i, j) for i in fn for j in fp if max(i[0], j[0]) < min(i[1], j[1])]
                counts[mode, "FN"] += len(fn)
                counts[mode, "FP"] += len(fp)
                counts[mode, "겹침 쌍"] += len(partial)
                if group == "ud":
                    for kind, source, other in [("FN", fn, fp), ("FP", fp, fn)]:
                        for left, right in source:
                            overlap = [(l, h) for l, h in other if max(l, left) < min(h, right)]
                            if not overlap:
                                edge = "분리"
                            elif any(l == left for l, _ in overlap):
                                edge = "시작"
                            elif any(h == right for _, h in overlap):
                                edge = "끝"
                            else:
                                edge = "기타"
                            counts[mode, kind, edge] += 1
                if a[:-1] != b[:-1] or a[3] != "complete" or fn or fp:
                    print(json.dumps([key, a[:-1], b[:-1], sorted(fn), sorted(fp), partial,
                                      len(r["text"].encode()), len(r["text"]), len(r["text"].split())],
                                     ensure_ascii=False), file=f)
        if group == "ud":
            require(limits, {9358, 6371, 980, 5834, 8595, 9357, 12073, 12063, 9230, 15158,
                             12058, 12055, 12057, 111, 12056, 6300, 12061, 12050, 4254,
                             12985, 12062, 550, 4847, 6903, 7815, 12051})
            require(remaining, limits - {15158})
        if group == "cards":
            require(missed[False], {
                82, 174, 218, 3718, 3733, 3780, 4487, 4491, 4496, 4503, 4517, 4523, 4525,
                4534, 4537, 4540, 4546, 4549, 4554, 4555, 4557, 4559, 4560, 4562, 4574,
                4584, 4592, 4593, 4595, 4598, 4617, 4619, 4620, 4629, 4635, 4643, 4729, 4731, 4735,
            })
            require(missed[True], missed[False] | {1182, 1185, 1524})
        if group == "compounds":
            require(len(seen), n * 2)
            print(group, len(seen), "범위 원장 별도 검사")
        else:
            print(group, len(seen), counts)


if __name__ == "__main__":
    history, signed, inputs, program, resources, target, out = map(Path, sys.argv[1:])
    out.mkdir()
    positions(history, signed, target / "J-res")
    changes(history, program, resources, out)
    ranges(inputs, target / "start", target / "J-run", out)
