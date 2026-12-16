"""두 빌드의 같은 반환은 같은 점수로 추출한다. 원문은 로컬에만 둔다."""
from collections import Counter,defaultdict
from heapq import heappush, heapreplace
from population import ROOT,HERE,relations,read,write,digest
import hashlib
import sys


def keep(heap,n,rank,item):
    v=(-int(rank,16),item)
    if len(heap)<n:
        heappush(heap,v)
    elif v>heap[0]:
        heapreplace(heap,v)


def locations():
    yield ""
    with (ROOT/"locations.tsv").open() as stream:
        for line in stream:
            if line.startswith("test\t"):
                _,doc,part,_=line.split("\t")
                yield doc+"/"+part


def hits(path):
    with path.open() as stream:
        for line in stream:
            i,a,b,x,y,rule=line.rstrip("\n").split("\t")
            yield (int(i),int(a),int(b)),(x+"-"+y,rule)


def union(q,old,new):
    a=ROOT/"before"/(q+".tsv")
    b=ROOT/"final"/(q+".tsv")
    if old==new:
        for key,item in hits(a):
            yield key,item,item
        return
    # 문장 단위로 비교해 밀집 질의도 한 번에 한 문장만 보존한다.
    from itertools import groupby
    def sentences(path):
        last=0
        for i,g in groupby(hits(path),lambda row:row[0][0]):
            assert i>last
            last=i
            yield i,dict(g)
    x,y=sentences(a),sentences(b)
    end=(float("inf"),{})
    l,r=next(x,end),next(y,end)
    while l!=end or r!=end:
        i=min(l[0],r[0])
        left=l[1] if l[0]==i else {}
        right=r[1] if r[0]==i else {}
        for k in sorted(left.keys()|right.keys()):
            yield k,left.get(k),right.get(k)
        if l[0]==i:
            l=next(x,end)
        if r[0]==i:
            r=next(y,end)


def sample():
    where=list(locations())
    builds=["before","final"]
    manifests=[{r["query"]:r for r in read(ROOT/k/"manifest.tsv")} for k in builds]
    pools=defaultdict(list)
    rs=list(relations())
    summaries=[]
    by_whole=defaultdict(list)
    for w,f,l,h in rs:
        by_whole[w].append((w,f,l,h))
    observations=Counter()
    targets=defaultdict(lambda:defaultdict(list))
    for w in by_whole:
        for (i,a,b),_ in hits(ROOT/"final"/(w+".tsv")):
            for key in by_whole[w]:
                _,f,l,h=key
                observations[key,"W"]+=1
                targets[f][i,a,b].append((key,"F"))
                targets[h][i,a+len(l.encode()),b].append((key,"H"))
    for row in read(HERE/"queries.tsv"):
        q=row["lemma"]
        old,new=(x[q] for x in manifests)
        rare=int(new["count"])<1000
        counts=Counter()
        mapping=targets.pop(q,{})
        for (i,a,b),x,y in union(q,old["sha256"],new["sha256"]):
            loc=where[i]
            domain=loc.split("/",1)[0]
            k=f"{q}/{loc}/{a}/{b}"
            score=digest(k)
            entry=(i,q,a,b,*(x or ("-","-")),*(y or ("-","-")))
            if x:
                keep(pools["start"],2000,score,entry)
                counts[domain,"start"]+=1
            if y:
                keep(pools["end"],2000,score,entry)
                counts[domain,"end"]+=1
                for key,role in mapping.get((i,a,b),()):
                    observations[key,role]+=1
            if not x or not y:
                category="add" if y else "drop"
                counts[domain,category]+=1
                keep(pools[category],250,digest("change/"+k),entry)
            elif x!=y:
                counts[domain,"path"]+=1
                keep(pools["path"],60,digest("path/"+k),entry)
            if y:
                category=("rare" if rare else "aux" if "auxiliary" in y[1] else
                          "hom" if "lexical." in y[1] or "|" in y[1] else
                          "head" if "/H" in row["keys"] and a>0 else "")
                if category:
                    keep(pools[category],75,digest("risk/"+k),entry)
        assert sum(counts[t,"start"] for t in ("kowikinews","kowikisource","petition"))==int(old["count"])
        for t in ("kowikinews","kowikisource","petition"):
            summaries.append((q,t,old["exit"],new["exit"],*(counts[t,r] for r in ("start","end","add","drop","path"))))
    write(HERE/"counts.tsv","query domain oldExit newExit start end add drop path",summaries)
    write(HERE/"observed.tsv","whole first link head wholeHits sharedFirst alignedHead",
          ((*key,*(observations[key,role] for role in "WFH")) for key in rs))
    cards=defaultdict(list)
    for label,heap in pools.items():
        for _,entry in heap:
            cards[entry].append(label)
    items=sorted(cards,key=lambda e:digest("blind/"+str(e[:4])))
    needed={e[0] for e in items}
    with (ROOT/"test.txt").open() as stream:
        sentences={i:s.rstrip("\n") for i,s in enumerate(stream,1) if i in needed}
    rows=[]
    for n,e in enumerate(items,1):
        i,q,a,b=e[:4]
        s=sentences[i]
        rows.append((n,*e,where[i],hashlib.sha256(s.encode()).hexdigest(),",".join(sorted(cards[e]))))
    write(HERE/"cards.tsv","id line q a b core0 rules0 core1 rules1 location hash groups",rows)
    print(len(rows),{k:len(v) for k,v in pools.items()})


def display(ids):
    rows={int(r["id"]):r for r in read(HERE/"cards.tsv")}
    needed={int(rows[n]["line"]) for n in ids}
    with (ROOT/"test.txt").open("rb") as stream:
        texts={i:s.rstrip(b"\n") for i,s in enumerate(stream,1) if i in needed}
    for n in ids:
        r=rows[n]
        s=texts[int(r["line"])]
        assert hashlib.sha256(s).hexdigest()==r["hash"]
        a,b=int(r["a"]),int(r["b"])
        left,hit,right=s[:a].decode(),s[a:b].decode(),s[b:].decode()
        if len(ids)>12:
            left,right=left[-5:],right[:5]
        print(n,r["q"][:-1],left+"["+hit+"]"+right)


if __name__=="__main__":
    if len(sys.argv)==1:
        sample()
    elif sys.argv[1]=="range":
        display(range(int(sys.argv[2]),int(sys.argv[3])+1))
    else:
        display(list(map(int,sys.argv[1:])))
