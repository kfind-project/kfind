"""macOS에서 릴리스 소비자별 독립 프로세스의 시간과 메모리를 측정한다."""

import sys, time, resource, json, hashlib, statistics, subprocess
from pathlib import Path

clock = time.perf_counter_ns
sample = "길을 걸었다."
dense = (sample.encode() + b" " * (256 - len(sample.encode()))) * 4096
if len(sys.argv) > 1:
    t = clock()
    import kfind.api as api

    a = clock()
    with api.Engine() as engine:
        b = clock()
        with engine.compile("v:걷다") as m:
            c = clock()
            assert m.search(sample).matches
            d = clock()
            for _ in range(10000):
                m.search(sample)
            e = clock()
            timings = dict(
                import_ms=a - t, engine=b - a, compile=c - b, first=d - c, repeat=e - d
            )
            for details in (False, True):
                s = dense.decode()
                t = clock()
                buf = m._invoke(
                    api._search, *api._encode(s), *api._json(details=details)
                )
                u = clock()
                value = api._read(buf)
                v = clock()
                hits = api.Result(s, value, dense)
                w = clock()
                assert len(hits.matches) == 4096
                timings.update(
                    {
                        f"native_{details}": u - t,
                        f"json_{details}": v - u,
                        f"coordinates_{details}": w - v,
                    }
                )
    print(json.dumps({k: v / 1e6 for k, v in timings.items()}))
else:
    print(
        hashlib.sha256(dense).hexdigest(), hashlib.sha256(sample.encode()).hexdigest()
    )
    path = Path("target/sdk/share/kfind").resolve()
    for name, args in {
        "rust": ["target/release/examples/reference", str(path), "10000"],
        "c": ["target/c11", json.dumps({"data_dir": str(path)}), "10000"],
        "cli": ["target/release/kfind", "--data-dir", str(path), "v:걷다"],
        "python": [sys.executable, __file__, "child"],
    }.items():
        runs = []
        for _ in range(6):
            t = clock()
            p = subprocess.run(
                ["/usr/bin/time", "-l", *args],
                input=sample.encode(),
                capture_output=True,
                check=True,
            )
            elapsed = (clock() - t) / 1e6
            rss = next(
                int(line.split()[0])
                for line in p.stderr.splitlines()
                if b"maximum resident" in line
            )
            runs.append(
                dict(
                    total=elapsed,
                    rss=rss / 1048576,
                    **(json.loads(p.stdout) if name == "python" else {}),
                )
            )
        for key in runs[0]:
            values = [r[key] for r in runs[1:]]
            print(
                name,
                key,
                *(
                    round(f(values), 4)
                    for f in (statistics.median, min, max, statistics.pvariance)
                ),
            )
