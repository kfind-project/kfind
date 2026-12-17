"""기존 직접 검토 키를 제외하고 원문 위치와 전후 경로를 복원한다."""
from collections import Counter, defaultdict
import json
from pathlib import Path
import sys

from freeze import read, sha

root, ledger, output = map(Path, sys.argv[1:])
fields = "doc part hash line query start".split()


def key(source, row):
    return (source, *(row[k] for k in fields))


seen = {key(row["source"], row) for row in read(root / "aligned-outside.tsv")}
assert len(seen) == 3782
outside = []
priority = []
for source, size in [("written", 150), ("dictionary", 8), ("speech", 2103)]:
    directory = root / source
    lines = (directory / "hold.txt").read_text().split("\n")
    groups = defaultdict(list)
    for row in read(directory / "aligned-moves.tsv"):
        if row["sampled"] == "0" and key(source, row) not in seen:
            groups[row["query"]].append(row)
    assert sum(map(len, groups.values())) == size
    for query, rows in groups.items():
        paths = defaultdict(list)
        for stage in ("b1", "aligned"):
            for record in (directory / stage / (query + ".tsv")).read_text().splitlines():
                line, a, b, c, d, rule = record.split("\t")
                paths[stage, line, a].append([int(a), int(b), int(c), int(d), rule])
        for row in rows:
            text = lines[int(row["line"]) - 1]
            assert sha(text) == row["hash"] and text == row["text"], row
            for stage, field in [("b1", "before"), ("aligned", "after")]:
                values = paths[stage, row["line"], row["start"]]
                row[stage] = values
                assert (",".join(text.encode()[a:b].decode() for a,b,*_ in values) or "-") == row[field], row
            outside.append(dict(row, source=source, review="전후 대조", loss=None, recovery=None))
    for record in ledger.read_text().splitlines():
        row = json.loads(record)
        if row["source"] != source or row["query"] not in ("지다", "모다", "이르다") or row["status"] != "유보":
            continue
        text = lines[int(row["line"]) - 1]
        assert sha(text) == row["hash"] and row["evidence"]
        priority.append(dict(row, text=text))
assert not seen.intersection(key(r["source"], r) for r in outside)
assert len({key(r["source"], r) for r in outside}) == 2261
assert len(priority) == 321
assert Counter(r["query"] for r in priority) == {"지다":123,"모다":108,"이르다":90}
assert Counter(r["status"] for r in outside) == {"삭제":1935,"확장":326}
for row in outside:
    if row["status"] == "확장":
        assert row["after"].startswith(row["before"])
        row["suffix"] = row["after"][len(row["before"]):]
    else:
        assert row["after"] == "-"
    row["left"] = row["text"].encode()[:int(row["start"])].decode()
    row["right"] = row["text"].encode()[int(row["start"])+len(row["before"].encode()):].decode()
output.mkdir()
for name, records in [("outside", outside), ("priority", priority)]:
    print(name, Counter(r["query"] for r in records))
    with (output / (name + ".jsonl")).open("x") as stream:
        for row in records:
            print(json.dumps(row, ensure_ascii=False), file=stream)
