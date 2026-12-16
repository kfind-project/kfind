"""단순 삭제를 원문과 대조하고 출처와 경계별 직접 검수 표본을 고정한다."""
from collections import defaultdict
from pathlib import Path

from freeze import read, sha, write
from restore import ROOT, OUT


def recover(name, folder, source, total):
    groups = defaultdict(list)
    for r in read(ROOT / f"{name}-audit.tsv"):
        if r["action"] == "drop" and r["pair"] == "-":
            groups[int(r["line"])].append(r)
    assert sum(map(len, groups.values())) == total
    if source == "test":
        locations = (r for r in read(folder / "locations.tsv") if r["split"] == source)
    else:
        locations = read(folder / "positions.tsv")
    with (folder / f"{source}.txt").open() as stream:
        for i, (line, loc) in enumerate(zip(stream, locations, strict=True), 1):
            if i not in groups:
                continue
            text = line.rstrip("\n")
            data = text.encode()
            for r in groups.pop(i):
                assert sha(text) == loc["hash"] == r["hash"]
                a, b = int(r["a"]), int(r["b"])
                assert data[a:b].decode() == r["word"]
                yield (loc["doc"], loc["part"], r["query"], a, b, "smart", r["hash"],
                       r["old"], r["group"], r["status0"], r["status1"], text)
    assert not groups


def sample():
    strata = defaultdict(list)
    seen = set()
    for name, folder, source, count in (
        ("boundary10-main", Path("target/precision"), "test", 80006),
        ("boundary10", Path("target/grammar/fresh"), "hold", 1340),
    ):
        for row in recover(name, folder, source, count):
            key = row[:6]
            assert key not in seen, key
            seen.add(key)
            strata[row[0].split("/")[0], row[8], row[7]].append(row)
    for key, rows in sorted(strata.items()):
        n = len(rows)
        size = min(n, max(10, (n * 2000 + len(seen) - 1) // len(seen)))
        rows.sort(key=lambda r: sha("loss-cb5f/" + "/".join(map(str, r[:6]))))
        for i, row in enumerate(rows):
            yield *row[:-1], n, size, int(i < size), row[-1]


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    write(OUT / "loss.tsv", "doc part query a b mode hash path group before after N n sample text",
          sample())
