"""고정한 기준 원장에서 명사 경계와 기존 자동 판정, 지정 전용 사례를 복원한다."""
import argparse
import csv
import json
from pathlib import Path
import sys

from residual_review import START, boundaries, digest, signature, snapshot


def read(path):
    with path.open(encoding="utf8") as source:
        yield from csv.DictReader(source, delimiter="\t")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    directory = Path(__file__).resolve().parents[3] / "docs/benchmarks"
    for name, expected in START.items():
        if digest((args.baseline / (name + ".jsonl")).read_bytes()) != expected:
            raise ValueError(f"기준 SHA-256 {name}")
    before = snapshot(args.baseline)
    seen = set()
    with args.output.open("x", encoding="utf8") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow("원천 문서 시작 끝 방식 판정 원형 근거 경계 출처 이전 현재".split() + ["변경 근거"])

        def record(key, label, lemma, reason, boundary, change=""):
            routes = before[key]
            if key in seen:
                raise ValueError(key)
            seen.add(key)
            # 교정문은 같은 문서의 두 방식에 공통 적용하고 결과는 각각 검토했다.
            if key[0] == "VV.csv#1677":
                _, i, _, _, mode = key
                if i in (6811, 7001) or (i == 3245 and mode == "forced"):
                    label = "표기 문제"
                    reason = {6811: "사귀었습니다", 7001: "좋아했습니다",
                              3245: "없을 것입니다"}[i] + " 교정 시 내부 VV 없음"
                elif i == 8263:
                    label, reason = "근거 부족", "입력불가습니다의 의도와 교정 범위 미확인"
                elif i == 6453:
                    label, reason = "표기 문제", "재있었습니다의 의도 미확인. 표준 사례에서 제외"
            digest = signature(routes)
            writer.writerow([*key, label, lemma, reason, boundary,
                             "/".join(r[1] + "@" + r[2] for r in routes),
                             digest, "-" if change else digest, change])

        for row in read(directory / "2026-12-20-connected.tsv"):
            i, a, b = map(int, row.values())
            key = ("VV.csv#1677", i, a, b, "auto")
            rules = {6: [], 9: ["particle.only"]}[b - a]
            if before[key] != [["니다", "ProperNoun", "full-pos-lexicon", rules]]:
                raise ValueError(key)
            record(key, "구조 오귀속", "사전 원형 확인", "Person-actor.csv#6332",
                   "어미 내부 NNP" + ("+만" if rules else ""),
                   "RuntimeComponent 앞에 명사 또는 명사형·관형사형 연결 없음")

        for row in read(directory / "2026-12-20-residual-positions.tsv"):
            if row["자동"] not in ("본품사", "허용 동형"):
                continue
            key = (row["원천"], int(row["문서"]), int(row["시작"]), int(row["끝"]), "auto")
            label = "정상 본품사" if row["자동"] == "본품사" else "허용 동형"
            record(key, label, "사전 원형 확인", row["근거"], row["근거"])

        for i, a in [(1984, 57), (5495, 27), (5976, 155), (7017, 169), (7472, 75), (7800, 68)]:
            key = ("VV.csv#81", i, a, a + 6, "forced")
            if before[key] != [["간다", "Verb", "forced", ["ending.final-da"]]]:
                raise ValueError(key)
            if (key[0], i, a, a + 6, "auto") in before:
                raise ValueError(key)
            record(key, "근거 부족", "미확인", "VV#81과 가다·갈다 활용 경합",
                   "간+다 뒤 는. 자동은 Person-actor#672·Place#269와 주제 조사")
        documents = list(map(json.loads, (args.baseline / "documents.jsonl").read_bytes().splitlines()))
        for key, routes in before.items():
            source, _, _, _, mode = key
            if key in seen or mode != "forced" or source not in ("VV.csv#1677", "VV.csv#81"):
                continue
            left, core, right = boundaries(documents, key)
            if any(r[1:3] != ["Verb", "forced"] for r in routes):
                raise ValueError(key)
            if source == "VV.csv#81":
                competition = {"간다": "가다·갈다 Inflect#671·672", "간사": "간사 명사",
                               "간은": "간+은", "간을": "간+을"}
                record(key, "근거 부족", "미확인", competition[core],
                       "간/VV 독립 활용과 경쟁. " + ("앞 성분 결합 미확인" if left else "독립 표기"))
                continue
            rule = routes[0][-1][0]
            if rule == "ending.nominalizer" and core.startswith("님"):
                if not left and not right and core in ("님이", "님도", "님은"):
                    record(key, "정상 본품사", "사전 원형 확인", "O654245", "니+ㅁ 및 이·도·은")
                    continue
                reason = "니+ㅁ과 호칭·접미사 님 경합. 앞 성분과 니의 결합 미확인"
            elif core == "니다" and rule == "ending.final-da":
                reason = "니+다와 종결 어미 경합. 앞 성분과 연결할 독립 근거 필요"
            else:
                reason = "다니다 등 더 긴 어간과 내부 니의 독립 활용 경계 미확인"
            record(key, "근거 부족", "사전 원형 확인", "O654245·O120970", reason + " / " + rule)
        for key, routes in before.items():
            source, _, _, _, mode = key
            if mode != "forced" or source not in ("VV.csv#4595", "VV.csv#4612", "VA.csv#1439", "VV.csv#366"):
                continue
            left, core, right = boundaries(documents, key)
            if left or right:
                continue
            if source == "VV.csv#366":
                if all(r[3][0] in ("ending.honorific", "ending.nominalizer-gi") for r in routes):
                    record(key, "정상 본품사", "사전 원형 확인", "O716431", "계+시 또는 계+기와 조사")
                continue
            expected = {"씬": "ending.past-adnominal", "씨는": "ending.present-adnominal",
                        "씨네": "ending.final-ne"}
            if core in expected and all(r[3] == [expected[core]] for r in routes):
                entry = {"VV.csv#4595": "O1122201", "VV.csv#4612": "O1115902",
                         "VA.csv#1439": "O1053840"}[source]
                record(key, "정상 본품사", "사전 원형 확인", entry,
                       "씰의 ㄹ 탈락" if source == "VV.csv#4612" else "씨+ㄴ·는·네")
        contrasts = {
            "호칭경합": "O654245 니+ㅁ과 님 경합. 앞 성분과의 연결 미확인",
            "니활용": "O654245 내부 니와 긴 어간·어미의 경계 미확인",
            "간활용": "VV#81과 간+조사·가다·갈다 경합. 독립 간 활용 근거 필요",
            "선어말": "EP#30과 었/VV의 왼쪽 경계 경합. 독립 어간 용례 필요",
            "파생": "Inflect#34814 적이/VV와 적+이다. 앞 명사 결합 미확인",
            "높임": "오+시+어와 올의 ㄹ 탈락 경합. 독립 올 용례 필요",
            "올리다": "올리다와 내부 올의 경계 미확인",
        }
        for row in read(directory / "2026-12-20-contrasts.tsv"):
            s, mode, proof, ids = row.values()
            for item in ids.split():
                key = (s, *map(int, item.split("-")), mode)
                routes = before[key]
                if proof == "명사연결":
                    if any(r[1] != "ProperNoun" for r in routes):
                        raise ValueError(key)
                    name = "Person-actor#6332" if s == "VV.csv#1677" else "Person-actor#672·Place#269"
                    record(key, "허용 동형", "사전 원형 확인", name,
                           "앞 명사 경로와 NominalParticleChain이 끝까지 연결")
                    continue
                if any(r[1] != "Verb" for r in routes):
                    raise ValueError(key)
                reason = contrasts.get(proof)
                if not reason:
                    if proof not in {"v:듣다", "v:따르다", "v:받다", "v:보이다", "adj:어떻다",
                                     "adj:없다", "v:먹다", "v:오다", "adj:있다", "v:있다", "n:적"}:
                        raise ValueError(proof)
                    reason = proof + " 적중이 시작점 포함. 별개 원형의 고유 활용 근거 필요"
                lemma = "사전 원형 확인" if s == "VV.csv#1677" else "미확인"
                record(key, "근거 부족", lemma, reason,
                       " / ".join("+".join(r[3]) or "기본형" for r in routes))
        for key, routes in before.items():
            s, i, _, _, mode = key
            if key in seen or mode != "auto" or s not in ("VV.csv#1677", "VV.csv#81"):
                continue
            left, core, right = boundaries(documents, key)
            if any(r[1] != "ProperNoun" for r in routes):
                raise ValueError(key)
            if s == "VV.csv#81":
                evidence = "Person-actor#672·Place#269"
                reason = {"인": "인간+답다와 인+간다의 뒤 경계 경합",
                          "물러": "물러가다의 인용형과 명사 뒤 고 경합",
                          "옮겨": "옮겨가다의 인용형과 명사+는 경합"}[left]
            elif left == "빨라집" and core == "니다" and not right:
                record(key, "허용 동형", "사전 원형 확인", "Person-actor#6332",
                       "빨/용언+관형형 뒤 라·집 명사 연결")
                continue
            elif i == 1664:
                record(key, "표기 문제", "사전 원형 확인", "Person-actor#6332",
                       "직접 인용 부호로 라고를 분리하면 NNP 없음")
                continue
            else:
                evidence = "Person-actor#6332"
                reason = ("없을 것입니다로 띄어도 자동 NNP 유지. 왼쪽 경계 미확인"
                          if i == 3245 else "ㅂ 융합형 앞 경계 미확인. 독립 종결 어미 시작점 없음")
            record(key, "근거 부족", "사전 원형 확인", evidence, reason)
        for row in read(directory / "2026-12-20-remaining.tsv"):
            source, mode, entry, rival, ids = row.values()
            for item in ids.split():
                key = (source, *map(int, item.split("-")), mode)
                left, core, right = boundaries(documents, key)
                routes = before[key]
                if rival == "Place#18345":
                    if left or right or core != "예이다" or routes != [
                        ["예이다", "ProperNoun", "full-pos-lexicon", []]
                    ]:
                        raise ValueError(key)
                    record(key, "허용 동형", "사전 원형 확인", rival, "독립 지명")
                    continue
                if not all(r[1] in ("Verb", "Adjective") and r[3] for r in routes):
                    raise ValueError(key)
                label, lemma, reason = assess_reading(left, core, right, routes, entry, rival)
                record(key, label, lemma, reason, " / ".join("+".join(r[3]) for r in routes))
        if seen != before.keys():
            raise ValueError(f"누락된 기준 판정 {len(before.keys() - seen)}건")
    print(len(seen), file=sys.stderr)


