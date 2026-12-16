"""합성 성분과 어미 연쇄의 전체 예상 범위를 NFC와 NFD에서 확인한다."""
import sys
import unicodedata
from collections import defaultdict
from limits import run

cases = [
    ("리다", "끌리는 풀리었으면 밀리었다 찔리고 눌리면 털리어서"),
    ("리다", "끌리거나 찔리면 찔리지 눌리어 눌리는"),
    ("리다", "[리고] [리는] 끌 [리는]"),
    ("팔리다", "신문이 [팔리리라는] 기대"),
    ("얻다", "상을 [얻으리라는] 생각"),
    ("가다", "[가리라고] 했다"),
    ("풀리다", "금지 조치가 [풀리리라는] 기대"),
    ("끼다", "동료끼리라는 말"),
    ("대다", "직무대리라는 직책"),
    ("끌리다", "[끌리는] 힘에 [끌리거나]"),
    ("기다", "옮기며 [기어]"),
    ("들다", "붙[들어]"),
]
development = [
    ("지다", "찾지는 못했다. 해가 [지는] 때"),
    ("말다", "높이려고만 한다. 떨고만 있다. 종이를 [만] 다음"),
    ("안다", "아시안게임에서 [안게] 했다"),
    ("사다", "통계조사는 [사는] 곳을 묻는다"),
    ("안다", "안되는 안되죠 안되니 아이를 [안되] 조심히"),
    ("불다", "부실한 관리와 피리를 [부실] 사람"),
    ("살다", "사실입니다. 여기서 [사실] 분"),
    ("세다", "미래세대가 수를 [세] 본다"),
    ("기르다", "자기를 돌아보며 힘을 [기를] 때"),
    ("차다", "참기름을 들고 공을 [참]"),
    ("서다", "있어서도 [서도] 좋다"),
    ("제기다", "문제가 제기되지 않고 제기되고"),
    ("하다", "토지를 [하고자][하고]"),
]
if "--development" in sys.argv:
    sys.argv.remove("--development")
    cases.extend(development)
grouped = defaultdict(list)
for q,pattern in cases:
    for norm in ("NFC","NFD"):
        s = ""
        expected = []
        for ch in unicodedata.normalize(norm,pattern):
            if ch == "[":
                start = len(s.encode())
            elif ch == "]":
                expected.append((start,len(s.encode())))
            else:
                s += ch
        grouped[q].append((s,expected))
failed = 0
for q,rows in grouped.items():
    _,hits,_ = run(q,[s for s,_ in rows],*sys.argv[1:])
    for i,(s,expected) in enumerate(rows,1):
        got = [(a,b) for a,b,_ in hits.get(i,[])]
        if got != expected:
            failed += 1
            print(q,unicodedata.normalize("NFC",s),expected,got)
print(2*len(cases),failed)
sys.exit(bool(failed))
