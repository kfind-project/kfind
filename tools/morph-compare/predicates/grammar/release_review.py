"""고정 비교 원장의 정책 위반 범위와 실제 실행 경로를 문장 단위로 대조한다."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess

from release_ledger import rows, sha


# LocalConstraint의 원문 근거는 해당 분석에 한해 사용한다.
CONSTRAINTS = {
    "ConnectiveInCountedPhrase": "수량 관형어가 요구하는 단위 명사 자리에 연결 어미를 붙인 동사를 놓을 수 없음",
    "BoundCaseParticleBoundary": "앞 성분에 결합한 조사 경계에서 독립 동사 활용을 시작할 수 없음",
    "UnlicensedFusedConnective": "붙여 쓴 후행 용언이 요구하는 선행 연결형이 성립하지 않음",
    "DerivationalSuffixBoundary": "파생 접사의 어기와 제시된 동사 활용의 분절이 양립하지 않음",
    "FiniteVerbInDependentNounPhrase": "관형어가 요구하는 의존 명사 자리에 종결 용언을 놓을 수 없음",
    "BareStemJunction": "연결 어미 없이 선행 어간 내부에서 새 용언을 시작함",
    "NominalSuffixRole": "명사 접미사 결합에서 동사 경계를 설정할 수 없음",
    "BoundPredicateSuffix": "명사 어기에 붙는 파생 성분을 독립 용언으로 분석하는 데 필요한 연결형 부재",
    "CopulaAttachment": "지정사와 선행 체언의 경계를 침범함",
    "AdnominalClauseAttachment": "관형절의 피수식어 또는 필수 결합 경계가 성립하지 않음",
    "NominalPrefixRole": "접두사와 어기의 결합 내부에서 관형형을 시작함",
    "PredicateInNominalCoordination": "병렬 명사구에서 뒤 접속 성분이 요구하는 명사 자리를 위반함",
    "TerminalEndingBoundary": "종결 또는 관형 어미 뒤에 붙일 수 없는 잔여 활용부가 있음",
    "DirectiveInNominalPhrase": "명사구 내부에서 종결 명령형의 어미 경계가 성립하지 않음",
}


def trace(row, binary, data):
    start = row["before"][2]
    lines = subprocess.check_output(
        [binary, data, row["query"], row["text"], str(start), "10000"], encoding="utf-8"
    ).splitlines()
    assert lines.pop() == "truncated=false"
    return [line for line in lines if "generated=true" in line]


def review(row, candidates):
    text = row["text"].encode()
    assert sha(text) == row["hash"]
    _, _, a, b, c, d = row["before"]
    assert a <= c < d <= b and text[a:b].decode() == row["surface"]
    exact = [e for e in candidates if f"analysis={a}..{b} " in e]
    evidence = []
    for entry in exact:
        hit = re.search(r"constraint: (\w+), analysis: (\d+)\.\.(\d+), evidence: (\d+)\.\.(\d+)", entry)
        if hit:
            left, right, start, end = map(int, hit.groups()[1:])
            assert 0 <= start < end <= len(text)
            assert a <= left < right <= b
            evidence.append((hit[1], start, end, text[start:end].decode()))
    row.update(evidence=evidence, candidates=candidates)
    if row["method"] == "기존 판정":
        return
    if row["after"]:
        _, _, start, end, ca, cb = row["after"]
        assert (start, ca, cb) == (a, c, d)
        assert text[a:end].decode() == row["replacement"]
        # 종결형과 보조사는 채택된 프로그램 뒤에서 최종 반환 범위를 넓힌다.
        extended = any(f"analysis={a}..{end} " in e and "included=true" in e for e in candidates)
        retained = row["oldPaths"] == row["newPaths"] and any("included=true" in e for e in exact)
        if not (extended or retained):
            row["reason"] = "교체 범위의 직접 생성 경로 재확인 필요"
            return
        suffix = text[b:end].decode()
        prefix = text[:a].decode().split(" ")[-1]
        if extended and any("structural.compound-verb" in p for p in row["newPaths"]):
            reason = "같은 핵심 범위에 합성 성분의 후행 용언 활용부까지 포함"
        elif suffix in {"만", "마는"} and row["surface"].endswith(("니다", "니까")):
            reason = "격식체 종결 뒤 양보 보조사까지 포함"
        elif suffix in {"잖아", "잖아요"} and row["surface"].endswith("다"):
            reason = "인용형 -다 뒤 축약된 -잖아요까지 포함"
        elif suffix in {"잖아", "잖아요"} and "가" <= row["surface"][-1] <= "힣" and (
            ord(row["surface"][-1]) - ord("가")
        ) % 28 == 20:
            reason = "과거 선어말 어미 뒤 종결형까지 포함"
        else:
            row["reason"] = "뒤 활용부와 보조사 결합의 개별 판독 필요"
            return
        if prefix and row["query"] in {"v:하다", "v:되다"}:
            reason += " (기존 단독 질의의 어기 뒤 성분 채택은 별도 유보)"
        row.update(method="규칙 검증", decision="정당한 범위 교정", reason=reason)
    elif evidence and len(evidence) == len(exact) and all("included=false" in e for e in exact):
        labels = {e[0] for e in evidence}
        if len(labels) == 1 and labels <= CONSTRAINTS.keys():
            row.update(method="규칙 검증", decision="정당한 오탐 제거", reason=CONSTRAINTS[labels.pop()])
    elif row["oldPaths"] == ["ending.connective-doe"] and text[b:].decode().startswith(
        ("고", "는", "어", "다", "므로", "지만", "었", "지", "니까")
    ):
        row.update(method="규칙 검증", decision="정당한 오탐 제거",
                   reason="연결 어미 -되에 후행 어미를 직접 결합할 수 없음")
    elif row["oldPaths"] == ["structural.ending-path"] and row["surface"] == row["query"][2:-1] + "다고":
        row.update(method="규칙 검증", decision="정당한 오탐 제거",
                   reason="동사 현재 평서 인용에 필요한 -ㄴ다/-는다가 없으며 형용사 경로는 별도")
    elif row["surface"] == row["query"][2:-1] + "구나":
        row.update(method="규칙 검증", decision="정당한 오탐 제거",
                   reason="동사 현재 감탄형에 필요한 -는구나의 -는이 없음")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("data", type=Path)
    args = parser.parse_args()
    annotations = {}
    for entry in rows(Path(__file__).with_name("release_readings.jsonl")):
        for ident in entry["ids"]:
            assert ident not in annotations
            annotations[ident] = entry["reason"]
    seen = set()
    counts = Counter()

    def examine(row):
        assert max(row["multiplicity"]) == 1
        review(row, trace(row, args.binary, args.data))
        assert row["reason"]
        return row

    with ThreadPoolExecutor(max_workers=4) as pool:
        for row in pool.map(examine, rows(args.ledger)):
            ident = row["id"]
            assert ident not in seen
            seen.add(ident)
            if ident in annotations:
                assert row["kind"] == "삭제" and row["method"] == "미판정"
                row.update(method="직접 검토", decision="정당한 오탐 제거",
                           reason=annotations.pop(ident))
            counts[row["kind"]] += 1
            print(json.dumps(row, ensure_ascii=False))
    assert not annotations and counts == {"삭제": 7318, "교체": 419}


if __name__ == "__main__":
    main()
