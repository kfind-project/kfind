"""범위 단위 대조와 독립 경로, 기존 FN의 원인을 보존한다."""
import sys
from collections import defaultdict, Counter
from pathlib import Path
from compound_population import TABLE, read, write_table, key
from compound_review import matrix


def compare(folder, out):
    approved = {r["id"] for r in read(Path("data/rules/compound-reviewed.tsv"))}
    ledger = {r["id"]:r for name in ("review-1335","missing-vv-98")
              for r in read(TABLE/(name+".tsv"))}
    cohort = {key(r)[:2]:r for r in ledger.values()}
    pairs = {key(r)[:2]:r for r in read(folder/"results/returns.tsv")}
    scores = defaultdict(list)
    fn = []
    effects = defaultdict(list)
    independent = []
    for a,b in zip(read(folder/"old.tsv"), read(folder/"new.tsv"), strict=True):
        if list(a.values())[:6] != list(b.values())[:6]:
            raise ValueError(a)
        i,role,form,q,text,gold,x,aux = a.values()
        y = b["actual"]
        if role in ("outside","natural","reserve"):
            scores[role].append((gold,x,y))
            if role != "reserve":
                independent.append((i,role,text,q,gold,x,y))
            elif gold not in ("-",x):
                k = (text,q[2:])
                card = cohort.get(k)
                raw = pairs.get(k)
                reason = ("부분범위" if x != "-" else "후보미생성" if not raw else
                          "전체VV부재" if raw["runtime"]!="True" else "정렬미통과" if not card else
                          "구성근거부족" if card["label"]!="성립" else "관계미등록")
                fn.append((*k, card["split"] if card else "-",reason,gold,x,y,int(y==gold)))
        else:
            row = ledger[i]
            effects[i].append((role,form,x,y,aux,gold))
            if role=="first" and form=="base" and row["split"]=="sealed" and row["label"]!="근거부족":
                scores["sealed"].append(("-" if row["label"]=="불성립" else gold,x,y))
    if len(fn)!=59:
        raise ValueError(len(fn))
    write_table(out/"fn-59.tsv","whole first split reason expected before after recovered",fn)
    write_table(out/"independent-results.tsv","id group input query expected before after",independent)
    print("FN",Counter((x[3],x[-1]) for x in fn))
    summary = []
    for i,r in ledger.items():
        hits = [p for p in effects[i] if p[0]=="first"]
        gain = sum(x!=y and y==g and g!="?" for _,_,x,y,_,g in hits)
        wrong = sum(x!=y and y!=g and g!="?" for _,_,x,y,_,g in hits)
        if wrong:
            print("범위 확인",i,wrong)
        base = next(p for p in hits if p[1]=="base")
        prior = "검토표" if r["existing"]=="1" else "보조" if base[4]=="1" else "기타" if base[2]!="-" else "없음"
        status = ("개별승인" if i in approved else "기존표" if r["existing"]=="1" else
                  "제외" if r["label"]=="불성립" else "근거보류" if r["label"]!="성립" else
                  "보강근거보류" if r["split"]=="missing" else "기존경로")
        summary.append((i,*key(r),r["split"],prior,status,gain,wrong,",".join(p[1] for p in hits),
                        "/".join(p[2] for p in hits),"/".join(p[3] for p in hits)))
    write_table(out/"deployment-diff.tsv","id whole first link head split path deployment recovered wrong forms before after",summary)
    for missing in (False,True):
        s = [r for r in summary if (r[5]=="missing")==missing]
        print(missing,Counter(r[7] for r in s),sum(r[8]>0 for r in s),sum(r[8] for r in s))
    for r in read(folder/"results/evaluation.tsv"):
        group = r["split"]
        if group in ("blind","blind-noun","family","dev"):
            scores["dev" if group=="dev" else "225"].append((r["expected"],r["before"],r["after"]))
    for group,tests in scores.items():
        print(group,len(tests),*(matrix((t[0],t[j]) for t in tests) for j in (1,2)))
    accepted = {key(ledger[i]) for i in approved}
    changed = []
    for r in pairs.values():
        if r["before"]==r["after"]:
            continue
        w,f,l,h = key(r)
        if key(r) in accepted:
            reason = "개별승인"
        elif f=="잣다":
            reason = "ㅅ탈락과별도경로"
        elif h.endswith("리다"):
            reason = "리다종결과파생경합"
        elif h.endswith(("스다","올르다","듣다")):
            reason = "과거형표면중복"
        else:
            reason = "연결형후속활용"
        texts = [w,w[:-1]+"고",*filter(None,r["past"].split(","))]
        for text,x,y in zip(texts,r["before"].split("/"),r["after"].split("/"),strict=True):
            if x!=y:
                changed.append((w,f,l,h,text,x,y,reason))
    write_table(out/"candidate-diff.tsv","whole first link head input before after reason",changed)


if __name__=="__main__":
    compare(*map(Path,sys.argv[1:]))
