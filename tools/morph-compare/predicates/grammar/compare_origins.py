"""보존된 원장과 같은 원문에서 두 CLI의 JSON 전체를 대조한다."""
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from freeze import read, sha

before, after, root, out = map(Path, sys.argv[1:])
out.mkdir()


def compare(job):
    source, query = job
    args = ["--raw", "--threads", "1", "--json", "--data-dir", root / "pred-data",
            "v:" + query, root / source / "hold.txt"]
    left, right = [subprocess.run([exe, *args], capture_output=True) for exe in (before, after)]
    assert left.returncode == right.returncode in (0, 1), (job, left.stderr, right.stderr)
    assert left.stdout == right.stdout and left.stderr == right.stderr, job
    hits = {}
    for line in right.stdout.splitlines():
        record = json.loads(line)
        for span in record["spans"]:
            key = str(record["line"]), str(span["token"]["start"])
            hits.setdefault(key, []).append(span)
    with (out / source / (query + ".jsonl")).open("xb") as stream:
        stream.write(right.stdout)
    return source, query, hits


ledger = list(read(root / "aligned-status.tsv"))
assert len(ledger) == len({(r["source"], r["key"]) for r in ledger}) == 6000
total = 0
with ThreadPoolExecutor(5) as pool, (out / "ledger.jsonl").open("x") as output:
    for source in ("written", "dictionary", "speech"):
        (out / source).mkdir()
        lines = (root / source / "hold.txt").read_text().split("\n")
        queries = [row["lemma"] for row in read(root / source / "queries.tsv")]
        assert len(set(queries)) == len(queries) == 1121
        rows = [r for r in ledger if r["source"] == source]
        assert len(rows) == 2000
        results = {}
        for _, query, hits in pool.map(compare, [(source, q) for q in queries]):
            total += sum(map(len, hits.values()))
            results[query] = hits
        for row in rows:
            assert sha(lines[int(row["line"]) - 1]) == row["hash"]
            spans = results[row["query"]].get((row["line"], row["a"]), [])
            assert any(s["token"]["end"] == int(row["b"]) for s in spans) == (row["retained"] == "1")
            print(json.dumps(dict(row, current=spans), ensure_ascii=False), file=output)
        print(source, total, flush=True)
assert total == 132517
