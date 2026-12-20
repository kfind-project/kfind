"""자동 문자열 전용 질의의 Precise 컴파일 거절 시간만 잰다."""
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def measure(before, after, resources, output):
    with Path("data/rules/auto-predicate-reviews.tsv").open() as f:
        words = [r["표제어"] for r in csv.DictReader(f, delimiter="\t") if r["표제어"] != "와다"]
    if len(set(words)) != 43 or len(words) != 43:
        raise ValueError(words)
    data = b"".join(json.dumps(dict(query=q)).encode() + b"\n" for q in words for _ in range(10))
    digest = hashlib.sha256(data).hexdigest()
    node = Path(__file__).with_name("predicate_node.cjs")
    order = [before, after]
    with output.open("x") as f:
        for runtime in ["rust", "node"]:
            for i in range(22):
                for version in order:
                    cmd = ([version + "-reject-cost"] if runtime == "rust"
                           else ["node", node, version + "-core"])
                    n, ns = subprocess.check_output([*cmd, resources, "reject"], input=data).split()
                    if int(n) != 430:
                        raise ValueError(n)
                    print(json.dumps([runtime, version, i, int(n), int(ns), digest]), file=f)
                order.reverse()


if __name__ == "__main__":
    measure(*sys.argv[1:4], Path(sys.argv[4]))
