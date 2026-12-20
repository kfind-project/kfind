"""장문 원본 해시 확인 후 한도와 부분 반환을 비교한다."""
import csv
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from collections import Counter


def compare(root, resources, programs):
    path = root / "precision/test.txt"
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != (
            "e443add76e9fc84ab1baccd3069a00453191e0fe3b40a23253de8d2c99acc0bd"
        ):
            raise ValueError("시험 원문 해시 불일치")
    with path.open() as f:
        documents = [(i, t.rstrip("\n")) for i, t in enumerate(f, 1)
                     if len(t) > 64 and re.search(r"\S{65}", t)]
    with Path("tools/morph-compare/predicates/grammar/partial-impact.tsv").open() as f:
        queries = [r["query"] for r in csv.DictReader(f, delimiter="\t")]
    if (len(documents), len(set(queries))) != (280, 118):
        raise ValueError("장문 원장 불일치")
    data = b"".join(json.dumps(dict(index=[q, i], query="v:" + q, text=t)).encode() + b"\n"
                    for q in queries for i, t in documents)
    before = None
    for program in programs:
        result = subprocess.check_output([program, resources, "smart"], input=data)
        records = [json.loads(line)[:-1] for line in result.splitlines()]
        with (root / (program.name + "-long.jsonl")).open("xb") as f:
            f.write(result)
        limited = [(q, i) for (q, i), _, status, check, *_ in records
                   if (status, check) != ("complete", "complete")]
        print(program, len(records), len(set(q for q, _ in limited)), len(set(i for _, i in limited)),
              Counter((row[2], row[3]) for row in records), sum(len(row[6]) for row in records))
        if before is not None and before != records:
            raise ValueError("장문 결과 차이")
        before = records


if __name__ == "__main__":
    target, resources, *programs = map(Path, sys.argv[1:])
    compare(target, resources, programs)
