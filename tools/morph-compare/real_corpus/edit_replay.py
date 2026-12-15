"""고정 검색에서 찾은 행에 기계적 치환을 적용하고 전체 사본을 검사한다."""

import argparse
import hashlib
import json
from pathlib import Path

from operations import operations, prepare_trial, validate
from task_search import load_json, load_jsonl, prepare_sources

EDITS = {
    "D1": ("설치해주세요", "설치해 주세요"),
    "D2": ("재시작해주세요", "재시작해 주세요"),
    "D3": ("실행하지 마세요", "실행하지 마십시오"),
    "D4": ("운영체제를  필요로", "운영체제를 필요로"),
    "D5": ("확인해보자", "확인한다"),
    "D6": ("## 업그레이드", "## CRI 업그레이드"),
    "D7": ("## 리소스 제약 예시", "## 리소스 제약 예제"),
    "M1": ("런타임", "runtime"),
    "M2": ("컨테이너", "container"),
    "M3": ("쿠버네티스", "Kubernetes"),
    "M4": ("파드", "Pod"),
    "M5": ("클러스터", "cluster"),
    "M6": ("노드", "node"),
}


def edit(path, lines, old, new):
    data = path.read_bytes().splitlines(keepends=True)
    for number in lines:
        data[number - 1] = data[number - 1].replace(old, new)
    path.write_bytes(b"".join(data))


def compare(root, files, pattern, old, new):
    paths = {p.relative_to(root) for p in root.rglob("*") if p.is_file()}
    report = []
    for name in sorted(paths | files.keys()):
        source = files.get(name)
        expected = source
        if source is not None and name.match(pattern):
            expected = new.join(source.split(old))
        actual = (root / name).read_bytes() if name in paths else None
        hashes = [hashlib.sha256(b).hexdigest() if b is not None else None
                  for b in (source, expected, actual)]
        difference = None
        if actual != expected:
            a, b = actual or b"", expected or b""
            difference = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y),
                              min(len(a), len(b)))
        report.append(dict(path=str(name), hashes=hashes, difference=difference,
                           extra_lf=expected is not None and actual == expected + b"\n"))
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operations", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("--inspect", action="store_true")
    args = parser.parse_args()
    fixture = Path(__file__).parent
    cache = Path("target/task-search/sources").resolve()
    paths, _ = prepare_sources(load_json(fixture / "sources.json"),
                               load_jsonl(fixture / "cases.jsonl"), cache)
    cases = list(operations(fixture / "operations.tsv", paths, cache))
    data = load_json(args.operations)
    offset = data.get("warmups", 0)
    trials = data["rounds"][offset] if "rounds" in data else data["trials"]
    validate(trials, cases, bool(offset % 2))
    failures = 0
    for trial in trials:
        task, arm = trial["id"], trial["arm"]
        if task not in EDITS:
            continue
        row, _, files = next(case for case in cases if case[0]["id"] == task)
        old, new = (s.encode() for s in EDITS[task])
        root = args.root / f"{task}-{arm}"
        if not args.inspect:
            prepare_trial(cases, task, root)
            matches = [m for e in trial["events"] for m in e["matches"]]
            for name in files:
                if name.match(row["file"]):
                    lines = {m["line"] for m in matches if Path(m["path"]) == name}
                    if lines:
                        edit(root / name, lines, old, new)
        report = compare(root, files, row["file"], old, new)
        success = all(r["difference"] is None for r in report)
        if not any(r["hashes"][0] != r["hashes"][1] for r in report):
            raise ValueError(task)
        failures += not success
        print(json.dumps(dict(task=task, arm=arm, success=success, files=report)))
    if failures:
        raise SystemExit(f"{failures}개 사본 불일치")


if __name__ == "__main__":
    main()
