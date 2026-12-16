"""기존 정답을 유지하고 표제어, 성분 및 검토 키별 변화를 분리한다."""
import sys
from collections import Counter, defaultdict
from pathlib import Path

from compound_population import TABLE, key, read, write_table
from compound_release import approved, reclassified
from compound_review import matrix
from compound_table import TABLE as ORIGINAL

HERE = TABLE.parent / "reclass"


def unique(rows):
    result = {}
    for row in rows:
        k = row["whole"], row["first"]
        if k in result:
            raise ValueError(k)
        result[k] = row
    return result


def compare(folder, out):
    previous = [r for name in ("review-1335", "missing-vv-98") for r in read(TABLE/(name+".tsv"))]
    ledger = unique(read(HERE/"reclassification.tsv"))
    extra = unique(read(HERE/"additional.tsv"))
    fn = unique(r for r in read(TABLE/"fn-59.tsv") if r["recovered"]=="0")
    ids = {r["id"]:r for r in previous}
    if (len(ledger)!=672 or len(fn)!=47 or
            {k for k,r in ledger.items() if r["vv_fn42"]=="1"} !=
            {k for k,r in fn.items() if r["reason"]=="전체VV부재"}):
        raise ValueError("고정 명단")
    expected = {r["id"] for r in previous if r["split"]=="missing" or r["label"]=="근거부족"}
    if expected != {r["id"] for r in ledger.values() if r["group"]!="C"}:
        raise ValueError("원천 ID 누락")
    for r in ledger.values():
        if (r["group"]!="C" and key(ids[r["id"]]) != key(r) or
                r["label"] not in ("성립","불성립","근거부족") or not r["rationale"].strip()):
            raise ValueError(r)
    scores = defaultdict(list)
    whole, changes, control = [], [], {}
    for a,b in zip(read(folder/"old.tsv"),read(folder/"new.tsv"),strict=True):
        if list(a.values())[:6]!=list(b.values())[:6]:
            raise ValueError(a)
        i,role,form,q,text,gold,left,_ = a.values()
        right = b["actual"]
        if role=="reserve":
            control[text,q[2:]]=right
        if role in ("first","whole","reserve","outside","natural") and gold!="?":
            scores[role].append((gold,left,right))
        if role=="whole" and left!=gold:
            row = ids[i]
            whole.append((i,q,text,form,row["source_ids"],row["classes"],gold,left,right,"전체어 활용 미생성"))
        if left!=right:
            changes.append((i,role,form,q,text,gold,left,right))
    if len(whole)!=59 or len({r[1] for r in whole})!=18 or any(g!=b for g,a,b in scores["whole"]):
        raise ValueError("기준 전체어 불일치")
    write_table(out/"whole-forms.tsv","id query input form source alternation expected before after cause",whole)
    write_table(out/"changed-spans.tsv","id role form query input expected before after",changes)
    tests=defaultdict(list)
    for r in read(folder/"probes.tsv"):
        role=r["role"]
        tests[r["id"]].append(r)
        if r["expected"]!="?":
            scores[role.split("-")[0]+"-probe"].append((r["expected"],r["before"],r["after"]))
    original = {(r["link"]+r["head"],r["first"]):r for r in [*read(ORIGINAL),*approved()]}
    new = {(r["link"]+r["head"],r["first"]):r for r in reclassified()}
    if len(original)!=511 or original.keys() & new.keys():
        raise ValueError("기존 관계 중복")
    deployments,missing=[],[]
    for k in original.keys() | ledger.keys() | extra.keys() | fn.keys():
        row=ledger.get(k) or extra.get(k)
        prior=fn.get(k)
        i=row["id"] if row else "-"
        hit=[z for z in tests[i] if z["role"].startswith("first-")]
        gain=sum(z["expected"]==z["after"]!=z["before"] for z in hit)
        if k in new:
            if not gain or any(z["after"]!=z["expected"] for z in tests[i]
                               if z["role"].startswith(("whole-","first-"))):
                raise ValueError(("성분과 전체어 범위",k))
        status="유지" if k in original else row["deployment"] if row else "원형대조"
        why=original[k]["source"] if k in original else row["rationale"] if row else "쥐이다의 피동 연결형"
        if row or k in original:
            deployments.append((*k,i,status,why,gain))
        if prior or row and row["group"] in ("B","C"):
            base=next((z for z in hit if z["role"]=="first-base"),None)
            left,right=(prior["after"],control[k]) if prior else (base["before"],base["after"])
            reason="복구" if prior and right==prior["expected"] else why
            missing.append((*k,i,prior["reason"] if prior else "-",status,left,right,reason))
    if not new.keys() <= ledger.keys() | extra.keys():
        raise ValueError("검토표 밖의 승인")
    if any(r["role"]=="noun" and r["baseline"]!=r["scoped"] for r in read(HERE/"scenarios.tsv")):
        raise ValueError("격리 실험에서 명사 결과 변경")
    write_table(out/"deployment-diff.tsv","whole first id status evidence recovered",deployments)
    write_table(out/"missing-impact.tsv","whole first id original_FN status before after reason",missing)
    for r in read(folder/"results/evaluation.tsv"):
        split=r["split"]
        if split.endswith("-partial"):
            scores["partial"].append(("0-"+str(len(r["input"].encode())),r["before"],r["after"]))
        elif split in ("dev","blind","family","blind-noun"):
            scores["dev" if split=="dev" else "225"].append((r["expected"],r["before"],r["after"]))
    candidates=[]
    for r in read(folder/"results/returns.tsv"):
        if r["before"]==r["after"]:
            continue
        w,f,l,t=key(r)
        texts=[w,w[:-1]+"고",*filter(None,r["past"].split(","))]
        for text,a,b in zip(texts,r["before"].split("/"),r["after"].split("/"),strict=True):
            if a!=b:
                candidates.append((w,f,l,t,text,a,b,"승인키" if (w,f) in new else "다른 경로"))
    write_table(out/"candidate-diff.tsv","whole first link head input before after scope",candidates)
    for name,rows in scores.items():
        if name=="partial":
            print(name,*(Counter("없음" if v[j]=="-" else "전체" if v[j]==v[0] else "부분" for v in rows) for j in (1,2)))
        else:
            print(name,len(rows),*(matrix((v[0],v[j]) for v in rows) for j in (1,2)))
    print("배포",len(original),len(new),sum(r[-1] for r in deployments))
    print("잔여",Counter((r[3],r[-1]=="복구") for r in missing if r[3]!="-"))


if __name__=="__main__":
    compare(*map(Path,sys.argv[1:]))
