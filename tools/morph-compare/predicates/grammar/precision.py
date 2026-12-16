"""양쪽 표본의 동일성을 확인하고 판정 유보를 포함한 구간을 계산한다."""
from collections import Counter, defaultdict
from math import sqrt
from random import Random
import statistics
from freeze import HERE,OUT,SEED,read,write


def bootstrap(rows,key):
    groups=defaultdict(list)
    for r,value in rows:
        groups[r[key]].append(value)
    pairs=[(sum(group),len(group)) for group in groups.values()]
    rng=Random(SEED+key)
    rates=[]
    for _ in range(2000):
        draw=rng.choices(pairs,k=len(pairs))
        rates.append(sum(x for x,_ in draw)/sum(y for _,y in draw))
    rates.sort()
    return len(pairs),statistics.mean(x/y for x,y in pairs),rates[49],rates[1949]


def wilson(x,n):
    z=1.95996398454
    p=x/n
    mid=p+z*z/(2*n)
    width=z*sqrt((p*(1-p)+z*z/(4*n))/n)
    return (mid-width)/(1+z*z/n),(mid+width)/(1+z*z/n)


if __name__=="__main__":
    sample=list(read(OUT/"base-sample.tsv"))
    assert sample==list(read(OUT/"final-sample.tsv")) and len(sample)==2000
    labels=list(read(HERE/"judgments.tsv"))
    combined=[]
    for n,(r,annotation) in enumerate(zip(sorted(sample,key=lambda r:r["query"]),labels,strict=True),1):
        assert n==int(annotation["order"])
        combined.append({**r,**annotation})
    write(OUT/"review.tsv"," ".join(combined[0]),(r.values() for r in combined))
    for group in ("all",*sorted({r["doc"].split("/")[0] for r in combined})):
        for column in ("raw","grammar"):
            items=[r for r in combined if group=="all" or r["doc"].startswith(group+"/")]
            count=Counter(r[column] for r in items)
            n=len(items)
            x=count["V"]+count["H"]
            print(group,column,count,round(x/n,5),round(x/(n-count["U"]),5),wilson(x,n))
            if group=="all":
                for key in ("query","doc"):
                    print(key,bootstrap([(r,r[column] in ("V","H")) for r in items],key))
