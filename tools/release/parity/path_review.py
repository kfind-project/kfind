"""출처별 분석과 사전 원천을 기준으로 직접 판독의 누락을 찾는다."""

import argparse
from collections import Counter
import json
from pathlib import Path
from xml.etree import ElementTree

from location_review import check, digest, index, rows


def paths(references):
    """기존 분석 구분을 보존하고 같은 규칙의 반복 출처도 순서로 구분한다."""
    for ref in references:
        group = digest([ref["location"], ref["hits"], ref["rejected"]])
        if not ref["hits"]:
            yield group, digest([group, ref["mode"], "missing", ref["answer"]])
        for i, (_, hit) in enumerate(ref["hits"]):
            for j, alternative in enumerate(hit[4]):
                for k, atom in enumerate(alternative):
                    for n, origin in enumerate(atom):
                        yield group, digest([group, ref["mode"], i, j, k, n, origin])


def sense_rows(xml):
    entry = ElementTree.fromstring(xml)
    for node in entry.iter():
        if node.tag == "Sense":
            examples = node.findall("SenseExample")
            yield node.get("val"), node.find("feat[@att='definition']"), examples
        elif node.tag in ("sense_info", "senseInfo"):
            code = node.findtext("sense_code") or node.findtext("sense_no")
            yield code, node.find("definition"), node.findall(".//example")


def units(entries):
    """사전 판본, 원천 ID, 순서와 내용을 함께 고정한다."""
    for entry in entries:
        parent = digest([entry["id"], entry["word"], entry["xml"]])
        yield "entry", parent
        for i, (sense, definition, examples) in enumerate(sense_rows(entry["xml"])):
            content = None if definition is None else ElementTree.tostring(definition, "unicode")
            key = digest([parent, i, sense, content])
            yield "sense", key
            for j, example in enumerate(examples):
                yield "example", digest([key, j, ElementTree.tostring(example, "unicode")])


def inventory(root, decisions, entries):
    locations = list(rows(root / "locations.jsonl"))
    refs = index(rows(root / "references.jsonl"))
    check(locations, refs.values(), rows(decisions), root)
    owners = {}
    groups = set()
    for loc in locations:
        for key in loc["refs"]:
            ref = dict(refs[key], location=loc["id"])
            pairs = list(paths([ref]))
            if not pairs:
                raise ValueError(f"출처 없는 적중 {key}")
            for group, path in pairs:
                groups.add(group)
                owners[path] = (group, loc["id"])
    evidence = {}
    for kind, key in units(entries):
        if key in evidence:
            raise ValueError(f"사전 원천 중복 {key}")
        evidence[key] = kind
    if not evidence:
        raise ValueError("빈 사전 원천")
    return owners, evidence, len(groups)


def audit(owners, evidence, reviews):
    pending = owners.keys() | evidence.keys()
    completed = 0
    for record in reviews:
        key = record["id"]
        if key not in pending:
            raise ValueError(f"미연결 또는 중복 판독 {key}")
        if not record["reason"].strip():
            raise ValueError(f"판정 사유 누락 {key}")
        if key in owners:
            if (record["group"], record["location"]) != owners[key]:
                raise ValueError(f"경로 연결 오류 {key}")
            checks = record["checks"]
            if len(checks) != 4 or any(type(c) is not bool for c in checks):
                raise ValueError(f"네 조건 판정 누락 {key}")
            if record["status"] != ("accept" if all(checks) else "reject"):
                raise ValueError(f"판정 모순 {key}")
            if not record["evidence"] or not set(record["evidence"]) <= evidence.keys():
                raise ValueError(f"근거 연결 오류 {key}")
        elif record["status"] not in ("support", "against", "unrelated"):
            raise ValueError(f"사전 관련성 누락 {key}")
        pending.remove(key)
        completed += 1
    counts = Counter(evidence.get(key, "path") for key in pending)
    return dict(reviewed=completed, pending=dict(counts), next=min(pending, default=None))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("root", "decisions", "entries", "reviews"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    owners, evidence, groups = inventory(args.root, args.decisions, rows(args.entries))
    report = audit(owners, evidence, rows(args.reviews))
    print(json.dumps(dict(report, groups=groups, paths=len(owners)), sort_keys=True))
    if report["pending"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
