"""macOS에서 동일 입력으로 두 CLI의 출력과 새 프로세스 비용을 비교한다."""

import hashlib
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter


BROAD = ["--embedded", "--broad"]
HIT = "과일은 없다.\n목록에 없는 과일을 추가한다.\n"
MISS = "오늘 과일을 주문했다.\n"
AUX = "봐줬다.\n"
ENV = {k: v for k, v in os.environ.items() if not k.startswith("KFIND_")}


def measure(argv):
    start = perf_counter()
    with subprocess.Popen(argv, env=ENV, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as child:
        first = child.stdout.readline()
        latency = (perf_counter() - start) * 1000 if first else None
        output = first + child.stdout.read()
        error = child.stderr.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        elapsed = (perf_counter() - start) * 1000
    assert not error and child.returncode == int(not output), (argv, error)
    return output, [latency, elapsed, (usage.ru_utime + usage.ru_stime) * 1000,
                    usage.ru_maxrss / 1048576]


def cases(root, data):
    empty = root / "empty"
    empty.mkdir()
    yield "hit", HIT, BROAD, "없다", data
    yield "miss", MISS, BROAD, "없다", data
    yield "empty", HIT, BROAD, "없다", empty
    yield "empty-miss", MISS, BROAD, "없다", empty
    yield "minimal", HIT, ["--resource-profile", "minimal", "--broad"], "없다", data
    yield "smart", HIT, [], "없다", data
    yield "standard", HIT, ["--resource-profile", "standard"], "없다", data
    yield "full", HIT, ["--resource-profile", "full"], "없다", data
    yield "standard-aux", AUX * 128, ["--resource-profile", "standard", "--broad"], "보다", data
    yield "literal", HIT, ["--literal"], "없다", data
    yield "required", "친구이다.\n", ["--embedded"], "이다", data
    yield "aux", AUX, BROAD, "보다", data
    yield "aux-empty", AUX, BROAD, "보다", empty
    yield "dense", "없는 과일은 없다. " * 128, BROAD, "없다", data
    yield "aux-dense", AUX * 128, BROAD, "보다", data
    cost = Path(__file__).parent.parent / "embedded-predicates/cost.txt"
    yield "cost", cost.read_text(), BROAD, "없다", data
    for size in [8192, 131072, 1048576]:
        yield str(size), ("x" * 63 + "\n") * (size // 64), BROAD, "없다", data
    for i in [0, 1024, 2048]:
        pad = "x" * 63 + "\n"
        yield f"aux-{i}", pad * i + AUX + pad * (2048 - i), BROAD, "보다", data
    files = root / "files"
    files.mkdir()
    for i in range(300):
        (files / f"{i}.txt").write_text(MISS)
    yield "files", files, BROAD, "없다", data


def compare(root, binaries, data):
    for name, source, flags, query, directory in cases(root, data):
        path = root / "sample.txt"
        if isinstance(source, str):
            path.write_text(source)
        else:
            path = source
        args = flags + ["--threads", "1", "--no-pager", "--json", "--data-dir",
                        directory, "--", query, path]
        samples = [[], []]
        expected = None
        for turn in range(13):
            for index in ([1, 0] if turn % 2 else [0, 1]):
                output, values = measure([binaries[index], *args])
                if expected is None:
                    expected = output
                assert output == expected, (name, turn, index)
                if turn:
                    samples[index].append(values)
        rows = [json.loads(line) for line in expected.splitlines()]
        if name in ("hit", "empty", "minimal", "smart", "standard"):
            assert [(r["line"], s["surface"]) for r in rows for s in r["spans"]] == [
                (1, "없다"), (2, "없는")]
        if name in ("aux", "aux-empty"):
            assert rows[0]["spans"][0]["token"] == {
                "start": 0, "end": 9 if name == "aux" else 3}
        if name in ("miss", "empty-miss", "files") or name.isdigit():
            assert not rows
        if name == "required":
            assert rows[0]["spans"][0]["surface"] == "이다"
        stats = [[[round(f(col), 3) for f in (median, min, max)] if col[0] is not None
                  else None for col in zip(*arm)] for arm in samples]
        print(json.dumps(dict(case=name, stats=stats, samples=samples,
                              sha256=hashlib.sha256(expected).hexdigest())), flush=True)


if __name__ == "__main__":
    if sys.platform != "darwin" or not __debug__:
        raise SystemExit("macOS에서 Python 최적화 옵션을 끄고 실행하세요.")
    with TemporaryDirectory() as tmp:
        compare(Path(tmp), sys.argv[1:3], Path(sys.argv[3]).resolve())
