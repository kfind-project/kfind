"""Apply the self-review of the frozen risk inventory without reading observations."""
from collections import Counter
from copy import deepcopy
import json
import re

from audit import flags
from gold import documents, validate, WORK, DIGEST


def decision(doc, case, risks):
    if "image-metadata" in risks:
        return [], "이미지 URL 뒤의 따옴표 제목은 본문과 대체 텍스트 밖에 있다."
    if "allomorph" in risks:
        if "사업가 에르네스토" in doc["text"]:
            return [], "인명 앞의 사업가는 직업을 나타내는 파생 명사다. 사업의 주격형은 사업이다."
        if "영화과 학생" in doc["text"]:
            return [], "학생을 수식하는 학과명이다. 영화의 접속 조사형은 영화와다."
        raise ValueError("unreviewed allomorph")
    hits = deepcopy(case["gold"])
    if "markup-boundary" in risks:
        text = doc["text"].encode()
        for hit in hits:
            start, end = hit["span"]
            tail = text[end:].decode()
            boundary = re.match(r"(?:[*_]+|\]\([^)]+\))([는을를])(?!\w)", tail)
            if boundary:
                particle = end + len(tail[:boundary.start(1)].encode())
                stop = end + len(boundary[0].encode())
                hit["fragments"] = [[start, end], [particle, stop]]
                hit["span"][1] = stop
                hit["atoms"][-1]["token"][1] = stop
        if hits == case["gold"]:
            raise ValueError("unreviewed markup")
        return hits, "강조·링크의 표시 문자열에 붙은 보조사 또는 목적격 조사까지 어절에 포함한다."
    if risks != ["suffix-or-particle"]:
        raise ValueError(risks)
    return hits, "문맥에서 독립 명사 뒤의 주격 가 또는 접속·공동격 과로 읽을 수 있다."


def reviewed(docs, sheet):
    counts = Counter()
    for doc in docs:
        for case in doc["cases"]:
            risks = sorted(set(flags(doc, case)))
            if not risks:
                continue
            hits, reason = decision(doc, case, risks)
            counts["changed" if hits != case["gold"] else "kept"] += 1
            entry = dict(digest=DIGEST, document=doc["document"], version=doc["version"],
                         text=doc["text"], scope=doc["scope"], query=case["query"],
                         query_id=case["query_id"], risks=risks, automatic=case["gold"],
                         proposed=hits, reason=reason, review="self", independent="pending")
            print(json.dumps(entry, ensure_ascii=False), file=sheet)
            case.update(gold=hits, expected=bool(hits), reason=reason, review="reviewed")
        validate(doc)
        yield doc
    if counts != {"kept": 531, "changed": 10}:
        raise ValueError(counts)


if __name__ == "__main__":
    with (WORK / "natural-self-review.jsonl").open("w") as sheet:
        print(sum(1 for _ in reviewed(documents(), sheet)))
