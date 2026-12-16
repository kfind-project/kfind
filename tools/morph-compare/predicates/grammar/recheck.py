"""어미 -람의 직전 관형형 검사만 변경된 빌드를 전체 관련 줄에 다시 적용한다."""
import re
import sys
from concurrent.futures import ThreadPoolExecutor
from freeze import SRC,OUT,OLD,read,write
sys.path.insert(0,str(OLD))
from scan import run

binary,data,base,trial,name=sys.argv[1:]
folder=OUT/name
folder.mkdir(exist_ok=True)
old=OUT/trial
source=SRC/"test.txt" if base=="test" else OUT/"hold.txt"
subset=folder/"lines.txt"
mapping={}
with source.open() as f, subset.open("w") as sample:
    for i,s in enumerate(f,1):
        if "람" in s and re.search("람(?!\\w)",s):
            mapping[i]=len(mapping)+1
            sample.write(s)
index={v:k for k,v in mapping.items()}
print(len(index),flush=True)
def check(q):
    _,_,code,_=run((binary,data,subset,folder,q))
    actual=[]
    with (folder/(q+".tsv")).open() as f:
        for line in f:
            i,hit=line.split("\t",1)
            actual.append((index[int(i)],hit))
    return q,code,actual

queries=[r["lemma"] for r in read((OLD if base=="test" else OUT)/"queries.tsv")]
with ThreadPoolExecutor(3) as pool:
    results=list(pool.map(check,queries))
write(folder/"delta-input.tsv","line local",mapping.items())
if (old/"manifest.tsv").exists():
    def delta():
        for q,code,hits in results:
            previous=set()
            with (old/(q+".tsv")).open() as f:
                for line in f:
                    i,hit=line.split("\t",1)
                    if int(i) in mapping:
                        previous.add((int(i),hit))
            for kind,change in (("add",set(hits)-previous),("drop",previous-set(hits))):
                for i,hit in sorted(change):
                    yield q,i,kind,hit.strip()
    write(folder/"ranges.tsv","query line kind start end c d paths",delta())
