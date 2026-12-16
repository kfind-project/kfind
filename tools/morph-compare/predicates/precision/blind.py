"""검토 순번 이외의 채점·빌드 정보는 출력하지 않는다."""
from population import ROOT,HERE,read,digest
from collections import defaultdict
import hashlib
import sys


def ordered():
    rows=list(read(HERE/"cards.tsv"))
    ids={int(r["line"]) for r in rows}
    with (ROOT/"test.txt").open("rb") as stream:
        snippets={i:s.rstrip(b"\n") for i,s in enumerate(stream,1) if i in ids}
    def text(r):
        s=snippets[int(r["line"])]
        assert hashlib.sha256(s).hexdigest()==r["hash"]
        return s
    def sort_key(r):
        return r["q"],text(r)[int(r["a"]):int(r["b"])],int(r["id"])
    for n,r in enumerate(sorted(rows,key=sort_key),1):
        s=text(r)
        a,b=int(r["a"]),int(r["b"])
        yield n,r,s[:a].decode(),s[a:b].decode(),s[b:].decode()


def second():
    from math import ceil
    rows=list(ordered())
    ledger={v["id"]:v for v in read(HERE/"review.tsv")}
    required={r["id"] for n,r,*_ in rows
              if ledger[r["id"]]["initial"] in "NPXRU" or "drop" in r["groups"]}
    pool=sorted(ledger.keys()-required,key=lambda k:digest("check/"+k))
    selected=required|set(pool[:ceil(len(pool)/10)])
    cards=sorted((x for x in rows if x[1]["id"] in selected),
                 key=lambda x:digest("again/"+x[1]["id"]))
    for i,(n,r,l,h,t) in enumerate(cards,1):
        assert ledger[r["id"]]["again"]==str(i)
        print(i,r["q"],l[-6:]+"["+h+"]"+t[:5])


if __name__=="__main__" and sys.argv[1:]==["second"]:
    second()
elif __name__=="__main__":
    wanted=set(map(int,sys.argv[1:]))
    q=None
    for n,r,left,hit,right in ordered():
        if wanted and n not in wanted:
            continue
        if q!=r["q"]:
            q=r["q"]
            print("@"+q)
        if not wanted:
            left,right=left[-4:],right[:4]
        print(f"{n} {left}[{hit}]{right}")
