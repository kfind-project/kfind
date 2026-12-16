"""동결한 문장·질의의 전체 반환을 정답과 대조한다."""
from collections import Counter,defaultdict
import hashlib
from pathlib import Path
import sys
from population import HERE,ROOT,read,write
from probe import search,spans,paths


def run(binary,data,output):
    texts=(ROOT/"gold.txt").read_text().splitlines()
    groups=defaultdict(list)
    for row in read(HERE/"gold.tsv"):
        groups[row["query"]].append(row)
    results=[]
    counts=defaultdict(Counter)
    for q,rows in groups.items():
        inputs=[texts[int(r["line"])-1] for r in rows]
        for r,s,hits in zip(rows,inputs,search(binary,data,q,inputs),strict=True):
            assert hashlib.sha256(s.encode()).hexdigest()==r["hash"]
            actual=spans(hits)
            gold=r["expected"]
            tp=int(gold!="-" and gold in actual.split(","))
            fp=len(hits)-tp
            fn=int(gold!="-")-tp
            tn=int(gold=="-" and not hits)
            counts[r["role"]].update(tp=tp,fp=fp,fn=fn,tn=tn,wrong=int(fn and fp>0))
            results.append((r["card"],q,gold,actual,spans(hits,"core"),paths(hits),tp,fp,fn,tn))
    write(output,"card query expected actual core paths tp fp fn tn",results)
    print(dict(counts))


if __name__=="__main__":
    run(*map(Path,sys.argv[1:]))
