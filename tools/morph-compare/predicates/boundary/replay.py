"""이전 후보에서 달라진 원문 전체를 질의별로 다시 실행해 숨어 있던 겹침을 확인한다."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sys
from freeze import read,write
from seal import ROOT
from limits import run

base,trial,data,*names=sys.argv[1:]
groups=defaultdict(dict)
for name in names:
    coords=list(read(ROOT/(name+"-delta.tsv")))
    for c in read(ROOT/(name+"-ctx.tsv")):
        r=coords[int(c["n"])-1]
        groups[r["query"]][r["line"]]=c["left"]+c["token"]+c["right"]
def compare(q):
    lines=list(groups[q].items())
    texts=[s for _,s in lines]
    first,last=[run(q,texts,b,data)[1] for b in (base,trial)]
    for i,(n,s) in enumerate(lines,1):
        raw=s.encode()
        a,b=[{(l,h):p for l,h,p in hits.get(i,[])} for hits in (first,last)]
        for l,h in sorted(a.keys()^b.keys()):
            yield n,("drop" if (l,h) in a else "add"),q,raw[:l].decode(),raw[l:h].decode(),raw[h:].decode()
with ThreadPoolExecutor(5) as pool:
    write(ROOT/(Path(trial).name+"-replay.tsv"),"n action q left token right",
          (r for batch in pool.map(lambda q:list(compare(q)),groups) for r in batch))
