"""동일한 기초사전 항목에서 두 빌드의 피·사동 관계 생성만 교대로 측정한다."""
import argparse
import importlib.util
import json
import statistics
import sys
from pathlib import Path
from time import perf_counter_ns

from python import nikl_import


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path, help="기준 작업 트리")
    parser.add_argument("krdict", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    path = args.baseline / "tools/nikl-lexicon/python/nikl_import.py"
    spec = importlib.util.spec_from_file_location("baseline_import", path)
    if spec is None or spec.loader is None:
        raise ValueError(path)
    baseline = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = baseline
    spec.loader.exec_module(baseline)
    entries = nikl_import.krdict_entries(args.krdict, None)
    results = {}
    times = {"baseline": [], "candidate": []}
    builds = (("baseline", baseline), ("candidate", nikl_import))
    for index in range(22):
        for name, module in builds if index % 2 == 0 else reversed(builds):
            start = perf_counter_ns()
            relations = module.krdict_related_voice_derivations(entries)
            elapsed = perf_counter_ns() - start
            if results.setdefault(name, relations) != relations:
                raise ValueError(f"{name} 회차별 생성 결과 불일치")
            if index:
                times[name].append(elapsed)
    with args.output.open("x", encoding="utf-8") as out:
        json.dump({"entries": len(entries), "ns": times, "results": results}, out,
                  ensure_ascii=False, sort_keys=True)
    print("항목", len(entries))
    for name, samples in times.items():
        print(name, "중앙값(ns)", statistics.median(samples),
              "관계", sum(map(len, results[name].values())))


if __name__ == "__main__":
    main()
