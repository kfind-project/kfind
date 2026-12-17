"""현대 한글 음절별 표기 대조군. 질의, 양성 어절, 경쟁 질의와 음성 어절."""
from itertools import product
from random import Random
from unicodedata import normalize

CASES = """걷다 걸었다 치다 가르쳤다
걷다 걸으셨다 걷다 걸다
먹다 먹었다 지다 먹지는
읽다 읽었다 지다 읽지는
찾다 찾으면 지다 찾지는
잡다 잡으니 지다 잡지는
닫다 닫았다 지다 닫지는
입다 입었다 지다 입지는
받다 받으면 지다 받지는
웃다 웃었다 지다 웃지는
앉다 앉았다 지다 앉지는
씻다 씻었다 지다 씻지는
놓다 놓았다 지다 놓지는
살다 산다 지다 살지는
돕다 도왔다 지다 돕지는
듣다 들었다 지다 듣지는
쓰다 썼다 지다 쓰지는
부르다 불렀다 지다 부르지는
모르다 몰랐다 지다 모르지는
마시다 마셨다 지다 마시지는
오다 왔다 지다 오지는
가다 갔다 지다 가지는
보다 봤다 지다 보지는
만들다 만든 지다 만들지는
읽다 읽는 지다 읽지는요
먹다 먹는 지다 먹지는요
가르치다 가르쳤다 치다 가르치면
잡히다 잡혔다 히다 잡히고
먹이다 먹였다 이다 먹이고
붙이다 붙였다 이다 붙이고
걷어붙이다 걷어붙였다 치다 가르친다
읽다 읽어봤다 치다 가르치고
말하다 말했다고 치다 가르쳤다고"""
SEED = 17561777
NEGATIVES = """치다 가르치니 가르치자 가르치거나 가르치는데 가르치며 가르치지만 가르쳤으니 가르치려고 가르치실 가르쳐도
하다 공부한다 공부했다 공부하면 공부하는 연구한다 연구했다 연구하면 연구하는
지다 먹지는_않았다 읽지는_않았다 찾지는_않았다 잡지는_않았다 입지는_않았다 받지는_않았다"""
WALK = ((0xAC78, 0xC5C8, 0xB2E4), (0, 9))


def forms(ch):
    parts = normalize("NFD", ch)
    yield ch
    if "가" <= ch <= "힣":
        yield parts
        if len(parts) == 3:
            yield normalize("NFC", parts[:2]) + parts[2]


def variants(text):
    choices = [tuple(forms(ch)) for ch in text]
    if len(text) <= 5:
        yield from map("".join, product(*choices))
    else:
        rng = Random(SEED)
        for ratio in (0.1, 0.5, 0.9):
            for _ in range(12):
                yield "".join(rng.choice(c[1:]) if len(c)>1 and rng.random()<ratio else c[0] for c in choices)
