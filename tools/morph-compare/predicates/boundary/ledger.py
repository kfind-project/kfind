"""불변 원장 ID의 원문 반개구간만 판정하고 같은 줄의 다른 반환은 별도 보존한다."""
from collections import Counter
from pathlib import Path
import sys
from freeze import read,write
from seal import ROOT

here=Path(__file__).parent
name,revision=sys.argv[1:]
cases=list(read(ROOT/"cases.tsv"))
before,after=({r["key"]:r for r in read(ROOT/(file+".tsv"))} for file in ("start",name))
rules={"o"+n:r for r in read(here/"boundary.tsv") for n in r["ids"].split(",")}
review={r["key"]:r for r in read(ROOT/"second.tsv")}
changes={r["order"]:r for r in read(here/"revisions.tsv")}
assert len(rules)==50 and len(review)==568
passive={r["key"]:r for r in read(ROOT/"passive.tsv")}
removals={r["key"]:r for r in read(ROOT/"previous.tsv")}
old={f'o{r["id"]}':r for r in read(here.parent/"grammar/grammar-review.tsv")}
counts=Counter()
stats=Counter()
def rows():
    for c in cases:
        k,g=c["key"],c["kind"]
        s=c["a"]+"-"+c["b"]
        b,a=before[k],after[k]
        retained=s in a["token"].split(",")
        existed=s in b["token"].split(",")
        status="유지" if retained else "삭제" if existed else "기존해결"
        expected=analysis=reason=ids="-"
        label=first="-"
        if k in rules:
            assert existed
            analysis,reason=rules[k]["analysis"],rules[k]["condition"]
            expected="27-36" if k=="o703" else "-"
            goal=[expected if v==s else v for v in b["token"].split(",") if v!=s or expected!="-"]
            if a["token"]!=(",".join(goal) or "-"):
                status="미해결"
            elif expected!="-":
                status="교체"
        elif k in passive:
            r=passive[k]
            expected=r["expected"]
            assert a["token"]==r["tokens"]
            status=r["status"]
            analysis="피동 어간과 독립 어간" if c["q"]=="리다" else "전체 활용"
            reason="선행 어간과의 접속 및 전망 인용 관형형 검사"
        elif k in removals:
            r=removals[k]
            assert not existed and not retained
            status=r["verdict"]
            analysis,reason=r["analysis"],r["condition"]
        elif k in review:
            r=review[k]
            z=changes.get(r["order"],{})
            first=r["first"]
            label=z.get("decision",first)
            ids,analysis=r["ids"],r["analysis"]
            reason=z.get("note",analysis)
            if label in ("V","H"):
                expected=s
            elif label in ("U","M"):
                expected="?"
        elif g in ("controls","keep"):
            assert retained and existed
            expected=s
        elif g=="prior_removed":
            assert not retained and not existed
        if k in old and analysis=="-":
            analysis,reason=old[k]["rival"],old[k]["condition"]
        counts[g,status]+=1
        if g.startswith("fresh_"):
            raw=g[-1]
            # 128의 비교격/보조사 충돌을 원래 H와 별도 기록한다.
            if k=="f128":
                label="X"
                analysis="회복능력+까지"
                reason="복합 명사 뒤에 까-지의 연결형이 없음. 뒤 있기의 보조사"
            if label=="-":
                label=raw
            for key,value in (("원판정",raw),("재검토",label)):
                cat="V" if value in "VH" else "X" if value in "XR" else "U"
                stats[key,"시작",cat]+=1
                if retained:
                    stats[key,"최종",cat]+=1
        yield (k,g,c["location"],c["line"],c["hash"],c["q"],s,expected,first,label,ids,analysis,
               reason,status,*(x[t] for x in (b,a) for t in ("core","token","paths")),
               "5ef26d330" if g=="passive" else revision)
write(ROOT/(name+"-ledger.tsv"),
      "key group location line hash query span expected blind reviewed ids analysis reason status startCore startToken startPaths finalCore finalToken finalPaths revision",rows())
print(counts)
print(stats)
