"""변경 좌표별 원문과 형태를 로컬 검수용으로 펼친다."""
import sys
from collections import defaultdict
from freeze import read,write,sha
from pathlib import Path
source,delta,out=map(Path,sys.argv[1:])
groups=defaultdict(list)
for n,row in enumerate(read(delta),1):
    groups[int(row["line"])].append((n,row))

def contexts():
    with source.open() as f:
        for line,text in enumerate(f,1):
            if line not in groups:
                continue
            text=text.rstrip("\n")
            for n,r in groups[line]:
                assert sha(text)==r["hash"]
                a,b=int(r["start"]),int(r["end"])
                raw=text.encode()
                yield n,r["action"],r["query"],raw[:a].decode(),raw[a:b].decode(),raw[b:].decode()
write(out,"n action q left token right",contexts())
