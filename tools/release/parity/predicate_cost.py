"""두 release 결과의 순서를 교대해 실행한다. 0회는 예열이다."""
import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path


def run(program, resources, src, node):
    cmd = ["node", str(Path(__file__).with_name("predicate_node.cjs")), program] if node else [program]
    timing = ["-l"] if sys.platform == "darwin" else ["-f", "%M maximum resident"]
    result = subprocess.run(["/usr/bin/time", *timing, *cmd, resources],
                            input=src, capture_output=True)
    if result.returncode:
        sys.stderr.buffer.write(result.stderr)
        result.check_returncode()
    rss = int(re.search(rb"(\d+) +maximum resident", result.stderr)[1])
    if sys.platform != "darwin":
        rss *= 1024
    for line in result.stdout.splitlines():
        if node:
            record = json.loads(line)
        else:
            precise, mode, total, ns, p50, p95 = line.split()
            record = dict(precise=json.loads(precise), mode=mode.decode(),
                          total=int(total), ns=int(ns), p50=int(p50), p95=int(p95))
        yield dict(record, rss=rss)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--before", nargs=2, required=True, metavar=("PROGRAM", "RESOURCES"))
    parser.add_argument("--after", nargs=2, required=True, metavar=("PROGRAM", "RESOURCES"))
    parser.add_argument("--node", action="store_true")
    args = parser.parse_args()
    src = args.input.read_bytes()
    digest = hashlib.sha256(src).hexdigest()
    versions = [("before", args.before), ("after", args.after)]
    expected = {}
    with args.output.open("x", encoding="utf-8") as out:
        for i in range(22):
            for version, command in versions:
                for record in run(*command, src, args.node):
                    key = version, record["precise"], record["mode"]
                    identity = record["total"], record.get("sha256")
                    if expected.setdefault(key, identity) != identity:
                        raise ValueError(f"반환 불일치 {key} {i}")
                    print(json.dumps(dict(record, version=version, run=i, input=digest)),
                          file=out, flush=True)
            versions.reverse()


if __name__ == "__main__":
    main()
