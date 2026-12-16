"""두 빌드 공통 순위의 합집합에서 빌드와 경로를 숨긴다."""
from freeze import read,write,sha
from seal import ROOT
import sys
out=ROOT/("reserve" if "--reserve" in sys.argv else "sealed")
rows={}
for name in ("base","final"):
    for r in read(out/(name+"-sample.tsv")):
        rows[r["key"]]=r
lines=(out/"hold.txt").read_text().splitlines()
def blind():
    for i,k in enumerate(sorted(rows,key=lambda k:sha("hide/"+k)),1):
        r=rows[k]
        s=lines[int(r["line"])-1]
        assert sha(s)==r["hash"]
        a,b=int(r["a"]),int(r["b"])
        t=s.encode()
        yield i,k,r["query"],t[:a].decode(),t[a:b].decode(),t[b:].decode()
write(out/"blind.tsv","n key q left word right",blind())
print(len(rows))
