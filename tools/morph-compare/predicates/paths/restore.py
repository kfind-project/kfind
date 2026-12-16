"""보존된 원문과 반환에서 Smart 동사 재검토 키를 복원한다."""
from collections import Counter
from pathlib import Path

from freeze import SEED, read, sha, write

ROOT = Path("target/boundary")
HERE = Path(__file__).resolve().parent.parent / "boundary"
OUT = Path("target/path-review")


def index(file, column="key"):
    rows = {}
    for r in read(file):
        key = r[column]
        if key in rows:
            raise ValueError((file, key))
        rows[key] = r
    return rows


def reserve():
    folder = ROOT / "reserve"
    base, final, merged = (index(folder / f"{name}-sample.tsv")
                           for name in ("base", "final", "merged"))
    assert final == merged and len(base) == len(final) == 2000
    union = base | final
    blind = index(folder / "blind.tsv")
    assert len(union) == 2004 and blind.keys() == union.keys()
    labels = "".join((HERE / "reserve.txt").read_text().split())
    positions = list(read(folder / "positions.tsv"))
    lines = (folder / "hold.txt").read_text().splitlines()
    counts = Counter()
    for i, (k, label) in enumerate(zip(sorted(union, key=lambda x: sha("hide/" + x)),
                                       labels, strict=True), 1):
        r, hidden = union[k], blind[k]
        doc, part, q, a, b = (r[f] for f in ("doc", "part", "query", "a", "b"))
        assert k == sha(f"{SEED}{q}/{doc}/{part}/{a}/{b}")
        n = int(r["line"]) - 1
        assert positions[n] == dict(doc=doc, part=part, hash=sha(lines[n]))
        assert hidden["n"] == str(i) and hidden["q"] == q
        assert lines[n] == hidden["left"] + hidden["word"] + hidden["right"]
        assert len(hidden["left"].encode()) == int(a)
        assert lines[n].encode()[int(a):int(b)].decode() == hidden["word"]
        assert sha(lines[n]) == r["hash"]
        if k in final:
            counts[label] += 1
            if label in "XU":
                yield (doc, part, q, a, b, "smart", k, label, r["hash"], lines[n])
    assert counts == dict(V=1234, H=168, X=459, U=139), counts


def previous():
    cases = index(ROOT / "cases.tsv")
    second = index(ROOT / "second.tsv")
    ledger = index(ROOT / "merged-ledger.tsv")
    first = index(HERE / "blind.tsv")
    changes = index(HERE / "revisions.tsv", "order")
    assert len(first) == 568 and first.keys() == second.keys()
    assert changes.keys() <= {r["order"] for r in first.values()}
    start, end = (index(ROOT / f"{name}.tsv") for name in ("start", "merged"))
    counts, removed = Counter(), Counter()
    for k, row in first.items():
        c, s, record = cases[k], second[k], ledger[k]
        assert row["order"] == s["order"] and row["first"] == s["first"]
        label = changes.get(row["order"], {}).get("decision", row["first"])
        span = c["a"] + "-" + c["b"]
        line = c["left"] + c["word"] + c["right"]
        assert sha(line) == s["hash"] == c["hash"]
        assert (c["q"], c["location"], span, label) == (
            s["query"], s["location"], s["span"], record["reviewed"])
        assert span in start[k]["token"].split(",")
        assert end[k]["token"] == record["finalToken"]
        counts[label] += 1
        if span not in end[k]["token"].split(","):
            removed[label] += 1
        elif label in "XRMU":
            doc, part = c["location"].rsplit("/", 1)
            yield (doc, part, c["q"], c["a"], c["b"], "smart", k, label, c["hash"], line)
    assert counts == dict(V=25, H=86, X=252, R=8, M=89, U=108), counts
    assert removed == dict(X=22, R=2, M=1), removed
    extra = ledger["f128"]
    assert "f128" not in first and extra["group"] == "fresh_H" and extra["reviewed"] == "X"
    assert extra["span"] in start["f128"]["token"].split(",")
    assert extra["span"] not in end["f128"]["token"].split(",")


if __name__ == "__main__":
    rows = [*reserve(), *previous()]
    keys = Counter(r[:6] for r in rows)
    print(len(rows), len(keys), len({r[:2] + r[3:5] for r in rows}),
          len({r[2] for r in rows}), Counter(r[7] for r in rows))
    assert len(rows) == len(keys) == 1030, [k for k in keys if keys[k] > 1]
    OUT.mkdir(exist_ok=True)
    order = sorted(rows, key=lambda r: sha("paths-cb5f/" + "/".join(r[:6])))
    write(OUT / "keys.tsv", "doc part query a b mode id label hash", (r[:-1] for r in order))
    write(OUT / "blind.tsv", "id query a b text",
          ((i, *r[2:5], r[-1]) for i, r in enumerate(order, 1)))
