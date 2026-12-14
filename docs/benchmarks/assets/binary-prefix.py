"""Run from the repository root on macOS with two release binaries and two npm CLIs."""

import hashlib
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import threading
import time


def fixtures(root):
    line = b"a" * 1023 + b"\n"
    first = b"needle\n" + line[7:]
    png = Path("site/public/icon-256.png").read_bytes()
    font = b"wOF2OTTO" + bytes(1016)
    wasm = b"\0asm\1\0\0\0" + bytes(1016)
    for name, group in [
        ("small", [line]),
        ("mix", [line, png]),
        ("web", [line, png, font, png, font]),
        ("build", [line, wasm, wasm, wasm]),
        ("binary", [png, font]),
    ]:
        directory = root / name
        directory.mkdir(exist_ok=True)
        count = 2000 if name == "binary" else 1000
        digest = hashlib.sha256()
        for i in range(count):
            data = first if i == 0 and name != "binary" else group[i % len(group)]
            (directory / str(i)).write_bytes(data)
            digest.update(data)
        yield name, directory, count, digest
    for size in (100, 1024):
        path = root / str(size)
        digest = hashlib.sha256()
        with path.open("wb") as output:
            for i in range(size):
                block = (line if i else first) + line * 1023
                output.write(block)
                digest.update(block)
        yield str(size), path, 1, digest
    for name, data in [("short", b"needle\n"), ("stream", first + line * 8191)]:
        yield name, data, 0, hashlib.sha256(data)


def feed(pipe, data):
    with pipe:
        for at in range(0, len(data), 65536):
            pipe.write(data[at:at+65536])
            pipe.flush()
            if len(data) > 65536:
                time.sleep(0.001)


def run(command, source, counters):
    stdin = isinstance(source, bytes)
    args = [*command, "--encoding", "utf-8", "--literal", "needle", "-" if stdin else source]
    with tempfile.TemporaryFile() as errors:
        start = time.monotonic_ns()
        child = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=errors,
                                 stdin=subprocess.PIPE if stdin else subprocess.DEVNULL)
        if stdin:
            writer = threading.Thread(target=feed, args=(child.stdin, source))
            writer.start()
        head = child.stdout.read(1)
        first = (time.monotonic_ns() - start) / 1e6 if head else 0
        output = head + child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        elapsed = (time.monotonic_ns() - start) / 1e6
        if stdin:
            writer.join()
        if counters:
            errors.seek(0)
            events = errors.read().splitlines()
            print("counts", *(events.count(tag) for tag in [b"OPEN", b"DECODE", b"MATCH", b"VERIFY"]),
                  sum(int(row[6:]) for row in events if row.startswith(b"PROBE ")))
        cpu = (usage.ru_utime + usage.ru_stime) * 1000
        return (elapsed, first, usage.ru_maxrss / 1048576, cpu), child.returncode, sorted(output.splitlines())


base, new, npm_base, npm_new = sys.argv[1:5]
counters = "--counts" in sys.argv
mixed = "--npm-mix" in sys.argv
root = Path("target/binary-workloads")
root.mkdir(exist_ok=True)
for name, source, count, digest in fixtures(root):
    if mixed and name != "mix":
        continue
    print(name, digest.hexdigest(), flush=True)
    for runtime, commands in [("native", [[base], [new]]), ("npm", [["node", npm_base], ["node", npm_new]])]:
        if mixed and runtime != "npm":
            continue
        rows = [[], []]
        expected = None
        for i in range(1 if counters else 22 if mixed else 6):
            for j in (i % 2, 1 - i % 2):
                metrics, code, output = run(commands[j], source, counters)
                if expected is None:
                    expected = output
                assert output == expected and len(output) == int(name != "binary"), (name, output)
                assert code == (2 if not j and name in {"binary", "mix", "web"} else int(name == "binary")), (name, code)
                if i:
                    rows[j].append(metrics)
        if not counters:
            for j, samples in enumerate(rows):
                medians = list(map(statistics.median, zip(*samples)))
                print(runtime, j, *(round(x, 2) for x in medians), round(count * 1000 / medians[0]),
                      [round(row[0], 2) for row in samples], flush=True)
    if mixed:
        break
