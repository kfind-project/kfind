"""원문 전체의 UTF-8 반환 집합을 NFC와 NFD 각각에서 비교한다."""
import sys
import unicodedata
from collections import defaultdict
from limits import run

cases = [
    ("걷다","돈을 [걸었다]"),("걷다","길을 [걸었다]"),
    ("걷다","돈을 걸다"),("걷다","돈을 걸고"),("걸다","길을 [걸었다]"),
    ("가다","학교에 [가는] 사람"),("갈다","학교에 [가는] 사람"),
    ("가다","칼을 [가는] 사람"),("갈다","칼을 [가는] 사람"),
    ("줄다","인원이 [주는] 상황"),("주다","인원이 [주는] 상황"),
    ("줄다","선물을 [주는] 사람"),("주다","선물을 [주는] 사람"),
    ("사다","사과를 [사는] 사람"),("살다","사과를 [사는] 사람"),
    ("사다","그것을 나는 [사람]?"),("사다","사과를 [사는], [사람]"),
    ("사다","그림을 그리는 사람. 왜 그림을 [사람]?"),
    ("보다","짐을 옮기는 보람"),("보다","왜 [보람]?"),
    ("걷다","팔을 [걷어붙이고] 돈을 [걸었다]."),("붙이다","걷어[붙여봤다]"),
    ("리다","뚫리냐"),("뚫리다","[뚫리냐]"),
    ("받아쓰다","[받아썼다]"),("받아쓰다","받아쌌다"),
    ("기다","옮기면서 [기면] [기어]"),("기다","끊기면서 쫓기고 뜯기고"),
    ("히다","뽑히는 꽂히는"),("이다","꺾이고"),("옮기다","[옮기면서]"),
    ("잡다","붙[잡고]"),("들다","붙[들고]"),("쫓기다","[쫓기어]"),
    ("나다","일어[나나요]"),("서다","일어[서서도]"),("들다","기어[들든지]"),
]
groups=defaultdict(list)
for q,pattern in cases:
    for norm in ("NFC","NFD"):
        s=""
        spans=[]
        for ch in unicodedata.normalize(norm,pattern):
            if ch=="[":
                start=len(s.encode())
            elif ch=="]":
                spans.append((start,len(s.encode())))
            else:
                s+=ch
        groups[q].append((s,spans))
failures=0
for q,rows in groups.items():
    code,hits,_=run(q,[s for s,_ in rows],*sys.argv[1:])
    assert code in (0,1)
    for i,(s,expected) in enumerate(rows,1):
        got=[(a,b) for a,b,_ in hits.get(i,[])]
        if got!=expected:
            print(q,s,expected,got)
            failures+=1
print(len(cases)*2,failures)
sys.exit(bool(failures))
