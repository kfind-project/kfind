"""검수 원장 집계. 반환 전용 표본과 완전 주석을 분리한다."""
from collections import Counter, defaultdict
from math import sqrt
from random import Random
from statistics import mean
from population import HERE, SEED, read, write, digest


def wilson(x,n):
    z=1.959964
    c=x+z*z/2
    d=z*sqrt(x*(1-x/n)+z*z/4)
    return [f"{100*v/(n+z*z):.2f}" for v in (c-d,c+d)]


def rate(a,b):
    return f"{100*a/b:.2f}" if b else "-"


def sample_summary():
    groups=defaultdict(list)
    reviews={r["id"]:r for r in read(HERE/"review.tsv")}
    assert len(reviews)==2638
    errors=defaultdict(list)
    for r in read(HERE/"cards.tsv"):
        v=reviews.pop(r["id"])
        assert v["reason"] and v["contract"] in set("VACHDNPXRU")
        assert v["again"]!="-" or v["initial"] in "VACH" and "drop" not in r["groups"]
        assert v["expected"]==({"U":"?"}.get(v["contract"],"-") if v["contract"] in "NPXRU" else r["a"]+"-"+r["b"])
        groups["union"].append((r,v))
        for key in r["groups"].split(",")+["added" if r["core0"]=="-" else "removed" if r["core1"]=="-" else "shared"]:
            groups[key].append((r,v))
            if key in ("start","end","added","removed"):
                groups[key+"/"+r["location"].split("/")[0]].append((r,v))
                groups[key+"/v:"+r["q"]].append((r,v))
                if v["contract"] in "NPXRU":
                    errors[key,v["contract"]].append(r)
    assert not reviews
    write(HERE/"errors.tsv","sample reason count queries docs",
          ((a,b,len(g),len({r["q"] for r in g}),len({r["location"].rsplit("/",1)[0] for r in g}))
           for (a,b),g in sorted(errors.items(),key=lambda x:-len(x[1]))))
    for group,items in sorted(groups.items()):
        for col in ("raw","contract"):
            queries=defaultdict(list)
            counts=Counter()
            for r,v in items:
                queries[r["q"]].append(int(v[col] in "VACHD"))
                counts[v[col]]+=1
            n=len(items)
            tp=sum(map(sum,queries.values()))
            u=counts["U"]
            macro=mean(map(mean,queries.values()))
            ci=["-","-"]
            if group in ("start","end","added"):
                pairs=[(sum(v),len(v)) for v in queries.values()]
                rng=Random(SEED+group)
                boot=[]
                for _ in range(2000):
                    a,b=zip(*rng.choices(pairs,k=len(pairs)))
                    boot.append(sum(a)/sum(b))
                boot.sort()
                ci=[f"{100*boot[i]:.2f}" for i in (49,1949)]
            yield (group,col,n,len(queries),tp,n-u-tp,u,counts["R"],rate(tp,n-u),rate(tp,n),
                   f"{100*macro:.2f}",*wilson(tp,n),*ci)


def complete():
    rows={(r["card"],r["query"]):r for r in read(HERE/"gold.tsv")}
    for version in ("tag","start","end"):
        totals=defaultdict(Counter)
        seen=set()
        for r in read(HERE/f"gold-{version}.tsv"):
            key=r["card"],r["query"]
            v=rows[key]
            assert key not in seen and r["expected"]==v["expected"]
            seen.add(key)
            for group in ("all",v["role"],v["doc"].split("/")[0]):
                totals[group].update({k:int(r[k]) for k in ("tp","fp","fn","tn")})
                totals[group]["wrong"]+=int(r["fn"]=="1" and int(r["fp"])>0)
        assert seen==rows.keys()
        for group,c in totals.items():
            a,b,d,e=(c[k] for k in ("tp","fp","fn","tn"))
            p=a+d
            for kind in ("raw","contract"):
                yield (version,group,kind,a,b,d,e,c["wrong"],rate(a,a+b),rate(a,p),rate(2*a,2*a+b+d),
                       *(wilson(a,p) if p else ["-","-"]))


if __name__=="__main__":
    write(HERE/"precision.tsv","group kind n queries tp fp unsure range precision conservative macro lo hi clusterLo clusterHi",sample_summary())
    write(HERE/"recall.tsv","version group kind tp fp fn tn range precision recall f1 lo hi",complete())
