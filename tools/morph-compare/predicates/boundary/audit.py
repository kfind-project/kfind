"""모든 변동의 위치·기존 경로·창 상태를 원문과 대조하고 교체 쌍을 연결한다."""
import re,sys
from collections import Counter,defaultdict
from pathlib import Path
from freeze import read,write,sha
from seal import ROOT

def audit(name,old,new):
    status=[]
    for path in [old,new]:
        status.append({r["query"]:r["exit"] for r in read(path/"manifest.tsv")})
    assert status[0].keys()==status[1].keys()
    print(name,"미완료",[(sum(x=="2" for x in s.values())) for s in status])
    print("상태 변화",[k for k,v in status[0].items() if (v=="2")!=(status[1][k]=="2")])
    delta=list(read(ROOT/(name+"-delta.tsv")))
    counts=Counter()
    groups=defaultdict(list)
    for r in delta:
        groups[r["query"],r["line"]].append(r)
    rows=[]
    seen=set()
    for c in read(ROOT/(name+"-ctx.tsv")):
        n=int(c["n"])
        assert n not in seen
        seen.add(n)
        r=delta[n-1]
        q,i=r["query"],r["line"]
        l,w,t=c["left"],c["token"],c["right"]
        a,b=int(r["start"]),int(r["end"])
        assert sha(l+w+t)==r["hash"] and len(l.encode())==a and len((l+w).encode())==b
        assert q==c["q"] and c["action"]==r["action"]
        for j in "01":
            if r["c"+j]!="-":
                assert a<=int(r["c"+j])<int(r["d"+j])<=b
        pre=re.search(r"\w*$",l)[0]
        tail=re.match(r"\w*",t)[0]
        overlap=[z for z in groups[q,i] if z["action"]!=r["action"] and int(z["start"])<b and int(z["end"])>a]
        if overlap:
            category="교체"
        elif r["action"]=="add":
            category="추가"
        elif r["action"]=="path":
            category="경로"
        elif tail:
            category="후행 잔여"
        elif pre:
            category="선행 접속"
        else:
            category="전체어 검토"
        counts[category,r["action"]]+=1
        rows.append((n,q,i,a,b,r["hash"],category,r["action"],r["rule0"],r["rule1"],
                     ",".join(z["start"]+"-"+z["end"] for z in overlap) or "-",
                     status[0][q],status[1][q],pre,w,tail))
    assert len(seen)==len(delta)
    write(ROOT/(name+"-audit.tsv"),"n query line a b hash group action old new pair status0 status1 prefix word tail",rows)
    print(counts,len({r[1] for r in rows}),len({r[2] for r in rows}))
    print(Counter((r[1],r[-2]) for r in rows if r[6]=="전체어 검토").most_common(16))

if __name__=="__main__":
    audit(sys.argv[1],Path(sys.argv[2]),Path(sys.argv[3]))
