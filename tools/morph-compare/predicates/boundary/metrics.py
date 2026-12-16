"""동일 문서를 함께 재표집하고 원문 범위 오차를 FP와 FN에 각각 반영한다."""
import statistics
from collections import Counter,defaultdict
from pathlib import Path
from random import Random
from freeze import read,write,OUT,SEED
from precision import wilson
from seal import ROOT

import sys
reserve="--reserve" in sys.argv
out=ROOT/("reserve" if reserve else "sealed")
file=Path(__file__).with_name("reserve.txt" if reserve else "judgments.txt")
labels={r["key"]:l for r,l in zip(read(out/"blind.tsv"),"".join(file.read_text().split()),strict=True)}
assert set(labels.values())<=set("VHXU")
docs=defaultdict(lambda:[0,0,0,0])
original={r["lemma"] for r in read(OUT/"queries.tsv")}
def gold(path):
    tp=fp=fn=tn=wrong=0
    for r in read(path):
        expected=r["expected"]
        got=set(r["got"].split(","))-{"-"}
        if expected=="-":
            tn+=not got
        else:
            tp+=expected in got
            fn+=expected not in got
            wrong+=bool(got and expected not in got)
            got.discard(expected)
        fp+=len(got)
    print(path,tp,fp,fn,tn,wrong,tp/(tp+fp),tp/(tp+fn),2*tp/(2*tp+fp+fn))

for i,name in enumerate(("base","final")):
    rows=list(read(out/(name+"-sample.tsv")))
    manifest=list(read(out/name/"manifest.tsv"))
    print(name,len(manifest),sum(int(r["count"]) for r in manifest),Counter(r["exit"] for r in manifest))
    counts=Counter()
    queries=defaultdict(list)
    for r in rows:
        label=labels[r["key"]]
        counts[label]+=1
        value=int(label in "VH")
        queries[r["query"]].append(value)
        d=docs[r["doc"]]
        d[2*i]+=value
        d[2*i+1]+=1
    n=len(rows)
    ok=counts["V"]+counts["H"]
    print(counts,len(queries),statistics.mean(map(statistics.mean,queries.values())))
    for x,y in [(ok,n-counts["U"]),(ok,n),(counts["U"],n)]:
        print(x,y,x/y,wilson(x,y))
    print("추가 질의",Counter(labels[r["key"]] for r in rows if r["query"] not in original))
    write(out/(name+"-rated.tsv"),"doc part hash key query a b verdict",
          ((*(r[k] for k in "doc part hash key query a b".split()),labels[r["key"]]) for r in rows))
    gold(out/(name+"-gold.tsv"))
rng=Random(SEED+"paired")
pairs=list(docs.values())
deltas=[]
for _ in range(2000):
    a,b,c,d=map(sum,zip(*rng.choices(pairs,k=len(pairs))))
    deltas.append(c/d-a/b)
deltas.sort()
print("문서",len(pairs),deltas[49],deltas[1949])
for folder in [OUT,OUT/"fresh"]:
    for tag in ["latest","boundary10" if reserve else "boundary9"]:
        gold(folder/(tag+"-gold.tsv"))
