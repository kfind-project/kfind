"""원문별 실제 반환의 경로와 좌표를 대조한다."""
import sys
from concurrent.futures import ThreadPoolExecutor
from collections import defaultdict
from freeze import read,write,OLD,SRC,OUT,sha
from limits import run

binary,data,name=sys.argv[1:]
grouped=defaultdict(list)
for i,r in enumerate(read(OUT/"blind.tsv"),1):
    grouped[r["q"]].append((i,r["id"],r["left"]+r["word"]+r["right"]))
reserve=(SRC/"reserve.txt").read_text().splitlines()
for r in read(OLD/"passive.tsv"):
    text=reserve[int(r["line"])-1]
    assert sha(text)==r["hash"]
    grouped[r["query"]].append((0,"p"+r["line"]+r["query"],text))


def inspect(q):
    rows=grouped[q]
    status,results,err=run(q,[r[-1] for r in rows],binary,data)
    assert status in (0,1)
    for j,(i,key,_) in enumerate(rows,1):
        hits=results.get(j,[])
        yield i,key,q,",".join(f"{a}-{b}" for a,b,_ in hits) or "-",",".join("|".join(paths) for _,_,paths in hits) or "-"


with ThreadPoolExecutor(5) as pool:
    write(OUT/(name+".tsv"),"order id query spans rules",
          sorted(row for group in pool.map(lambda q:list(inspect(q)),grouped) for row in group))
