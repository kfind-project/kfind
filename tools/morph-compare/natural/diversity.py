"""Freeze additional NSMC validation candidates before search. All labels need review."""
import csv
import hashlib
import json
import re
from collections import Counter

from corpus import Leakage, WORK, historical, sha256
from freeze import CONTROLS, PRIVATE, atom, case, offset
from gold import documents, validate

NOUNS = set(CONTROLS) | set("""
평점 최고 스토리 내용 감독 재미 감동 시간 생각 마음 기억 최악 사랑 결말 마지막 액션 여운
소재 드라마 배우 원작 느낌 이해 가슴 주인공 눈물 반전 연출 모습 전개 인생 인간 연기력
몰입 이유 여자 세상 제목 매력 부분 현실 남자 중간 수준 캐릭터 긴장감 시대 추억 기대 점수
분위기 대사 노래 의미 포스터 공감 감정 주제 예전 장르 작가 시리즈 공포 웃음 명작 개연성
시나리오 관객 설정 기분 이름 캐스팅 여주인공 몰입도 영상미 쓰레기 가치 엔딩 초반 교훈 얼굴
애니 머리 의도 코미디 줄거리 엄마 전기세 소설 더빙 스릴러 상황 요소 짜증 만화 나이 감성
아들 여배우 스릴 희망 죽음 옛날 사회 시청률 목소리 나라 메시지 연출력 결론 표현 전설 화면
얘기 완성도 소리 과거 평론 어른 별점 예고편 실화 집중 애니메이션 아쉬움 과정 인물 박수
정신 전편 상상력 역할 만점 전작 미래 사건 알바 그래픽 관심 흥미 막판 다큐 복수 후반부
각본 스케일 작품성 스타일 미소 명성 불륜 관계 제작비 취향 설명 흐름 시절 노력 편집 주연
평가 막장 한계 행복 완성 시도 소름 볼거리 실망 로맨스 연기자 관람 관람객 소재 감성 비극
홍콩 코믹 코메디 멜로 러브스토리 공포물 좀비 속편 전반부 배역 반응 추리 표현력 신선함
연기상 감상 추천 시청 관점 무대 심리 음악 표정 진심 진실 유머 비디오 극장 영화관 감독님
개봉 현실성 대박 감탄 배우진 분위기 매력 연애 애정 완벽 편견 개인 원작자
맛 눈 돈 점 말 꿈 책 곳 날 편 일 분 삶 힘 글 탓 끝 값 상 밤 신 봄 길 사람 이유 작품
나라 날씨 단어 감독님 영화제 풍경 방법 부분 수준 모습 장면 작품성 애정 존재 문제
마지막 문제점 캐릭 대본 손 발 눈빛 디테일 웃음 코드 색 색깔 공간 판타지 전율
운명 작곡 발상 생각 분위기 흔적 뜻 시간 낭비 집중력 선물 내용물 자신 대중 감각 날들
여자친구 남자친구 남녀 사실 일상 점수 비디오 친구들 반응 매니아 팬들 관계성
학교 나라 헐리우드 수작 시선 등장인물 인물들 배우들 사람들 아이들 장면들
""".split())
LEX = "|".join(sorted(NOUNS, key=lambda s: (-len(s), s)))
PART = r"(에서|에게|으로|까지|부터|에는|에도|은|는|이|가|을|를|과|와|의|에|로|도|만)"
WORD = re.compile(r"(?<!\w)(" + LEX + ")" + PART + r"?(?!\w)")
GENITIVE = "|".join(sorted(noun + "의" for noun in NOUNS if len(noun) > 1))
ATTR = "좋은|많은|다른|재미있는|재밌는|없는|있는|같은|봤던|보는|본|나온|나쁜|만든|느낀|새로운|멋진|슬픈|작은|어린|아름다운"
JOIN = re.compile(r"(?<!\w)(" + GENITIVE + "|" + ATTR + "|이런|그런|저런|어떤|모든|이|그|내|우리|무슨|이러한|아무)("
                  + LEX + ")" + PART + r"?(?!\w)")