def regular_form(stem, rule):
    """규칙 활용의 종성 결합과 ㄹ 탈락을 독립 대조한다."""
    index = ord(stem[-1]) - ord("가")
    if not 0 <= index < 11172:
        return None
    final = index % 28
    if rule == "ending.present-adnominal":
        return (stem[:-1] + chr(ord(stem[-1]) - 8) if final == 8 else stem) + "는"
    if rule == "ending.nominalizer" and final == 8:
        return None
    endings = {"ending.past-adnominal": (4, "은"), "ending.future-adnominal": (8, "을"),
               "ending.nominalizer": (16, "음")}
    if rule not in endings:
        return None
    jong, full = endings[rule]
    if final not in (0, 8):
        return stem + full
    return stem[:-1] + chr(ord(stem[-1]) - final + jong)


def assess_reading(left, core, right, routes, entry, rival):
    kind, other = rival.split("/", 1)
    if kind not in ("대조", "중첩") or not other:
        raise ValueError(rival)
    known = entry != "-"
    proof = (entry + " / " if known else "") + rival
    lemma = "사전 원형 확인" if known else "미확인"
    if right:
        need = "일치 다음 성분의 독립된 결합 근거"
    elif left:
        need = "앞 성분과 내부 어간의 결합 근거"
    elif not known:
        need = "경쟁 분절과 구별되는 독립 원형 용례"
    elif len(routes) > 1:
        need = "병합 전 분석별 활용 대응"
    else:
        word, pos, _, rules = routes[0]
        if (pos == "Verb" and "=VV/" in entry and len(rules) == 1
                and regular_form(word.removesuffix("다"), rules[0]) == core):
            return "정상 본품사", lemma, proof + " / 독립 동사 관형형·명사형"
        if rules == ["contraction.eu-drop", "ending.aoeo"] and word.endswith("르다"):
            need = "해당 표제어의 르·ㅡ 교체 자료"
        elif rules == ["ending.humble-wa"]:
            need = "해당 어간의 하오체와 조사 와의 구별 근거"
        elif any(rule.startswith("ending.auxiliary-") for rule in rules):
            need = "해당 원형의 연결형과 보조 결합 자료"
        else:
            need = "해당 비일반어의 독립 활용 자료"
    return "근거 부족", lemma, proof + " / " + need + " 필요"


if __name__ == "__main__":
    main()
