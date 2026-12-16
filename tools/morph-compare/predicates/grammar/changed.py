"""삭제된 경로별 최소 해시와 변경 유형별 무작위 100건을 가림 검수용으로 추출한다."""
from collections import Counter
from freeze import OUT,SRC,SEED,read,write,sha

for name,source in (("end",SRC/"test.txt"),("candidate",OUT/"hold.txt")):
    rows=list(read(OUT/(name+"-final.tsv")))
    assert all(r["action"]=="drop" for r in rows)
    path=set()
    groups=Counter()
    selected=[]
    for r in sorted(rows,key=lambda r:sha(SEED+r["hash"]+r["query"]+r["start"])):
        group="명사" if r["rule0"]=="structural.ending-path" or "directive-ram" in r["rule0"] else "파생"
        groups[group]+=1
        k=(r["query"],r["rule0"])
        if k not in path or groups[group]<=100:
            selected.append(r)
        path.add(k)
    ids={int(r["line"]) for r in selected}
    with source.open() as stream:
        lines={i:s.rstrip("\n") for i,s in enumerate(stream,1) if i in ids}
    print(name,groups,len(path),len(selected))
    for j,r in enumerate(selected,1):
        line=lines[int(r["line"])]
        assert sha(line)==r["hash"]
        s=line.encode()
        a,b=int(r["start"]),int(r["end"])
        print(j,r["query"][0]+s[:a].decode()[-8:]+"["+s[a:b].decode()+"]"+s[b:].decode()[:3])
    write(OUT/(name+"-sample-delta.tsv")," ".join(rows[0]),(r.values() for r in selected))
