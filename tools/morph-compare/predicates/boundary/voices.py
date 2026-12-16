"""인용형 후보 전수와 기존 본 검사에 없는 리다 질의를 각각 대조한다."""
import sys
import unicodedata
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from scan import run
from freeze import write,read
from delta import compare

base,trial,data,source,folder=map(Path,sys.argv[1:])
folder.mkdir(exist_ok=True)
with source.open() as lines,(folder/"quotes.txt").open("w") as out:
    ids=[]
    for i,s in enumerate(lines,1):
        if "리라는" in unicodedata.normalize("NFC",s):
            out.write(s)
            ids.append(i)
for mode in ("quotes","suffix"):
    corpus = folder/"quotes.txt" if mode=="quotes" else source
    queries = [r["lemma"] for r in read(Path("target/grammar/queries.tsv"))] if mode=="quotes" else ["리다"]
    paths = []
    for name,exe in [("base",base),("end",trial)]:
        dest=folder/(name+mode)
        dest.mkdir(exist_ok=True)
        paths.append(dest)
        with ThreadPoolExecutor(5) as pool:
            write(dest/"manifest.tsv","query count exit sha256",pool.map(run,((exe,data,corpus,dest,q) for q in queries)))
    rows=list(compare(*paths))
    print(mode,len(rows),flush=True)
    write(folder/(mode+".tsv"),"query line a b kind c0 d0 r0 c1 d1 r1",
          ((q,ids[i-1] if mode=="quotes" else i,*r) for q,i,*r in rows))
