"""새 위키 프로젝트에서 모든 기존 분할과 중복된 구간을 뺀다."""
import sys
import re
from collections import Counter
from freeze import SRC,OUT,OLD,sha,read,write
sys.path.insert(0,str(OLD))
from population import documents,marks

assert OUT.name=="fresh"
counts=Counter()
seen=set()
for split in ("test","dev","gold","reserve"):
    with (SRC/(split+".txt")).open() as f:
        for s in f:
            seen.update(marks(s))
with (OUT/"positions.tsv").open("w") as ids,(OUT/"hold.txt").open("w") as texts:
    print("doc\tpart\thash",file=ids)
    for path in sorted(OUT.glob("*.bz2")):
        for doc,body in documents(path):
            for i,line in enumerate(re.split(r"(?<=[.!?。])\s+|\n+",body)):
                s=line.strip().lstrip("*#:; ").strip()
                if not (10<=len(s)<=160 and " " in s and s.isprintable()):
                    continue
                if re.search(r"[\[\]{}<>|@]|https?:|[0-9][0-9 -]{7,}|[ᄀ-ᇿ]",s):
                    continue
                if len(re.findall("[가-힣]",s))<len(s)*0.55:
                    continue
                keys=marks(s)
                if not keys or seen.intersection(keys):
                    continue
                seen.update(keys)
                print(path.stem+"/"+doc,i,sha(s),sep="\t",file=ids)
                print(s,file=texts)
                counts[path.stem]+=1
write(OUT/"queries.tsv","lemma",((r["lemma"],) for r in read(OUT.parent/"queries.tsv")))
print(counts)
