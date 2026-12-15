"""Blind author/reviewer agreement and scoring for local query collections."""
import argparse
import hashlib
import json
import random
from collections import Counter, defaultdict
from pathlib import Path

from corpus import Leakage, canonical, historical
from gold import documents
from score import detection_metrics, matrix, ratio, span_counts


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def example():
    text = "길을 걸었다."
    return dict(id="example", text=text, sha256=digest(text), document="demo",
                group="demo", genre="대화", source="직접 작성", license="저장소 예시",
                revision="1", author="demo", human=False, blind=True, exposure=["public"],
                query="걷다", intent="보행 표현", variant="walk", mode="smart",
                split="example", sample="natural", gold=[[7, 16]], alternatives=[],
                reason="걷다의 과거형", exhaustive=True)


def spans(row, values):
    text = row["text"].encode()
    result = []
    for a, b in values:
        if type(a) is not int or type(b) is not int or not 0 <= a < b <= len(text):
            raise ValueError("span bounds")
        text[:a].decode()
        text[a:b].decode()
        result.append((a, b))
    if len(set(result)) != len(result):
        raise ValueError("duplicate span")
    return sorted(result)


def choices(row, decision):
    return {tuple(spans(row, hits)) for hits in [decision["gold"], *decision["alternatives"]]}


def index(rows):
    result = {r["id"]: r for r in rows}
    if len(result) != len(rows):
        raise ValueError("duplicate ID")
    return result


def split_keys(row):
    return {(key, row[key]) for key in ("document", "author", "group", "variant")} | {
        ("query", canonical(row["query"]))
    }


def check(rows, history):
    index(rows)
    audit = Leakage()
    demo = example()
    public_keys = split_keys(demo)
    for text in history:
        audit.insert([text], history=True)
    seen = {}
    pairs = set()
    for r in rows:
        for key, value in demo.items():
            if type(r[key]) is not type(value) or isinstance(value, str) and not r[key].strip():
                raise ValueError(key)
        if r["sha256"] != digest(r["text"]):
            raise ValueError("document hash")
        if r["split"] not in ("dev", "final", "example") or r["sample"] not in ("natural", "challenge"):
            raise ValueError("partition")
        keys = split_keys(r)
        if r["split"] == "final":
            if r["exposure"] or not r["human"] or not r["blind"] or not r["exhaustive"]:
                raise ValueError("exposed or non-human")
            if not public_keys.isdisjoint(keys):
                raise ValueError("split leak: public example")
        choices(r, r)
        audit.claim(r["split"], keys)
        pair = (r["document"], r["query"], r["mode"])
        if pair in pairs:
            raise ValueError("duplicate pair")
        pairs.add(pair)
        doc = r["document"]
        identity = tuple(r[k] for k in ("sha256", "revision", "group", "genre", "source", "license"))
        if doc not in seen and not audit.insert([r["text"]]):
            raise ValueError("duplicate or near duplicate")
        if seen.setdefault(doc, identity) != identity:
            raise ValueError("document changed")


def checksum(rows):
    return digest(json.dumps(rows, sort_keys=True, ensure_ascii=False))


def observations(data, native):
    rows = data["rows"]
    if checksum(rows) != data["sha256"]:
        raise ValueError("freeze changed")
    index(rows)
    groups = defaultdict(list)
    result = []
    for row in rows:
        if row["status"] == "agreed":
            groups[row["mode"]].append(row)
    for mode, batch in groups.items():
        if mode not in ("smart", "exact", "broad", "precise", "fuzzy", "recall"):
            result.extend(dict(id=r["id"], status="unsupported", spans=[]) for r in batch)
            continue
        requests = [dict(text=r["text"], query=r["query"], scope=r.get("scope", "raw"),
                         derived=r.get("derived", False)) for r in batch]
        for row, response in zip(batch, native(mode, requests), strict=True):
            complete = (response["verification"] == response["enumeration"] == "complete"
                        and response["limited"] is False)
            found = sorted({tuple(hit["span"]) for hit in response["hits"]})
            result.append(dict(id=row["id"], spans=spans(row, found),
                               status="complete" if complete else "incomplete"))
    return result


