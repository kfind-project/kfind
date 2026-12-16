"""고정 어절 정답과 균등 표본은 다른 분모로 채점한다."""
import sys
from concurrent.futures import ThreadPoolExecutor
from collections import defaultdict
from freeze import OUT,read,write,sha
from limits import run

binary,data,name,*source=sys.argv[1:]
lines=(OUT/(source[0] if source else "hold.txt")).read_text().splitlines()
groups=defaultdict(list)
for r in read(OUT/"gold.tsv"):
    groups[r["query"]].append(r)


def score(q):
    group=groups[q]
    texts=[lines[int(r["line"])-1] for r in group]
    code,hits,_=run(q,texts,binary,data)
    for i,(r,s) in enumerate(zip(group,texts),1):
        a,b=int(r["start"]),int(r["end"])
        assert s.encode()[a:b].decode()==r["surface"] and sha(s)==r["hash"]
        spans=[f"{x}-{y}" for x,y,_ in hits.get(i,[]) if x<b and y>a]
        yield r["line"],q,a,b,r["expected"],",".join(spans) or "-",code


with ThreadPoolExecutor(5) as pool:
    write(OUT/(name+"-gold.tsv"),"line query start end expected got exit",
          (r for group in pool.map(lambda q:list(score(q)),groups) for r in group))
