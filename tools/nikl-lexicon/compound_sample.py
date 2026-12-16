"""표준사전 전체어를 먼저 표집한다. 승인 표본도 같은 해시 순서로 최대 200개를 쓴다."""
import hashlib
import re
import sys
from pathlib import Path

from compound_mine import read
from compound_sources import write_table

FIXTURES = Path("tools/morph-compare/predicates")


def rank(word):
    return hashlib.sha256(("generalize-1719/" + word).encode()).digest()


def sample(source, output):
    seen = set("""굽어살피다 놓아기르다 갈아입다 갈아타다 갈아엎다 감아올리다 긁어모으다 기어오르다
        알아듣다 들어맞다 받아쓰다 손쓰다 악쓰다 못쓰다 집어내리다 발아하다 제어하다 제어되다
        꺼내리다 꺼당기다 꺼두르다 꺼들다 꺼오다""".split())
    for name in ("observed", "compound-gold", "compound-nouns"):
        seen.update(r["whole"] for r in read(FIXTURES / (name + ".tsv")))
    seen.update(r["link"] + r["head"] for r in read(Path("data/rules/compound-verbs.tsv")))
    groups = {"family": {}, "boundary": {}, "derived": {}}
    for r in read(source / "evidence.tsv"):
        word = r["lemma"]
        if (word in seen or r["source"] != "stdict" or r["status"] != "일반어"
                or not re.fullmatch("[가-힣]+다", word)):
            continue
        left, sep, right = r["raw"].rstrip("0123456789").partition("-")
        if not sep or left + right != word:
            continue
        if left.endswith(("아", "어", "여")) and len(left) > 1 and right != "하다":
            group = "family" if left == "끌어" or right == "놓다" else "boundary"
        elif right == "하다" and len(left) >= 2 and left[0] in "가내사지서나타파주차":
            group = "derived"
        else:
            continue
        groups[group].setdefault(word, (group, word, left, right, r["id"]))
    selected = {}
    for group, size in (("family", None), ("boundary", 300), ("derived", 180)):
        for word in sorted(groups[group], key=rank)[:size]:
            selected.setdefault(word, groups[group][word])
    write_table(output, "group whole left right source", selected.values())


# 표준사전 원형과 경계를 보고 판정한 선행 동사. 동형·생산성 미판정은 공란이다.
REGULAR = set("""가리어 갈아 갉아 감돌아 걷어 곯아 괴어 굽어 긁어 기울어 깨어 꾀어 뀌어 나누어
낚아 날아 내리쏟아 내어 널어 넘어 녹아 놀아 놓아 눌어 늘어 늦추어 다듬어 닦아 달아 닳아
덖어 돌아 되잡아 되짚어 두어 뒤집어 떠돌아 뚫어 뜯어 띠어 맡아 메어 모아 몰아 묵어 묶어
묻어 박아 배어 벌어 벗어 보아 볶아 불어 비틀어 빌어 빚어 빨아 삭아 숙어 쓸어 안아 앉아
앗아 얻어 얼어 얽어 엎어 에돌아 여쭈어 열어 옭아 옮아 으깨어 이루어 잡아 잦아 접어 젖어
졸아 죄어 주어 줄어 쥐어 집어 쪼개어 쫓아 찢어 추어 캐어 털어 틀어 팔아 풀어 핥아
허물어 휘몰아 휘어 흩어""".split())
VARIANTS = dict(그어="긋다", 놓여="놓이다", 들여="들이다", 먹여="먹이다",
                모여="모이다", 옥여="옥이다", 이어="잇다", 죽여="죽이다",
                쥐여="쥐다", 지어="짓다")


def label(row):
    word, left, right = (row[k] for k in ("whole", "left", "right"))
    if row["group"] == "derived":
        return word[0] + "다", "-"
    if right in {"뜨리다", "트리다"} or word in {"달아나다", "달아오르다", "달아지나다",
            "벌어지다", "집어세다", "두어두다", "묵어나다", "졸아붙다", "갈아서다"}:
        return "", "?"
    if word == "물어보다":
        return "묻다", word
    if word in {"물어내다", "물어넣다", "물어들이다"}:
        return "물다", word
    if left in REGULAR:
        return left[:-1] + "다", word
    if left in VARIANTS:
        return VARIANTS[left], word
    return "", "?"


if __name__ == "__main__":
    folder = Path(sys.argv[2])
    sample(Path(sys.argv[1]), folder / "sample.tsv")
    write_table(folder / "reserve.tsv", "group whole left right source first expected",
                ((*row.values(), *label(row)) for row in read(folder / "sample.tsv")))
