"""동결한 문장·질의의 주석 범위 안에서 정확한 위치 집합을 대조한다."""
from collections import Counter,defaultdict
import hashlib
from pathlib import Path
import sys
from population import HERE,ROOT,read,write
from probe import search,spans,paths


def ranges(encoded):
    if encoded == "-":
        return set()
    result = set()
    for pair in encoded.split(","):
        a, b = pair.split("-")
        if not 0 <= int(a) < int(b):
            raise ValueError(pair)
        result.add((int(a), int(b)))
    return result


def compare(expected, actual, target=None):
    gold, found = ranges(expected), ranges(actual)
    outside = set()
    if target is not None:
        (a, b), = ranges(target)
        if any(x >= b or y <= a for x, y in gold):
            raise ValueError("목표 밖 정답")
        outside = {(x, y) for x, y in found if x >= b or y <= a}
        found -= outside
    return (len(found & gold), len(found - gold), len(gold - found),
            int(not gold and not found), len(outside))


def run(binary, data, output, scope="target", annotations=None):
    if scope not in ("target", "sentence", "historical"):
        raise ValueError(scope)
    if scope == "sentence" and not annotations:
        raise ValueError("전체 문장 검수표 필요")
    reviewed = {}
    if annotations:
        for row in read(Path(annotations)):
            k = row["card"], row["query"]
            if k in reviewed or row["scope"] != scope:
                raise ValueError(k)
            reviewed[k] = row
    texts=(ROOT/"gold.txt").read_text().splitlines()
    groups=defaultdict(list)
    targets = {}
    for row in read(HERE/"gold.tsv"):
        if row["role"] in ("W", "U"):
            targets[row["card"]] = row["expected"]
        groups[row["query"]].append(row)
    results=[]
    counts=defaultdict(Counter)
    for q,rows in groups.items():
        inputs=[texts[int(r["line"])-1] for r in rows]
        for r,s,hits in zip(rows,inputs,search(binary,data,q,inputs),strict=True):
            assert hashlib.sha256(s.encode()).hexdigest()==r["hash"]
            actual=spans(hits)
            gold=r["expected"]
            if annotations:
                decision = reviewed.pop((r["card"], q))
                if decision["hash"] != r["hash"]:
                    raise ValueError(r["card"])
                gold = decision["expected"]
            target = targets[r["card"]] if scope == "target" else None
            tp, fp, fn, tn, outside = compare(gold, actual, target)
            counts[r["role"]].update(tp=tp,fp=fp,fn=fn,tn=tn,wrong=int(fn and fp>0))
            results.append((r["card"],q,gold,actual,spans(hits,"core"),paths(hits),tp,fp,fn,tn,outside,scope))
    if reviewed:
        raise ValueError(next(iter(reviewed)))
    write(output,"card query expected actual core paths tp fp fn tn outside scope",results)
    print(dict(counts))


if __name__=="__main__":
    run(*map(Path, sys.argv[1:4]), *sys.argv[4:])
