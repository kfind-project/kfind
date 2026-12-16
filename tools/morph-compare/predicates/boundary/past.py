"""정규화 후 우었이 들어가는 원문의 모든 질의에 대해 변경 전후를 비교한다."""
import sys
from unicodedata import normalize
from concurrent.futures import ThreadPoolExecutor
from freeze import OUT, SRC, read,write,sha
from limits import run
from seal import ROOT
first,last,data=sys.argv[1:]
rows=[]
for path in (SRC/"test.txt",OUT/"fresh/hold.txt",ROOT/"sealed/hold.txt"):
    with path.open() as f:
        rows.extend((path,i,s.rstrip("\n")) for i,s in enumerate(f,1) if "우었" in normalize("NFC",s))
texts=[s for p,i,s in rows]
def check(q):
    x,y=(run(q,texts,binary,data)[:2] for binary in (first,last))
    assert x==y,q
    return q,x[0],len(x[1])
write(ROOT/"past-input.tsv","file line hash",((p,i,sha(s)) for p,i,s in rows))
with ThreadPoolExecutor(6) as pool:
    write(ROOT/"past.tsv","query status hits",pool.map(check,[r["lemma"] for r in read(OUT/"queries.tsv")]))
print(len(rows))
