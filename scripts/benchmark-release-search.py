"""안정판·혼합 수정 전·감사본·직전 main·후보의 동일 입력을 교대로 실행한다."""

import argparse
import hashlib
import json
import mmap
import os
from pathlib import Path
import subprocess
import tempfile
import time
import unicodedata


def measure(args, name, source, query, flags, keys, file_input=False, rounds=21):
    with tempfile.NamedTemporaryFile() as stream:
        stream.write(source)
        stream.flush()
        options = ["--data-dir", args.data, "--threads", "1", *flags, query]
        if file_input:
            options.append(stream.name)
        print(json.dumps(dict(case=name, sha=hashlib.sha256(source).hexdigest(), size=len(source))))
        hashes = {}
        for i in range(rounds + 1):
            for key in keys if i % 2 else keys[::-1]:
                stream.seek(0)
                start = time.perf_counter_ns()
                with subprocess.Popen(
                    [getattr(args, key), *options], stdin=stream, stdout=subprocess.PIPE, bufsize=0
                ) as proc:
                    head = proc.stdout.read(1)
                    first = time.perf_counter_ns() - start if head else None
                    digest = hashlib.sha256(head)
                    size = len(head)
                    while chunk := proc.stdout.read(65536):
                        digest.update(chunk)
                        size += len(chunk)
                    _, status, usage = os.wait4(proc.pid, 0)
                    elapsed = time.perf_counter_ns() - start
                    proc.returncode = os.waitstatus_to_exitcode(status)
                    if proc.returncode not in (0, 1):
                        raise subprocess.CalledProcessError(proc.returncode, proc.args)
                value = digest.hexdigest()
                assert hashes.setdefault(key, value) == value
                print(json.dumps(dict(case=name, k=key, i=i, ns=elapsed, first=first,
                                      rss=usage.ru_maxrss, bytes=size, out=value, code=proc.returncode)),
                      flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("corpus", "data", "R", "M", "B", "C", "F"):
        parser.add_argument(field, type=Path)
    parser.add_argument("--repeat-normalization", action="store_true")
    args = parser.parse_args()
    sentence = "길을 걸었다."
    for name, text in [("nfd", unicodedata.normalize("NFD", sentence)), ("mixed", "길을 걸었다.")]:
        measure(args, name, ((text + "\n") * 1000).encode(), "v:걷다", ["--raw", "--count"],
                "RCF" if args.repeat_normalization else "RMBCF")
    if args.repeat_normalization:
        return
    lines = args.corpus.read_text(encoding="utf-8").splitlines()
    natural = "".join(x[9:] + "\n" for x in lines if x.startswith("# text = ")).encode()
    assert natural
    for name, text, query, option in [
        ("nfc", sentence, "v:걷다", "--count"),
        ("same-compound", "꿰입었다 꿰찔렀다 꿰입었 꿰찔렀", "v:꿰다", "--count"),
        ("mixed-added", "뜯으니", "v:뜯다", "--count"),
        ("natural", "", "v:가다", "--json"),
        ("literal", sentence, "걸었다", "--literal"),
        ("ascii", "simple streaming API test", "API", "--literal"),
    ]:
        compound = name == "same-compound"
        source = natural if name == "natural" else ((text + "\n") * (1500 if compound else 1000)).encode()
        measure(args, name, source, query, ["--raw", option], "MCF" if compound else "RMBCF")
    for size in (100, 1024):
        with tempfile.TemporaryFile() as stream:
            total = size * 1048576
            for _ in range(total // len(natural)):
                stream.write(natural)
            remaining = total - stream.tell()
            if remaining:
                stream.write(b" " * (remaining - 1) + b"\n")
            with mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as source:
                for scope, file_input, query in [
                    ("--raw", True, "XYZMISS"), ("--text", False, "XYZMISS"), ("", False, "대한민국")
                ]:
                    measure(args, str(size) + scope, source, query, [*scope.split(), "--literal"],
                            "RBCF", file_input, 5 if size == 1024 else 21)


if __name__ == "__main__":
    main()
