"""묶음별 경계를 직접 검토한 삭제 원장을 복합 키로 복원한다."""
from collections import Counter
from freeze import read,write
from seal import ROOT

rows=[r for r in read(ROOT/"cases.tsv") if r["kind"]=="deletion"]
assert Counter(r["split"] for r in rows)=={"test":3617,"hold":265}
assert len({(r["location"],r["hash"],r["q"],r["a"],r["b"]) for r in rows})==3882
prefixes={"기다":"굶 끊 뜯 믿 씻 옮 쫓", "잇다":"깎 꺾 끓 눅 덮 붙 섞 쌓 엮"}
clauses={"바라보면":"없는","잡으면":"잡습니다","보면":"구한다고 얼굴 취급을","못하면":"취급"}
def reason(r):
    q=r["q"]
    if q in prefixes:
        prefix=r["left"][-1]
        assert prefix in prefixes[q].split()
        assert r["word"].startswith("기" if q=="기다" else "이")
        return "어간",prefix+"-"+r["word"][0]+"-","앞 받침 음절에 직접 연결하는 어미가 없음"
    head,modifier=r["left"].split()[-2:]
    if q=="열다":
        assert (modifier,r["word"])==("통한","열람")
        return "명사","통한+열람+및+복사","병렬 명사구 내부의 명령 종결"
    assert q in ("사다","살다") and r["word"]=="사람"
    if modifier in clauses:
        assert r["right"].split()[0].startswith(tuple(clauses[modifier].split()))
        return "조건절","-면+사람","후행 서술어의 논항 또는 체언 수식 성분"
    if modifier=="하든":
        return "표기","하던+사람","경력 기술의 회상 관형형을 하든으로 표기"
    return "관형","관형형+사람","관형형이 수식하는 체언 자리에 명령 종결 불가"

results=[(r,*reason(r)) for r in rows]
print(Counter((r["split"],r["q"],kind) for r,kind,*_ in results))
write(ROOT/"previous.tsv","key location line hash query a b group analysis condition verdict",
      ((r["key"],r["location"],r["line"],r["hash"],r["q"],r["a"],r["b"],kind,analysis,why,
        "표기유보" if kind=="표기" else "오반환제거") for r,kind,analysis,why in results))
