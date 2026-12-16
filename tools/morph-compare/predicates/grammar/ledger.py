"""가림 기록과 두 번째 원문 판정, 실제 검색 좌표를 연결한다."""
from collections import Counter
from freeze import OUT,OLD,HERE,read,write

reasons={
    "V":("유효경로","사전 피동·사동","원형 파생과 뒤 어미가 함께 성립"),
    "C":("유효경로","매달다·대서다·대가다","합성 경계 또는 관형 활용과 정렬"),
    "H":("중의성","가다·주다 계열","ㄹ 탈락·동형 연결형을 의미로 배제할 수 없음"),
    "A":("중의성","체언·관형사·부사","어절 자체가 독립 활용으로도 완성됨"),
    "B":("문법불가","어미 연쇄","어간 뒤에 이미 시작된 어미·보조사 안에서 새 동사 시작"),
    "E":("문법불가","조사·어미","앞 활용에 결합한 요소를 독립 어간으로 재사용"),
    "G":("문법불가","어간·명사 내부","분절 지점에서 앞 성분의 활용 또는 조사가 끝나지 않음"),
    "R":("범위오류","후속 성분","반환 끝에서 실제 어미·체언 경계가 닫히지 않음"),
    "M":("표기유보","비표준·인용·옛 표기","교정·원문 보완 전에 표준 분석 확정 불가"),
    "K":("미확정","내부 성분·파생","독립 분석을 허용하는 연결형·분절 근거 불충분"),
    "U":("미확정","동형·생략","주변 성분의 귀속 또는 독립 경계 확인 필요"),
}

def index(name):
    rows=list(read(OUT/(name+".tsv")))
    keyed={r["id"]:r for r in rows}
    assert len(keyed)==len(rows)==618
    return keyed


before=index("original")
after=index("candidate")
positions={r["id"]:r for r in read(OLD/"cards.tsv")}
labels={r["id"]:r for r in read(OLD/"review.tsv")}
first={int(r["order"]):r["reading"] for r in read(HERE/"first.tsv")}
decisions={}
for row in read(HERE/"decisions.tsv"):
    for number in row["order"].split(","):
        assert int(number) not in decisions
        decisions[int(number)]=row["evidence"]
assert set(decisions)==set(first)==set(range(1,545))
rows=[]
controls=[]
for i,r in enumerate(read(OUT/"blind.tsv"),1):
    k=r["id"]
    c=positions[k]
    label=labels[k]
    code=decisions[i]
    verdict,rival,reason=reasons[code]
    span=c["a"]+"-"+c["b"]
    old,new=before[k],after[k]
    assert old["order"]==new["order"]==str(i)
    was=span in old["spans"].split(",")
    now=span in new["spans"].split(",")
    assert was==(c["rules1"]!="-"),(k,span,old)
    expected=span if code in "VCHA" else "-" if code in "BEGR" else "?"
    target=rows if label["contract"] in "NXPRU" else controls
    target.append((k,i,c["line"],c["location"],c["hash"],r["q"],span,first[i],label["raw"],
                   label["contract"],code,verdict,rival,reason,c["rules1"] if was else c["rules0"],
                   expected,"complete",old["spans"],new["spans"],int(was and not now),
                   c["groups"]))
assert len(rows)==len({r[0] for r in rows})==445 and len(controls)==99
for name,table in (("grammar-review",rows),("controls",controls)):
    write(OUT/(name+".tsv"),"id order line location hash query span first raw contract evidence verdict rival condition path expected localStatus before after removed groups",sorted(table,key=lambda r:int(r[0])))
    print(name,Counter(r[11] for r in table))
for subset in (lambda r:r[9]!="U",lambda r:r[9]=="U",lambda r:"end" in r[-1]):
    group=[r for r in rows if subset(r)]
    print(len(group),Counter(r[11] for r in group),sum(r[-2] for r in group))

def passive():
    for r in read(OLD/"passive.tsv"):
        k="p"+r["line"]+r["query"]
        def local(sample):
            return ",".join(v for v in sample[k]["spans"].split(",") if v!="-" and
                            int(v.split("-")[0])<int(r["end"]) and int(v.split("-")[1])>int(r["start"])) or "-"
        assert local(before)==r["after"]
        inner=r["expected"]=="-"
        reason=("피동 어간" if not inner else "원래 내부 반환 없음" if r["after"]=="-" else
                "파생 접사 앞 독립 불가" if local(after)=="-" else "접사와 동형인 독립 성분의 경계 유보")
        yield (*r.values(),local(after),reason,before[k]["rules"],after[k]["rules"])
write(OUT/"passive-review.tsv","line doc part hash query start end expected historical baseline candidate reason rulesBefore rulesAfter",passive())
