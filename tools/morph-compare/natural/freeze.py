"""Create blind review rows. No analyzer output is used here."""
import hashlib
import json
import re
from collections import Counter

from corpus import WORK, Leakage, historical, units, sha256

# Curated lexical targets. Pair each with a different search intent.
PAIRS = """
대통령 대변인 정부 정부군 감독 감동 출시 실시 한국 중국 개최 개최지 월드컵 올림픽
개발 계발 미국 영국 네이버 카카오 삼성 삼정 세계 세대 서비스 서식 최고 최저
총리 총리실 경기 경제 전국 전북 시즌 시간 논란 논문 추진 추진력 결정 결제
서울 서울시 규모 규제 지원 지연 여행 여권 주말 주일 개막 폐막 대표 대회 일본 일보
국회 국화 기술 기술자 부상 부작용 영상 영향 전망 전시 선수 선거 장관 기관
사업 산업 일자리 일기 디지털 디스크 기업 기획 지역 지식 대상 대장 내용 내역
마스크 마트 분야 분기 국민 국립 환경부 환경 올해 오늘 데이터 데이터베이스
현장 현상 구축 구청 방안 방역 시설 시절 운영 운행 기준 기수 기반 기본
온라인 오프라인 대한민국 대한항공 행사 회사 정책 정치 정보 정부 문제 문자
숙소 주소 위치 위기 호스트 호텔 사진 사전 근처 근거 주변 주변인 거리 거래
배려 고려 인테리어 인터넷 화장실 화장품 침대 침실 가격 가구 주방 주차장
테라스 테이블 아침 아버지 공간 공원 내부 외부 욕실 교실 지하철 기차 체크인 체크아웃
분위기 위기 아들 아내 어머니 언니 친구 친척 사람 사랑 남편 남자 학교 학원
프랑스 독일 마을 마음 생활 생일 가족 가정 병원 의원 음악 영화 경찰 경계 작품 작업
사건 사고 소년 소녀 이유 이유식 결혼 결론 영화 영하 연기 연극 배우 배경 장면 화면
모델 모듈 학습 학생 훈련 실행 예제 예측 함수 변수 방법 방식 사용 사용자
입력 출력 코드 코딩 파일 타입 텐서 센서 레이어 레이아웃 이미지 메시지
데이터세트 데이터셋 결과 효과 값 비용 문서 문제 가이드 가중치 구성 구현
과정 가정 형식 형상 객체 개체 분류 분포 라이브러리 프레임워크 이름 의미
버전 변경 설치 설정 시스템 시퀀스 성능 성장 계산 개선 작업 작동 매개변수 변수
프로그램 프로세스 환경 상황 샘플 샘플링 그래프 그래픽 메모리 메모 네트워크 서버
주인 주택 이야기 이사 아버지 아들 남자 남녀 소녀 소년 마음 마을
시간 시각 도시 도서관 역사 행사 영화관 영화제 전쟁 전장 나라 나무 자신 사진
배치 처리 패키지 페이지 행렬 배열 크기 길이 클래스 클라우드 학습률 확률
언어 단어 경로 경계 단계 단계별 툴 도구 예시 표시 명령 설명 문제점 장점
""".split()
CONTROLS = dict(zip(PAIRS[::2], PAIRS[1::2], strict=True))
NOUN = re.compile(r"(?<!\w)(" + "|".join(CONTROLS) +
                  r")(에서|에게|으로|까지|부터|에는|에도|은|는|이|가|을|를|과|와|의|에|로|도|만)?(?!\w)")
SPACE = re.compile(r"(?<!\w)(이런|그런|좋은|재밌는|재미있는|최고의|최악의|어떤|같은|만든|보는|이|그)(영화)([는가를의에와도만]?)(?!\w)")
TYPO = re.compile(r"(?<!\w)(재밋|재미잇)(다|고|는|네요|어요|지만|게|어서)(?!\w)")
PRIVATE = re.compile(r"@|https?://|\d{5}|(?:\d[ .-]*){8}|연락처|전화번호|실명|주소지")
LIMIT = dict(news=500, community=500, administration=500, encyclopedia=500,
             technical=500, review=500, spacing=750, spelling=250)


