"""범위와 근거 및 상태의 차이를 보존하고 블라인드 검수 자료를 분리한다."""

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path


def write(file, value):
    print(json.dumps(value, ensure_ascii=False, sort_keys=True), file=file)


def read(path, inputs):
    results = {}
    for line in path.read_text().splitlines():
        index, mode, enumeration, status, profile, limited, hits, _ = json.loads(line)
        key = index, mode
        if key in results or enumeration != "complete":
            raise ValueError((path, key, enumeration))
        text = inputs[index]["text"].encode()
        for (start, end), surface, fragments, _, _ in hits:
            if not 0 <= start < end <= len(text) or text[start:end].decode() != surface:
                raise ValueError((path, key, start, end))
            for a, b in fragments:
                if not start <= a < b <= end:
                    raise ValueError((path, key, a, b))
                text[a:b].decode()
        results[key] = dict(verification=status, profile=profile, limited=limited,
                            hits=hits, enumeration=enumeration)
    if len(results) != len(inputs) * 2:
        raise ValueError(path)
    return results


def spans(result):
    return [tuple(h[0]) for h in result["hits"]]


def pair_ranges(left, right):
    """정확 일치 이후 남은 범위의 최대 겹침 대응과 양쪽 잔여를 반환한다."""
    # 먼저 끝나는 구간에 가장 빨리 끝나는 상대를 준다. 다른 최대 대응에서
    # 두 상대를 바꿔도 양쪽의 늦은 구간은 여전히 서로 겹친다.
    available = sorted(right - left, key=lambda r: (r[1], r[0]))
    pairs, unmatched = [], []
    for a, b in sorted(left - right, key=lambda r: (r[1], r[0])):
        for i, (c, d) in enumerate(available):
            if a < d and c < b:
                pairs.append(((a, b), available.pop(i)))
                break
        else:
            unmatched.append((a, b))
    return pairs, sorted(unmatched), sorted(available)


def score(counts, expected, result):
    order = spans(result)
    actual = set(order)
    counts["documents"] += 1
    counts["tp" if expected and actual else "fp" if actual else "fn" if expected else "tn"] += 1
    counts["incomplete"] += result["verification"] != "complete"
    counts["matched"] += len(expected & actual)
    counts["extra"] += len(actual - expected)
    counts["lost"] += len(expected - actual)
    counts["duplicates"] += len(order) - len(actual)


def metrics(tp, fp, fn):
    return [x / y if y else None for x, y in
            [(tp, tp + fp), (tp, tp + fn), (2 * tp, 2 * tp + fp + fn)]]


def compare(args):
    inputs = {}
    for line in args.inputs.read_text().splitlines():
        r = json.loads(line)
        if r["index"] in inputs or sha256(r["text"].encode()).hexdigest() != r["sha256"]:
            raise ValueError(r["index"])
        inputs[r["index"]] = r
    if sorted(inputs) != list(range(17000)):
        raise ValueError("expected 17000 unique input indices")
    before, after = [read(p, inputs) for p in [args.before, args.after]]
    counts = defaultdict(Counter)
    samples = defaultdict(list)
    args.output.mkdir(parents=True, exist_ok=True)
    with (args.output / "ledger.jsonl").open("w") as ledger:
        for index, r in sorted(inputs.items()):
            expected = set(map(tuple, r["spans"]))
            labels = {k: v for k, v in r.items() if k != "text"}
            identical = True
            for mode in (False, True):
                a, b = before[index, mode], after[index, mode]
                for side, result in (("A", a), ("B", b)):
                    score(counts[side, r["group"], mode], expected, result)
                old, new = set(spans(a)), set(spans(b))
                delta = expected ^ new
                identical &= not delta and a == b and b["verification"] == "complete"
                if delta or a != b or b["verification"] != "complete":
                    moved, removed, added = pair_ranges(old, new)
                    overlaps, missed, extra = pair_ranges(expected, new)
                    write(ledger, dict(**labels, precise=mode, A=a, B=b, moved=moved,
                                       added=added, removed=removed, overlaps=overlaps,
                                       unpaired_gold=missed, unpaired_hits=extra,
                                       extra=sorted(new - expected), lost=sorted(expected - new)))
            stratum = r["group"], r["query"].split(":")[0], bool(expected)
            token = sha256(f"20261217|{index}".encode()).hexdigest()
            samples[stratum, identical].append((token, index))
    with (args.output / "blind.jsonl").open("w") as blind, (args.output / "key.jsonl").open("w") as key:
        chosen = [pair for (_, same), rows in samples.items()
                  for pair in (sorted(rows)[:3] if same else rows)]
        for token, i in sorted(chosen):
            r = inputs[i]
            write(blind, dict(token=token, query=r["query"], text=r["text"]))
            write(key, dict(token=token, index=i, spans=r["spans"]))
    for (side, group, precise), c in sorted(counts.items()):
        print(side, group, precise, dict(c),
              metrics(c["tp"], c["fp"], c["fn"]),
              metrics(c["matched"], c["extra"], c["lost"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "before", "after", "output"):
        parser.add_argument(name, type=Path)
    compare(parser.parse_args())