def freeze(rows, reviews):
    decisions = index(reviews)
    frozen = []
    for row in rows:
        review = decisions.pop(row["id"], None)
        agreed = bool(review and review["sha256"] == row["sha256"]
                      and review["query"] == row["query"] and review["mode"] == row["mode"]
                      and review["intent"] == row["intent"] and review["reviewer"].strip()
                      and review["reviewer"].strip() != row["author"].strip()
                      and review["blind"] is True and review["reason"].strip()
                      and (row["split"] == "example" or review["human"] is True)
                      and choices(row, row) == choices(row, review))
        frozen.append(dict(row, decision=review, status="agreed" if agreed else "pending"))
    if decisions:
        raise ValueError("unknown review")
    return dict(rows=frozen, sha256=checksum(frozen))


def summarize(batch, seed):
    totals = defaultdict(Counter)
    queries = defaultdict(list)
    groups = defaultdict(list)
    genres = defaultdict(set)
    counts = Counter()
    for row, result in batch:
        key = (row["query"], row["mode"])
        state = result["status"]
        if state not in ("complete", "incomplete", "unsupported"):
            raise ValueError("status")
        counts[state] += 1
        genres[row["genre"]].add(row["query"])
        actual = spans(row, result["spans"])
        gold = min(choices(row, row), key=lambda g: (len(set(g) ^ set(actual)), g))
        if state == "complete":
            totals["document"].update(matrix([1] if gold else [], [1] if actual else []))
            totals["span"].update(matrix(gold, actual))
            totals["overlap"].update(span_counts(gold, actual, True))
        ok = state == "complete" and tuple(actual) == gold
        groups[row["group"]].append(ok)
        queries[key].append(ok)
    rng = random.Random(seed)
    units = [(sum(values), len(values)) for values in groups.values()]
    samples = []
    for _ in range(1000):
        hits, sizes = zip(*rng.choices(units, k=len(units)))
        samples.append(sum(hits) / sum(sizes))
    samples.sort()
    metrics = {k: detection_metrics(v) for k, v in totals.items()}
    return dict(pairs=len(batch), queries=len({k[0] for k in queries}), query_modes=len(queries),
                genres={g: len(q) for g, q in genres.items()},
                query_success=sum(map(all, queries.values())) / len(queries),
                incomplete=counts["incomplete"], incomplete_rate=ratio(counts["incomplete"], len(batch)),
                unsupported=counts["unsupported"], pair_success_ci95=[samples[24], samples[974]],
                raw=metrics, contract_adjusted=metrics, contract_reviews=0)


def score(data, observations, seed):
    rows = data["rows"]
    if data["sha256"] != checksum(rows):
        raise ValueError("freeze changed")
    results = index(observations)
    batches = defaultdict(list)
    pending = 0
    independent = set()
    for row in rows:
        if row["status"] != "agreed":
            pending += 1
            continue
        result = results.pop(row["id"], None)
        if result is None:
            raise ValueError("missing observation")
        if row["split"] == "final":
            independent.add(row["query"])
        batches[row["split"] + "/" + row["sample"]].append((row, result))
    if results:
        raise ValueError("unknown or pending observation")
    return dict(sha256=data["sha256"], seed=seed, pending=pending, independent=len(independent),
                groups={k: summarize(v, seed) for k, v in batches.items()})


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["template", "example", "collect", "freeze", "observe", "score"])
    parser.add_argument("--history", action="append", type=Path, default=[])
    parser.add_argument("input", nargs="?")
    parser.add_argument("decisions", nargs="?")
    parser.add_argument("--seed", type=int, default=220)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if args.action == "template":
        result = [{k: None for k in example()} | dict(genre=genre, split="final")
                  for genre in ("코드 주석", "기술 문서", "업무 행정", "일상 대화", "기사")
                  for _ in range(20)]
    elif args.action == "example":
        result = [example()]
    elif args.action == "observe":
        from observe import native
        result = observations(load(args.input), native)
    elif args.action == "score":
        result = score(load(args.input), load(args.decisions), args.seed)
    else:
        rows = load(args.input)
        def history():
            for path in args.history:
                with path.open(encoding="utf-8") as stream:
                    for line in stream:
                        yield json.loads(line)["text"]
            if any(r["split"] != "example" for r in rows):
                yield from historical()
                for doc in documents():
                    yield doc["text"]
            if any(r["split"] == "final" for r in rows):
                yield example()["text"]
        check(rows, history())
        if args.action == "collect":
            result = [{k: row[k] for k in ("id", "text", "query", "intent", "mode", "sha256")}
                      for row in rows]
        else:
            result = freeze(rows, load(args.decisions))
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(result, stream, ensure_ascii=False, sort_keys=True, indent=2)


if __name__ == "__main__":
    main()