def offset(text, start, end):
    return [len(text[:start].encode()), len(text[:end].encode())]


def atom(text, start, core_end, end, lemma, pos="noun"):
    return dict(core=offset(text, start, core_end), token=offset(text, start, end),
                analysis=[[lemma, pos]])


def case(query, kind, atoms, reason, derived=False):
    return dict(query=query, kind=kind, derived=derived, reason=reason,
                expected=bool(atoms), gold=[dict(span=a["token"], atoms=[a], fragments=[])
                                            for a in atoms], review="pending")


def agrees(noun, particle):
    coda = (ord(noun[-1]) - 0xac00) % 28
    if particle in ("로", "으로"):
        return (particle == "로") == (coda in (0, 8))
    if particle in ("은", "이", "을", "과"):
        return bool(coda)
    return not coda or particle not in ("는", "가", "를", "와")


def noun_cases(text, index):
    matches = [m for m in NOUN.finditer(text) if agrees(m[1], m[2])]
    for match in matches:
        noun = match[1]
        negative = CONTROLS[noun]
        same = [m for m in matches if m[1] == noun]
        if negative in text or text.count(noun) != len(same):
            continue
        atoms = [atom(text, m.start(), m.end(1), m.end(), noun) for m in same]
        rows = [case(noun, "lemma", atoms, "독립 명사와 후행 조사"),
                case(negative, "control", [], "별개 명사의 표기와 결합 부재")]
        if index % 3 == 0:
            rows.append(case("n:" + noun, "pos", atoms, "명사 지정"))
        if index % 4 == 0:
            rows.append(case(f"{noun} | {negative}", "alternative", atoms, "첫 대안만 출현"))
        for other in matches:
            if (other.start() > match.end() and text[match.end():other.start()] == " "
                    and text.count(other[1]) == 1 and len(same) == 1):
                second = atom(text, other.start(), other.end(1), other.end(), other[1])
                left = f"({noun} | {negative})" if index % 2 else noun
                phrase = case(f"{left} {other[1]}", "group" if index % 2 else "phrase",
                              atoms, "인접한 두 명사구의 순서")
                phrase["gold"] = [dict(span=[atoms[0]["token"][0], second["token"][1]],
                                       atoms=[atoms[0], second], fragments=[])]
                rows.append(phrase)
                break
        return rows
    return []


def additional(text):
    # Only use isolated forms whose other occurrences can be excluded.
    for surface, stem, core, query, pos, kind, reason in [
        ("가까워요", "가까", "가까워", "가깝다", "adjective", "inflection", "ㅂ 불규칙과 종결 어미"),
        ("걸어서", "걸", "걸어", "걷다", "verb", "inflection", "이동을 나타내는 ㄷ 불규칙"),
        ("좋았습니다", "좋", "좋", "좋다", "adjective", "inflection", "과거 시제와 종결 어미"),
        ("좋아요", "좋", "좋", "좋다", "adjective", "inflection", "형용사 활용"),
        ("주셔서", "주", "주", "주다", "verb", "auxiliary", "보조 용언과 높임 어미"),
        ("사용하는", "사용", "사용", "사용", "noun", "derived", "사용에 하다 결합"),
        ("숙소에서", "에서", "에서", "에서", "particle", "particle", "장소를 나타내는 부사격 조사"),
        ("다시", "다시", "다시", "다시", "adverb", "lemma", "반복 부사"),
    ]:
        m = re.search(r"(?<!\w)" + surface + r"(?!\w)", text)
        if not m or text.count(stem) != 1:
            continue
        if query == "주다" and "가져 주셔서" not in text:
            continue
        if query == "걷다" and "지하철역에서 걸어서" not in text:
            continue
        start = m.start() + surface.index(core)
        a = atom(text, start, start + len(core), m.end(), query, pos)
        yield case(query, kind, [a], reason, kind == "derived")
    if "숙소가 " in text and text.count("가") == 1:
        yield case("v:가다", "contrast", [], "주격 조사 가와 이동 동사 구별")


