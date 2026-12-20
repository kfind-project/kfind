"""Smart 원장의 질의별 판정과 허용한 경로 변경을 대조한다."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re

from residual import resources
from residual_history import paths

START = {
    "queries": "8b389b8dea03450e5ab0cce8fcbb67a9d4c4f5b899c3a6d74c511f05740faf16",
    "documents": "13f3da114fb5f9e5e64b75476d1dcdcdd1e4042dd9242156b38b8ecea63e712a",
    "hits": "57ea69ed5ec1c666cc447e9dc33ce63e0a337a216abd740a00bdb9b11a871215",
    "routes": "85f9109aa7229522024e955664365331c84763819f31014575e6184f6cf0d3e5",
}
LABELS = {"정상 본품사", "허용 동형", "구조 오귀속", "표기 문제", "근거 부족"}
LEMMAS = {"사전 원형 확인", "강제 추론만 성립", "원천 오등록", "미확인"}
ORIGINAL = {
    "lexicon.bin": "29e1084bae44b933d5a84a41287231aaf6b2abe929554a552e4cabaeddcbad5c",
    "morphology-component-compact.kfc": "fafa16894f8b7fa259c44ceb16080f6ce7349cd988a57f6db83174b90930597f",
    "predicates.enriched.tsv": "c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03",
    "krdict.kfpf": "3416d1f17761dc0d8a5c8215dc0890257553b73abcefbd5af3959173f13b4e83",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def signature(routes):
    return digest(json.dumps(routes, ensure_ascii=False).encode()) if routes else "-"


def snapshot(directory):
    return {(s, i, a, b, mode): routes
            for mode, entries in zip(("auto", "forced"), paths(directory), strict=True)
            for (s, i, a, b), routes in entries.items()}


def boundaries(documents, key):
    _, i, a, b, _ = key
    if not 0 <= i < len(documents) or documents[i]["index"] != i:
        raise ValueError(f"문서 {key}")
    text = documents[i]["text"].encode()
    if not 0 <= a < b <= len(text):
        raise ValueError(f"범위 {key}")
    left = re.search(r"\w*$", text[:a].decode()).group()
    right = re.match(r"\w*", text[b:].decode()).group()
    return left, text[a:b].decode(), right


def decisions(rows, before, after):
    result = {}
    changed = {k for k in before.keys() | after.keys() if before.get(k) != after.get(k)}
    for row in rows:
        key = (row["원천"], int(row["문서"]), int(row["시작"]), int(row["끝"]), row["방식"])
        if key in result or key not in before and key not in after:
            raise ValueError(f"중복 또는 미관측 {key}")
        if row["판정"] not in LABELS or row["원형"] not in LEMMAS:
            raise ValueError(f"판정 또는 원형 {key}")
        if any(not row[field].strip() for field in ("근거", "경계", "출처")):
            raise ValueError(f"근거 누락 {key}")
        if (row["이전"], row["현재"]) != (signature(before.get(key)), signature(after.get(key))):
            raise ValueError(f"출처 또는 범위 불일치 {key}")
        if key in changed and not row["변경 근거"].strip():
            raise ValueError(f"변경 근거 누락 {key}")
        changed.discard(key)
        result[key] = row
    if changed:
        raise ValueError(f"미승인 차이 {len(changed)}건 {min(changed)}")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("resources", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--reviews", type=Path)
    args = parser.parse_args()
    for name, checksum in START.items():
        file = name + ".jsonl"
        if digest((args.baseline / file).read_bytes()) != checksum:
            raise ValueError(f"기준 SHA-256 {file}")
        if name in ("queries", "documents") and digest((args.candidate / file).read_bytes()) != checksum:
            raise ValueError(f"입력 SHA-256 {file}")
    documents = list(map(json.loads, (args.baseline / "documents.jsonl").read_bytes().splitlines()))
    queries = {}
    for s, word, pos in map(json.loads, (args.baseline / "queries.jsonl").read_bytes().splitlines()):
        queries[s, "auto"] = word
        queries[s, "forced"] = {"VA": "adj:", "VV": "v:"}[pos] + word
    before = snapshot(args.baseline)
    after = snapshot(args.candidate)
    if args.reviews:
        with args.reviews.open(encoding="utf8") as source:
            reviewed = decisions(csv.DictReader(source, delimiter="\t"), before, after)
    else:
        reviewed = decisions([], before, after)
    manifest = args.candidate / "resources.json"
    current = json.loads(manifest.read_bytes()) if manifest.exists() else ORIGINAL
    if current != resources(args.resources):
        raise ValueError("재생 사전 SHA-256 불일치")
    counts = Counter()
    with args.output.open("x", encoding="utf8") as output:
        for key in sorted(before.keys() | after.keys()):
            s, i, a, b, mode = key
            document = documents[i]
            decision = reviewed.get(key)
            label = decision["판정"] if decision else "미검토"
            counts[mode, label] += 1
            row = dict(source=s, document=i, ids=document["ids"], sha256=digest(document["text"].encode()),
                       span=[a, b], boundary=boundaries(documents, key), mode=mode,
                       query=queries[s, mode], search="Smart", resources=[ORIGINAL, current],
                       before=before.get(key), after=after.get(key), label=label, review=decision)
            print(json.dumps(row, ensure_ascii=False), file=output)
    for key, count in sorted(counts.items()):
        print(*key, count, sep="\t")


if __name__ == "__main__":
    main()