SPLIT = re.compile(r"(?<!\w)(" + LEX + ") " + PART + r"(?!\w)")
# observed, corrected, lemma, POS, family, core syllables
FORMS = """
봣 봤 보다 verb past 1
햇 했 하다 verb past 1
됬 됐 되다 verb contraction 1
됫 됐 되다 verb contraction 1
잇 있 있다 adjective coda 1
없엇 없었 없다 adjective past 1
좋앗 좋았 좋다 adjective past 1
같앗 같았 같다 adjective past 1
재밋었 재밌었 재밌다 adjective stem-coda 2
재미잇었 재미있었 재미있다 adjective stem-coda 3
보겟 보겠 보다 verb modal 1
모르겟 모르겠 모르다 verb modal 2
하겟 하겠 하다 verb modal 1
싶엇 싶었 싶다 adjective past 1
나왓 나왔 나오다 verb past 2
갓 갔 가다 verb past 1
왓 왔 오다 verb past 1
만들엇 만들었 만들다 verb past 2
울엇 울었 울다 verb past 1
웃엇 웃었 웃다 verb past 1
몰랏 몰랐 모르다 verb irregular 2
알앗 알았 알다 verb past 1
들엇 들었 듣다 verb irregular 1
잊엇 잊었 잊다 verb past 1
아니엿 아니었 아니다 adjective copula 2
잼있 재미있 재미있다 adjective colloquial 2
마니 많이 많이 adverb phonetic 2
너므 너무 너무 adverb phonetic 2
넘흐 너무 너무 adverb phonetic 2
진짜루 진짜로 진짜로 adverb vowel 3
정말루 정말로 정말로 adverb vowel 3
어떻케 어떻게 어떻다 adjective aspiration 2
어케 어떻게 어떻다 adjective colloquial 2
시작됬 시작됐 시작되다 verb contraction 3
끝낫 끝났 끝나다 verb past 2
보앗 보았 보다 verb past 1
남앗 남았 남다 verb past 1
봐야겟 봐야겠 보다 verb modal 1
모르갰 모르겠 모르다 verb vowel 2
바꼈 바뀌었 바뀌다 verb wi 2
사겼 사귀었 사귀다 verb wi 2
보구 보고 보다 verb vowel 1
하구 하고 하다 verb vowel 1
""".strip().splitlines()
FORMS = {row[0]: row[1:] for row in map(str.split, FORMS)}
SPELL = re.compile(r"(?<!\w)(" + "|".join(FORMS)
                   + r")(다|고|는|네요|어요|지만|는데|음|습니다|다니|다만|다니까)?(?!\w)")
RIVALS = {"가": "v:가다", "이": "n:이", "도": "n:도", "만": "n:만", "은": "n:은",
          "과": "n:과", "와": "v:오다", "로": "n:로", "을": "n:을", "는": "v:늘다"}
INTERNAL = {"영화관": "영화", "영화제": "영화", "시청률": "시청", "연기력": "연기",
            "완성도": "완성", "영상미": "영상", "연출력": "연출", "몰입도": "몰입",
            "여배우": "배우", "여주인공": "주인공", "등장인물": "인물", "집중력": "집중",
            "제작비": "제작", "예고편": "예고", "표현력": "표현", "줄거리": "거리"}


def agrees(noun, particle):
    coda = (ord(noun[-1]) - 0xac00) % 28
    if particle in ("로", "으로"):
        return (particle == "로") == (coda in (0, 8))
    if particle in ("은", "이", "을", "과"):
        return bool(coda)
    return not coda or particle not in ("는", "가", "를", "와")


def errors(text):
    for m in SPELL.finditer(text):
        fix, lemma, pos, family, core = FORMS[m[1]]
        if pos == "adverb" or m[1] in ("하구", "보구", "어떻케", "어케"):
            if m[2]:
                continue
        elif not m[2]:
            continue
        yield (family, m.start(), m.end(1), fix, m.start(), int(core), m.end(),
               lemma, pos, m[1] + " → " + fix)
    for m in SPLIT.finditer(text):
        if agrees(m[1], m[2]):
            yield ("particle", m.end(1), m.start(2), "", m.start(), len(m[1]), m.end(),
                   m[1], "noun", "체언 뒤 조사 붙여쓰기")
    for m in JOIN.finditer(text):
        if len(m[1]) == len(m[2]) == 1:
            continue
        if agrees(m[2], m[3]) and m[2] != "영화":
            family = ("genitive" if m[1].endswith("의") else
                      "adnominal" if m[1] in ATTR.split("|") else "determiner")
            yield (family, m.start(2), m.start(2), " ", m.start(2), len(m[2]), m.end(),
                   m[2], "noun", m[1] + " 뒤 독립 명사")