def corrections(text, counts):
    for kind, pattern in [("spelling", TYPO), ("spacing", SPACE)]:
        m = pattern.search(text)
        if not m or counts[kind] >= LIMIT[kind]:
            continue
        if kind == "spacing":
            if text.count("영화") != 1 or "영하" in text:
                continue
            start, end, fix = m.start(2), m.start(2), " "
            lemma, pos, negative = "영화", "noun", "영하"
            reason = "관형어와 명사 영화의 경계"
        else:
            if text.count("재") != 1 or "지루" in text:
                continue
            start, end = m.end(1) - 1, m.end(1)
            fix = "밌" if m[1] == "재밋" else "있"
            lemma, pos, negative = ("재밌다" if fix == "밌" else "재미있다"), "adjective", "지루하다"
            reason = "형용사 어간의 종성 ㅆ과 후행 어미"
        corrected = text[:start] + fix + text[end:]
        edit = dict(original=offset(text, start, end),
                    corrected=offset(corrected, start, start + len(fix)), reason=reason)
        versions = []
        for version, body in [("original", text), ("corrected", corrected)]:
            shift = len(fix) - (end - start) if version == "corrected" else 0
            begin = m.start(2) + shift if kind == "spacing" else m.start()
            core = m.end(2) + shift if kind == "spacing" else m.end(1)
            a = atom(body, begin, core, m.end() + shift, lemma, pos)
            versions.append((version, body, [case(lemma, "lemma", [a], reason),
                                              case(negative, "control", [], "대조 어휘 부재")]))
        return kind, edit, versions
    return None


def generate():
    audit = Leakage()
    for text in historical():
        audit.insert([text], history=True)
    print("historical", len(audit.units))
    counts = Counter()
    seen = set()
    for file in ["ynat.json", "klue-nli.json", "tf.tar.gz", "nsmc.tsv"]:
        split = "validation" if file == "nsmc.tsv" else "holdout"
        for genre, source_id, lines in units(file):
            key = file + "/" + source_id
            if key in seen or (genre != "review" and counts[genre] >= LIMIT[genre]):
                continue
            for location, text, scope in lines:
                if not 10 <= len(text) <= 350 or PRIVATE.search(text):
                    continue
                correction = corrections(text, counts) if genre == "review" else None
                if correction:
                    category, edit, versions = correction
                else:
                    category, edit = genre, None
                    if counts[genre] >= LIMIT[genre]:
                        continue
                    rows = noun_cases(text, counts[genre])
                    if not rows:
                        continue
                    rows.extend(additional(text))
                    versions = [("original", text, rows)]
                if not audit.insert([v[1] for v in versions]):
                    continue
                audit.claim(split, ["KLUE" if file.endswith(".json") else file, key])
                seen.add(key)
                counts[category] += 1
                for version, body, rows in versions:
                    yield dict(document=key, location=location, split=split, genre=genre,
                               error=category if edit else "none", edit=edit, version=version,
                               text=body, scope=scope, sha256=hashlib.sha256(body.encode()).hexdigest(),
                               cases=[dict(row, query_id=f"{row['kind']}/{row['query']}")
                                      for row in rows])
                break
    print(counts, audit.counts)


if __name__ == "__main__":
    with (WORK / "gold.jsonl").open("w") as out:
        for doc in generate():
            print(json.dumps(doc, ensure_ascii=False, sort_keys=True), file=out)
    print(sha256(WORK / "gold.jsonl"))
