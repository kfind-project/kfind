"""어절 차이를 두 모드의 상세 근거가 같은 판정 단위로 묶는다."""
from collections import Counter, defaultdict
from hashlib import sha256
import json
import sys

from compare import pair_ranges, write


def span(item):
    return item["start"], item["end"]


def digest(record):
    return sha256(json.dumps(record, sort_keys=True).encode()).hexdigest()


def units(source, observations):
    raw = source["text"].encode()
    gold = set(map(tuple, source["spans"]))
    evidence = {}
    for precise, result in observations.items():
        progress = result["progress"]
        by_span = defaultdict(list)
        for hit in result["matches"]:
            a, b = span(hit)
            if not 0 <= a < b <= len(raw):
                raise ValueError((source["index"], a, b))
            raw[a:b].decode()
            for route in [hit, *hit.get("alternatives", [])]:
                for atom in route["atoms"]:
                    for part in ("core", "token"):
                        x, y = span(atom[part])
                        if not a <= x < y <= b:
                            raise ValueError((source["index"], part, x, y))
                        raw[x:y].decode()
            by_span[a, b].append(hit)
        pairs, missing, extra = pair_ranges(gold, set(by_span))
        for g, h in pairs + [(g, None) for g in missing] + [(None, h) for h in extra]:
            # 프로필 이름은 모드 복원용이다. 대안과 완료 상태는 판정 근거에 포함한다.
            record = dict(index=source["index"], id=source["id"], query=source["query"],
                          sha256=source["sha256"], gold=g, hit=h, paths=by_span.get(h, []),
                          status={k: v for k, v in progress.items() if k != "precisionProfile"})
            key = digest(record)
            entry = evidence.setdefault(key, dict(record, key=key, modes=[]))
            entry["modes"].append(dict(precise=precise, profile=progress.get("precisionProfile")))
    return evidence.values()


def generate(inputs, details, output):
    pending = {}
    for line in inputs:
        row = json.loads(line)
        if row["index"] in pending or sha256(row["text"].encode()).hexdigest() != row["sha256"]:
            raise ValueError(row["index"])
        pending[row["index"]] = row, {}
    counts = Counter()
    for line in details:
        event = json.loads(line)
        index, mode = event["index"], event["precise"]
        row, results = pending[index]
        if type(mode) is not bool or mode in results or any(
                row[k] != event[k] for k in ("sha256", "query")):
            raise ValueError((index, mode))
        results[mode] = event["result"]
        if len(results) == 2:
            for unit in units(row, results):
                counts[len(unit["modes"])] += 1
                write(output, unit)
            del pending[index]
    if pending:
        raise ValueError(("관측 누락", len(pending), next(iter(pending))))
    return counts


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf8") as src:
        print(generate(src, sys.stdin, sys.stdout), file=sys.stderr)
