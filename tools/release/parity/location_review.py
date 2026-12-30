"""자연문 위치 원장의 누락·중복·참조 충돌을 확인한다."""

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path


def digest(value):
    data = json.dumps(value, ensure_ascii=False, sort_keys=True).encode()
    return sha256(data).hexdigest()


def rows(path):
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            yield json.loads(line)


def index(records):
    result = {}
    for row in records:
        key = row["id"]
        if key in result:
            raise ValueError(f"중복 ID {key}")
        result[key] = row
    return result


def check(locations, references, decisions, observations=None):
    pending = index(references)
    notes = index(decisions)
    by_group = defaultdict(Counter)
    seen = set()
    by_path = defaultdict(lambda: defaultdict(list))
    linked = 0
    for location in locations:
        key = location["id"]
        if key in seen:
            raise ValueError(f"중복 위치 {key}")
        seen.add(key)
        if key != digest({k: v for k, v in location.items() if k != "id"}):
            raise ValueError(f"위치 해시 불일치 {key}")
        if not location["refs"]:
            raise ValueError(f"참조 없는 위치 {key}")
        a, b = location["start"], location["end"]
        text = location["text"].encode()
        if not 0 <= a < b <= len(text):
            raise ValueError(f"범위 오류 {key}")
        text[a:b].decode()
        note = notes.pop(key, None)
        if note is None:
            raise ValueError(f"미판독 {key}")
        if not all(note[field].strip() for field in ("status", "reason", "sources")):
            raise ValueError(f"근거 누락 {key}")
        by_group[location["group"]][note["status"]] += 1
        for ref_id in location["refs"]:
            ref = pending.pop(ref_id, None)
            if ref is None:
                raise ValueError(f"잘못된 참조 또는 중복 연결 {ref_id}")
            if (
                ref["span"] != [a, b]
                or ref["j"] != location["j"]
                or ref["mode"][0] != location["group"]
                or ref["kind"] != location["kind"]
                or ref["unit"] not in ("full", "core")
            ):
                raise ValueError(f"위치와 참조 불일치 {ref_id}")
            linked += 1
            if observations is not None:
                by_path[ref["path"]][ref["j"]].append((location, ref))
    if not seen or notes or pending:
        raise ValueError(f"위치 {len(seen)}, 남은 판독 {len(notes)}, 남은 참조 {len(pending)}")
    if by_path:
        check_answers(observations, by_path)
    return dict(locations=len(seen), references=linked, groups=by_group)


def check_answers(root, by_path):
    for path in root.glob("*/*/*/*/result.jsonl"):
        rel = path.relative_to(root)
        wanted = by_path.pop(str(rel), None)
        if not wanted:
            continue
        for j, source, answers in rows(path):
            for loc, ref in wanted.pop(j, []):
                _, tagged, mode, precise = ref["mode"]
                if (tagged, mode) != rel.parts[1:3] or precise not in (0, 1):
                    raise ValueError(f"모드 불일치 {ref['id']}")
                answer = answers[precise]
                actual = digest([
                    source["text"], source["query"], ref["mode"], ref["unit"],
                    ref["kind"], *ref["span"], ref["hits"], answer, source["gold"],
                ])
                if (
                    loc["text"] != source["text"]
                    or loc["query"] != source["query"].split(":")[-1]
                    or loc["expected"] != source["gold"]
                    or digest(answer) != ref["answer"]
                    or actual != ref["id"]
                ):
                    raise ValueError(f"원문 또는 상세 응답 불일치 {ref['id']}")
        if wanted:
            raise ValueError(f"입력 행 누락 {rel}")
    if by_path:
        raise ValueError(f"응답 파일 누락 {next(iter(by_path))}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observations", type=Path)
    parser.add_argument("decisions", type=Path)
    args = parser.parse_args()
    report = check(
        rows(args.observations / "locations.jsonl"),
        rows(args.observations / "references.jsonl"),
        rows(args.decisions),
        args.observations,
    )
    print(json.dumps(report, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