def candidates(text):
    for family, i, j, fix, begin, length, end, lemma, pos, reason in errors(text):
        corrected = text[:i] + fix + text[j:]
        if corrected.count(lemma if pos == "noun" else corrected[begin:begin+length]) != 1:
            continue
        edit = dict(original=offset(text, i, j), corrected=offset(corrected, i, i+len(fix)),
                    reason=reason)
        versions = []
        for body, shift in [(text, 0), (corrected, len(fix)-(j-i))]:
            start = begin + (shift if i == j else 0)
            width = len(fix) if shift and pos == "adverb" else length
            if shift and family == "colloquial":
                width = len(fix) if lemma == "재미있다" else length
            a = atom(body, start, start+width, end+shift, lemma, pos)
            versions.append((body, case(lemma, pos, [a], reason)))
        yield family, lemma, edit, versions

    words = [m for m in WORD.finditer(text) if agrees(m[1], m[2]) and text.count(m[1]) == 1]
    for a, b in zip(words, words[1:]):
        if text[a.end():b.start()] == " ":
            atoms = [atom(text, m.start(), m.end(1), m.end(), m[1]) for m in (a, b)]
            row = case(a[1] + " " + b[1], "phrase", atoms, "인접 명사의 순서와 조사")
            row["gold"] = [dict(span=offset(text, a.start(), b.end()), atoms=atoms, fragments=[])]
            yield "phrase", row["query"], None, [(text, row)]
    for m in words:
        inner = INTERNAL.get(m[1])
        if inner and text.count(inner) == 1:
            row = case("n:" + inner, "compound", [], m[1] + " 내부 성분의 독립 명사 해석")
            yield "compound", ("compound", m[1]), None, [(text, row)]
        rival = RIVALS.get(m[2])
        if rival and text.count(m[2]) == 1:
            row = case(rival, "contrast", [], m[1] + " 뒤 조사 " + m[2] + "의 독립 어휘 해석")
            yield "contrast", (m[1], rival), None, [(text, row)]


def generate():
    audit = Leakage()
    for text in historical():
        audit.insert([text], history=True)
    seen = set()
    for doc in documents():
        audit.insert([doc["text"]], history=True)
        if doc["document"].startswith("nsmc.tsv/"):
            seen.add(doc["document"].split("/")[-1])
    counts, labels = Counter(), Counter()
    # historical() checks both files against the pinned NSMC digests.
    for source in ("nsmc-test.tsv", "nsmc.tsv"):
        with (WORK / source).open() as stream:
            for item in csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE):
                text = item["document"]
                if item["id"] in seen or not 10 <= len(text) <= 350 or PRIVATE.search(text):
                    continue
                for family, label, edit, versions in candidates(text):
                    if counts[family] >= {"contrast": 1000, "phrase": 500}.get(family, 400):
                        continue
                    if labels[label] >= (10 if edit or family == "compound" else 3):
                        continue
                    if not audit.insert([v[0] for v in versions]):
                        break
                    seen.add(item["id"])
                    counts[family] += 1
                    labels[label] += 1
                    for version, (body, row) in zip(["original", "corrected"], versions):
                        doc = dict(document=source+"/"+item["id"], location=item["id"],
                                   split="validation", genre="review", scope="raw", text=body,
                                   sha256=hashlib.sha256(body.encode()).hexdigest(), edit=edit,
                                   error=family, version=version,
                                   cases=[dict(row, query_id=row["kind"]+"/"+row["query"])])
                        validate(doc)
                        yield doc
                    break
    print(counts, audit.counts)


if __name__ == "__main__":
    path = WORK / "diversity.jsonl"
    with path.open("w") as out:
        for doc in generate():
            print(json.dumps(doc, ensure_ascii=False, sort_keys=True), file=out)
    print(sha256(path))
