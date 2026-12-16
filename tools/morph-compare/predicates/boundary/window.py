"""긴 원문 280개에서 네 구현의 상태와 위치, 실행 시간을 같은 질의로 비교한다."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import perf_counter
import sys
from freeze import HERE, OUT, read, write
from limits import run
from seal import ROOT

data=sys.argv[1]
lines=list(read(OUT/"long.tsv"))
texts=[r["text"] for r in lines]
queries=[r["query"] for r in read(HERE/"partial-impact.tsv")]
audit={(r["query"],int(r["line"]),int(r["start"]),int(r["end"])):r["assessment"]
       for r in read(HERE/"limit-delta.tsv") if r["factor"]=="4" and r["change"]=="+"}
assert Counter(audit.values())=={"V":97,"X":47,"U":22}
def compare(q):
    result=[]
    for mode in ("1","2","4","adaptive"):
        binary=(ROOT/"win" if mode=="adaptive" else OUT/("build"+mode))/"release/kfind"
        start=perf_counter()
        status,hits,err=run(q,texts,binary,data)
        elapsed=perf_counter()-start
        calls=[s for s in err.splitlines() if s.startswith(("missing ","resolve ","unresolved "))]
        keys={(q,int(lines[i-1]["line"]),a,b) for i,x in hits.items() for a,b,_ in x}
        if mode=="1":
            base=keys
        review=Counter(audit.get(k,"new") for k in keys-base)
        result.append((q,mode,status,len(keys),len(calls),round(elapsed*1000,2),len(base-keys),
                       *(review[k] for k in ("V","X","U","new"))))
    return result
with ThreadPoolExecutor(4) as pool:
    rows=[r for group in pool.map(compare,queries) for r in group]
write(ROOT/"windows.tsv","q mode status hits failedCalls ms lost valid invalid unsure extra",rows)
for mode in ("1","2","4","adaptive"):
    batch=[r for r in rows if r[1]==mode]
    print(mode,sum(r[2]==2 for r in batch),max(r[5] for r in batch),
          [sum(r[i] for r in batch) for i in (3,4,6,7,8,9,10)])
