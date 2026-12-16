"""스트림 마지막 줄 재시도를 제외하고 물리 좌표가 동일한 검증 실패를 한 번 센다."""
from bisect import bisect_right
from tempfile import NamedTemporaryFile
from concurrent.futures import ThreadPoolExecutor
from itertools import accumulate
from pathlib import Path
import sys
from freeze import OUT,HERE,read,write
from seal import ROOT
from limits import run
lines=list(read(OUT/"long.tsv"))
texts=[r["text"] for r in lines]
offsets=[0,*accumulate(len(t.encode())+1 for t in texts)]
manifest=list(read(HERE/"partial-impact.tsv"))
def compare(row):
    q=row["query"]
    for mode in ("1","2","4","adaptive"):
        exe=(ROOT/"win" if mode=="adaptive" else OUT/("build"+mode))/"release/kfind"
        # 마지막 구간의 재검사를 피하도록 빈 줄을 넣는다.
        code,hits,err=run(q,texts,exe,sys.argv[1],corpus.name)
        seen=set()
        for s in err.splitlines():
            if not s.startswith(("missing ","resolve ","unresolved ")):
                continue
            stage,*coords=s.split()
            a,b,c,d=map(int,coords)
            i=bisect_right(offsets,a)-1
            assert offsets[i]<=a<=c<d<=b<offsets[i+1],(mode,q,i,s)
            vals=tuple(v-offsets[i] for v in (a,b,c,d))
            word=texts[i].encode()[vals[0]:vals[1]].decode()
            assert word
            seen.add((int(lines[i]["line"]),*vals,stage))
        assert bool(seen)==(code==2)
        if mode=="1":
            assert any(x[:5]==tuple(int(row[k]) for k in ("line","start","end","coreStart","coreEnd")) for x in seen)
        for values in sorted(seen):
            yield mode,q,*values
with NamedTemporaryFile() as corpus, ThreadPoolExecutor(4) as pool:
    corpus.write(("\n".join(texts)+"\n"*4096).encode())
    corpus.flush()
    rows=[r for group in pool.map(lambda row:list(compare(row)),manifest) for r in group]
write(ROOT/"positions.tsv","mode q line a b c d stage",rows)
for mode in ("1","2","4","adaptive"):
    pending={r[1:7] for r in rows if r[0]==mode}
    base={r[1:7] for r in rows if r[0]=="1"}
    print(mode,len(pending),len({r[1:] for r in pending}),len({r[1:4] for r in pending}),len(base-pending),len(pending-base))
