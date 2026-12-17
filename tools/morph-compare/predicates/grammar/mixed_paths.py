"""원장별 파일·표준입력 출력과 시작 위치의 프로그램별 생성 여부를 기록한다."""
import argparse
from ast import literal_eval
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from freeze import read
from locations import check, index, tokens


def trace(program, data, fixture):
    counts = Counter()
    for n, item in enumerate(read(fixture), 1):
        if item["expected"] == "[]" or item["norm"] == "NFD":
            continue
        query = "v:"+item["query"]
        lines = subprocess.check_output([program, data, query, item["input"], "0", "4096"],
                                        text=True).splitlines()
        check(n, "truncated=false", lines.pop())
        programs = {int(re.search(r"program=(\d+)", line)[1]): line for line in lines}
        check(n, len(lines), len(programs))
        if item["norm"] == "NFC":
            wanted = {i for i, s in programs.items() if "included=true" in s}
        else:
            missing = wanted - programs.keys()
            rejected = {i for i in wanted & programs.keys() if "generated=false" in programs[i]}
            counts[item["failed"], bool(programs), bool(missing), bool(rejected)] += 1
        print(json.dumps([n, query, lines], ensure_ascii=False))
    print(counts)


def outputs(binary, data, fixture):
    groups = defaultdict(list)
    for n, item in enumerate(read(fixture), 1):
        groups[item["query"]].append((n, item))
    total = 0
    with TemporaryDirectory() as directory:
        path = Path(directory)/"source.txt"
        for q, items in groups.items():
            texts = [row["input"] for _, row in items]
            body = ("\n".join(texts)+"\n").encode()
            path.write_bytes(body)
            selected = [r["input"] for _, r in items if r["expected"] != "[]"]
            for flags in ([], ["--count"], ["--json"], ["--json", "--morphology"]):
                previous = None
                for threads, file in [(1, False), (1, True), (4, True)]:
                    cmd = [binary, "--raw", "--threads", str(threads), "--data-dir", data,
                           *flags, "v:"+q]
                    if file:
                        cmd.append(path)
                    p = subprocess.run(cmd, input=None if file else body, capture_output=True)
                    check(cmd, int(not selected), p.returncode)
                    check(cmd, b"", p.stderr)
                    if "--json" in flags:
                        output = index(map(json.loads, p.stdout.splitlines()), texts)
                        for i, (n, row) in enumerate(items, 1):
                            check((n, q), literal_eval(row["expected"]), tokens(output.get(i, [[]])))
                    else:
                        output = p.stdout.decode().splitlines()
                        check(cmd, [str(len(selected))] if flags else selected, output)
                    if previous is not None:
                        check(cmd, previous, output)
                    previous = output
                    total += len(items)
    print(total)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("data")
    parser.add_argument("fixture", type=Path)
    parser.add_argument("--trace", action="store_true")
    args = parser.parse_args()
    (trace if args.trace else outputs)(args.binary, args.data, args.fixture)
