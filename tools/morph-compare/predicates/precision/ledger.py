"""검토 원장, 원문 위치, 빌드별 관측값을 연결한다."""
from collections import defaultdict,Counter
from pathlib import Path
from population import HERE,ROOT,read,write
import hashlib,json,re

review={
19:"섬기다443610에 나열 용법이 독립적으로 나타나는지 미확인",
32:"들다의 소지와 듣다의 ㄷ 교체가 겹쳐 어느 연결형인지 가를 자료 필요",
42:"발리다의 피동과 까다 타동의 논항 교대를 확인할 병행 예 필요",
49:"돌리다의 사동과 돌다의 자동 중 잎 배열의 선행 어간을 가를 자료 필요",
}
context={
1:20020,3:172,4:13449,5:84116,6:20464,7:28549,9:100217,11:1517,13:127598,14:7422,
15:19287,16:42500,20:61383,24:21592,25:19290,27:1546,30:20732,31:99348,33:38089,
34:151,36:159887,38:85174,39:184,42:98860,43:20235,44:2887,45:907,47:238,48:585,
50:11344,52:7422}
counter={9:"명사 헤어+나",24:"마음이 내키다01",50:"세대 단위 대+가",6:"달리기 용법 경합"}
legacy={53,54,66,67,71,72,73,74}
old={r["id"]:r for r in read(HERE.parent/"reclass/reclassification.tsv")}
approved={r["id"] for r in read(Path("data/rules/compound-reassessed.tsv"))}
sources=json.loads((ROOT/"expanded.json").read_text())
loc=[r for r in read(ROOT/"locations.tsv") if r["split"]=="dev"]
texts=(ROOT/"dev.txt").read_text().splitlines()
deltas=defaultdict(Counter)
changes=[]
for l,r in zip(read(ROOT/"stem0.tsv"),read(ROOT/"stem2.tsv"),strict=True):
    assert list(l.values())[:6]==list(r.values())[:6]
    n=int(r["n"])
    if l["token"]!=r["token"] or l["core"]!=r["core"]:
        deltas[n][r["role"]]+=1
        changes.append((*list(l.values())[:6],l["token"],r["token"],l["core"],r["core"],l["paths"],r["paths"]))
write(HERE/"paradigm-diff.tsv","n role query norm input diagnostic start end core0 core1 paths0 paths1",changes)


def records():
    seen=set()
    for i,(b,v) in enumerate(zip(read(HERE/"B.tsv"),read(HERE/"reading.tsv"),strict=True),1):
        assert b["id"] not in seen and i==int(v["n"])
        seen.add(b["id"])
        o=old[b["id"]]
        w=b["whole"]
        source=[z for z in sources[w] if z[0]==o["source_ids"].split(":")[1] and z[2]=="동사"][0]
        assert source[1].rstrip("0123456789")==b["link"]+"-"+b["head"]
        origin="어원 기재" if source[7] else "미기재"
        label="근거부족" if i in review else v["label"]
        assert (label=="성립")==(b["id"] in approved)
        link="-"
        if i in context:
            j=context[i]-1
            r=loc[j]
            s=texts[j]
            m=re.search(r"(?<![가-힣])(?:"+"|".join(x for x in o["forms"].split(",") if x!="-")+")(?![가-힣])",s)
            a=len(s[:m.start()].encode())
            link=f'{r["doc"]}/{r["part"]}/{a}-{a+len(m[0].encode())}/{r["hash"]}'
        yield (i,*b.values(),o["source_ids"],o["first_ids"],o["head_ids"],origin,o["forms"],
               o["label"],o["rationale"],"선행 양성 6" if i in legacy else "-",v["label"],v["reason"],
               link,counter.get(i,"활용 관찰" if i in context else "추가 용례 미확인"),
               label,review.get(i,v["reason"]),"추가" if label=="성립" else "보류" if label=="근거부족" else "제외",
               *(deltas[i][role] for role in "WFH"))
    assert len(seen)==76 and approved<=seen


write(HERE/"ledger.tsv","n kind group id whole first link head source firstIds headIds history forms old oldReason legacy blind blindReason dev observation verdict reason action W F H",records())
