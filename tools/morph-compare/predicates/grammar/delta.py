"""질의별 해시가 다른 파일만 한 번에 한 쌍씩 읽는다."""
from collections import Counter
from pathlib import Path
import sys
from freeze import read,write,OUT,sha

def compare(base,trial):
    old=list(read(base/"manifest.tsv"))
    new=list(read(trial/"manifest.tsv"))
    for x,y in zip(old,new,strict=True):
        q=x["query"]
        assert q==y["query"]
        if x==y:
            continue
        def load(folder):
            with (folder/(q+".tsv")).open() as f:
                return {tuple(map(int,row[:3])):tuple(row[3:]) for row in (line.rstrip().split("\t") for line in f)}
        left,right=load(base),load(trial)
        for i,a,b in sorted(k for k in left.keys()|right.keys() if left.get(k)!=right.get(k)):
            k=(i,a,b)
            kind="drop" if k not in right else "add" if k not in left else "path"
            yield q,i,a,b,kind,*left.get(k,("-",)*3),*right.get(k,("-",)*3)

if __name__=="__main__":
    base,trial,source=map(Path,sys.argv[1:])
    rows=list(compare(base,trial))
    ids={r[1] for r in rows}
    with source.open() as f:
        texts={i:s.rstrip("\n") for i,s in enumerate(f,1) if i in ids}
    write(OUT/(trial.name+"-delta.tsv"),"query line start end action c0 d0 rule0 c1 d1 rule1 hash",
          ((*r,sha(texts[r[1]])) for r in rows))
    counts=Counter()
    for q,i,a,b,kind,*_ in rows:
        s=texts[i].encode()
        pre=s[:a].decode().split(" ")[-1]
        counts[(kind,q,pre[-1:],s[a:b].decode()[:1])]+=1
    print(len(rows),len(counts))
    print(" ".join(f"{k}{q}:{p}[{s}]{v}" for (k,q,p,s),v in counts.most_common(75)))
