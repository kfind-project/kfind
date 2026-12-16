"""검색과 무관하게 원문 후보와 경쟁 원형을 묶는다."""
from population import ROOT, read, relations
from collections import defaultdict
import re

# 같은 연결형의 다른 후행어, 같은 후행어의 다른 연결형, 표기 경쟁
pairs = """
나가다 나서다 따라가다 나가떨어지다
나오다 나가다 따라오다 내오다
나서다 나오다 올라서다 내려서다
내놓다 내주다 돌려놓다 빼놓다
내주다 내놓다 넘겨주다 건네주다
지나가다 지나오다 따라가다 지나다니다
올라가다 올라오다 지나가다 올라타다
올라오다 올라가다 따라오다 올라앉다
따라가다 따라오다 지나가다 따라잡다
따라오다 따라가다 올라오다 따라붙다
살아남다 살아가다 남기다 살아나다
받아들이다 받아들다 끌어들이다 받아쓰다
지켜보다 지켜내다 살펴보다 올려보다
살펴보다 살리다 지켜보다 올려보다
들어서다 들어앉다 돌아서다 들어차다
돌아서다 돌아다니다 들어서다 돌아앉다
돌아다니다 돌아서다 걸어다니다 찾아다니다
넘어서다 넘어지다 따라서다 넘겨주다
물러나다 물러가다 새나다 물러서다
알아듣다 알아채다 넘겨듣다 알아먹다
다가오다 다가가다 따라오다 다가서다
건너가다 건너오다 따라가다 건너뛰다
돌려받다 돌려주다 건네받다 돌려보다
올려놓다 올려보다 내려놓다 돌려놓다
뛰어들다 뛰어넘다 들어서다 뛰어놀다
흘러가다 흘러오다 따라가다 흘러넘치다
물려받다 물려주다 넘겨받다 물러서다
""".strip()
# 별도 어휘군
other = """
처벌하다 처분하다 처벌되다
해결하다 해명하다 해결되다
보호하다 보도하다 보호되다
요구하다 요청하다 요구되다
신고하다 신청하다 신고되다
"""
specs = {w: neg for w, *neg in map(str.split, (pairs + other).splitlines())}


def splits(rows):
    by_word = defaultdict(set)
    for whole, first, link, head in rows:
        if link + head != whole:
            raise ValueError((whole, link, head))
        by_word[whole].add((first, link, head))
    return {w: sorted(options) for w, options in by_word.items()}


def forms(word, evidence):
    stem = word[:-1]
    yield from (stem + suffix for suffix in
                "다 고 지 기 게 지만 고자 던 다는 겠어요 죠 고요 겠습니다 자 거나 더니".split())
    final = (ord(stem[-1]) - 0xAC00) % 28
    before_n = stem[:-1] + chr(ord(stem[-1]) - 8) if final == 8 else stem
    yield from (before_n + suffix for suffix in ("는", "는데", "니"))
    paired = ("며", "면", "려고", "려면")
    # 받침 ㄹ은 ㄴ·ㅂ·ㅅ 앞에서 탈락한다.
    if final in (0, 8):
        yield from (stem + suffix for suffix in paired)
        base = before_n
        yield from (base + suffix for suffix in ("세요", "십시오"))
        for consonant, endings in ((4, ("", "다", "다는")), (8, ("", "까")), (17, ("니다", "니까"))):
            for ending in endings:
                yield base[:-1] + chr(ord(base[-1]) + consonant) + ending
    else:
        yield from (stem + suffix for suffix in ("습니다", "습니까"))
        # ㄷ 불규칙의 모음 앞 어간을 사전 활용 자료에서 확인한다.
        vowel_stems = {s[:-1] for s in evidence["AOrEo"] if s.endswith(("아", "어"))
                       and len(s) == len(stem) + 1}
        for base in vowel_stems:
            yield from (base + suffix for suffix in ("은", "을", "으니", "으세요", "으십시오"))
            yield from (base + "으" + suffix for suffix in paired)
    for form in evidence["AOrEo"]:
        yield from (form + suffix for suffix in ("", "요", "서", "도", "라"))
    for form in evidence["Past"]:
        yield from (form + suffix for suffix in
                    "다 고 어 어요 으니 으면 습니다 습니까 지 는데 던 다는 더니 겠어요".split())


def inventory(rows):
    evidence = defaultdict(lambda: defaultdict(set))
    for r in rows:
        if r["lemma"] in specs:
            evidence[r["lemma"]][r["state"]].add(r["surface"])
    mapping = defaultdict(set)
    for word in specs:
        for surface in forms(word, evidence[word]):
            mapping[surface].add(word)
    return mapping


def candidates(lines, mapping):
    indexed = defaultdict(set)
    for surface, words in mapping.items():
        for suffix in ("", "라고", "라는", "는", "은", "도", "를", "을", "만", "이", "가"):
            indexed[surface + suffix].update((word, len(surface)) for word in words)
    tokens = re.compile("[가-힣]+")
    for i, text in enumerate(lines, 1):
        for match in tokens.finditer(text):
            options = indexed.get(match[0])
            if options:
                for word, size in sorted(options):
                    yield word, i, text, match.start(), match.start() + size


if __name__ == "__main__":
    mapping = inventory(read(ROOT.parent / "compound-audit/run1/forms.tsv"))
    options = splits(relations())
    with (ROOT / "gold.txt").open() as lines:
        for w, i, s, a, b in candidates(lines, mapping):
            print(i, w, len(s[:a].encode()), len(s[:b].encode()),
                  options.get(w, []), s[:a] + "[" + s[a:b] + "]" + s[b:].rstrip(), sep="\t")
