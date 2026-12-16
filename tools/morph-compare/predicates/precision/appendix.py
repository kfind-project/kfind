"""부록의 고정 키에 직접 판정과 재현 결과를 연결한다."""
from population import HERE,ROOT,read,write,relations,digest
from collections import Counter
from pathlib import Path
import hashlib
import json


# 같은 구성의 활용마다 마지막 어미와 범위는 실측 열에 별도 보존한다.
decisions = {
1:(2,"성분","건너지르다","지르다 전체 활용이 지 뒤의 잔여 음절까지 설명한다"),
3:(5,"보조","기어들다","오다"),
6:(8,"보조","기어오르다","오다"),
9:(11,"보조","깨나다","오다"),
12:(12,"보조","끌려들다","가다"),
13:(13,"보조","남아돌다","가다"),
14:(14,"동형","내걸다","내걷다409972의 ㄷ 교체와 내걸다405965의 ㄹ 유지가 겹친다"),
15:(15,"동형","내걸다","피동 내걸리다62172와 ㄹ 뒤 종결 -리다107480이 겹친다"),
16:(17,"삭제","내면화하다","명사 내면화에 하다가 붙고 조건 -면 뒤 화가 남는다"),
18:(18,"동형","넘겨듣다","넘겨들다와 듣다의 ㄷ 교체 넘겨들어64300이 겹친다"),
19:(21,"동형","닫다","가다707의 진행"),
22:(25,"동형","닫다","내다61405의 완수"),
26:(27,"동형","닫다","들다93761의 적극적 시작"),
28:(31,"동형","닫다","보다149229의 시도"),
32:(33,"유보","닫다","우리말샘780795 방언과 MeCab 보조 분석 경합, 표준158587의 보조 용법 미확인"),
34:(37,"동형","닫다","오다237686의 지속"),
38:(41,"동형","닫다","지다481022의 상태 변화"),
42:(43,"동형","도르다","가다707의 진행과 돌라가다87536 경합"),
44:(47,"동형","도르다","내다61405의 완수"),
48:(51,"동형","도르다","보다149229의 시도"),
52:(54,"보조","떠오르다","오다"),
55:(57,"보조","뛰어들다","오다"),
58:(58,"동형","매달다","피동 매달리다420242와 ㄹ 뒤 종결 -리다107480이 겹친다"),
59:(59,"보조","먹혀들다","가다"),
60:(60,"동형","번갈아듣다","번갈아들다와 듣다의 ㄷ 교체 번갈아들어146388이 겹친다"),
61:(61,"보조","빠져들다","가다"),
62:(62,"보조","빼물다","지다"),
63:(65,"보조","새나다","오다"),
66:(68,"보조","스며들다","오다"),
69:(72,"동형","에두르다","대다80022의 반복과 독립 대다의 경합"),
73:(76,"삭제","자기화하다","자기화의 기를 명사형으로 잘라서는 화하다를 설명하지 못한다"),
77:(77,"성분","짜깁다","깁다의 ㅂ 불규칙 기웠다가 명사형 기보다 긴 범위를 설명한다"),
78:(80,"보조","차오르다","오다"),
81:(83,"보조","찾아들다","오다"),
84:(85,"삭제","체면치레하다","체면치레와 하다의 경계, 조건 -면 뒤 치레가 남는다"),
86:(86,"보조","타들다","가다"),
87:(87,"보조","흘러내리다","가다"),
88:(88,"보조","흘러들다","가다"),
}


def audit():
    refs={i:(label,root,why) for n,(last,label,root,why) in decisions.items() for i in range(n,last+1)}
    assert sorted(refs)==list(range(1,89))
    sources=json.loads((ROOT/"expanded.json").read_text())
    for i,(b,*results) in enumerate(zip(read(HERE/"A.tsv"),*(read(ROOT/(s+".tsv"))
            for s in ("old","start","end")),strict=True),1):
        test=f"A{i:02}"
        assert all((r["test"],r["query"],r["input"],r["stable"],r["invalid"])==
                   (test,b["first"],b["input"],"1","-") and r["valid"]!="-" for r in results)
        assert [r["token"] for r in results[:2]]==[b["before"],b["after"]]
        label,root,why=refs[i]
        ids=",".join(z[0] for z in sources.get(root,[]) if z[2]=="동사")
        if label=="보조":
            assert any(w==root and f==b["first"] for w,f,l,h in relations()),root
            why=root+"의 모음 연결형 뒤 "+why+{"오다":"237686","가다":"707","지다":"481022"}[why]+"가 끝까지 활용한다"
        if root in ("닫다","도르다","에두르다"):
            why={"닫다":"닫다413716→달아(문을 닫아와 구별)","도르다":"도르다84664·86036→돌라","에두르다":"에두르다461279→에둘러"}[root]+" + "+why
        expected="?" if label=="유보" else "-" if label=="삭제" else f'0-{len(b["input"].encode())}'
        assert expected in ("?",results[-1]["token"])
        surface=b["input"]
        mark=lambda span:surface if span=="-" else "["+surface[:int(span.split("-")[1])//3]+"]"+surface[int(span.split("-")[1])//3:]
        note="오+았 비축약" if "오았" in surface else "지+었 비축약" if "지었" in surface else "후보 원형과 독립" if root!=b["whole"] else "기계 활용"
        yield (test,label,expected,root,ids or "명사+하다",why,note,mark(b["before"]),mark(b["after"]),
               *(r[k] for r in results for k in ("core","token","paths","mixed")),"유지")


if __name__=="__main__":
    write(HERE/"audit.tsv","test label expected root ids reason inputType oldMark newMark "+
          " ".join(s+k for s in ("old","start","end") for k in ("Core","Token","Paths","Mixed"))+" action",audit())
