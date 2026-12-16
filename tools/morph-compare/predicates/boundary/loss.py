"""같은 제약을 공유하는 행을 어절별로 정렬하고 원래 좌표를 유지한다."""
import csv
import sys
import re
from collections import Counter,defaultdict
from pathlib import Path
from freeze import read,write
delta,source,out=map(Path,sys.argv[1:])
items=defaultdict(list)
for n,r in enumerate(read(delta),1):
    items[int(r["line"])].append((n,r))
counts=Counter()
def rows():
    with source.open() as f:
        for i,line in enumerate(f,1):
            if i not in items:
                continue
            data=line.rstrip("\n").encode()
            for n,r in items[i]:
                a,b=int(r["a"]),int(r["b"])
                left,form,right=data[:a].decode(),data[a:b].decode(),data[b:].decode()
                pre=re.search(r"\w*$",left)[0]
                tail=re.match(r"\w*",right)[0]
                counts[pre]+=1
                yield n,i,pre,form,tail,left[-18:],right[:15]
write(out,"n line pre form tail left right",rows())
print(counts.most_common(100))
