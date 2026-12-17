"""설치한 wheel의 전체 검색과 집계 경로를 같은 매처로 비교한다."""

import json
import statistics
import time

import kfind

with kfind.Engine() as engine, engine.compile("v:걷다") as matcher:
    for text in (
        "비가 왔다. " * 256,
        "걸었다. " + "비가 왔다. " * 255,
        "걸었다. " * 256,
    ):
        for limit in (None, 1):
            samples = [[], []]
            for iteration in range(22):
                for index in ((0, 1) if iteration % 2 else (1, 0)):
                    start = time.perf_counter_ns()
                    if index:
                        summary = (
                            matcher.count(text)
                            if limit is None
                            else matcher.is_match(text)
                        )
                    else:
                        result = matcher.search(text, limit=limit)
                    elapsed = time.perf_counter_ns() - start
                    if iteration:
                        samples[index].append(elapsed)
                assert summary.count == len(result.matches)
                assert summary.matched == bool(result.matches)
                assert summary.enumeration == result.progress["enumeration"]
                assert summary.verification == result.diagnostics["verification"]
            print(
                json.dumps(
                    dict(
                        bytes=len(text.encode()),
                        limit=limit,
                        count=summary.count,
                        median_ns=list(map(statistics.median, samples)),
                        samples_ns=samples,
                    )
                )
            )
