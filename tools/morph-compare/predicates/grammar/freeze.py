"""기준 원장의 해시와 부록을 검산하고 문서 단위로 독립 평가 자료를 분리한다."""
import csv
import hashlib
import sys
import os
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "precision"
SRC = Path("target/precision")
OUT = Path(os.environ.get("GRAMMAR_OUT", "target/grammar"))
SEED = "grammar-1302644/"
EXTRA = "울다 꼬다 닮다 젓다 끊다 빚다 갚다 밟다 잃다 다듬다 가르치다 미루다 도망치다".split()


def read(path):
    with path.open() as stream:
        yield from csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)


def sha(s):
    return hashlib.sha256(s.encode()).hexdigest()


def write(path, header, rows):
    with path.open("w") as stream:
        print(*header.split(), sep="\t", file=stream)
        for row in rows:
            print(*row, sep="\t", file=stream)


def freeze(appendix):
    OUT.mkdir(exist_ok=True)
    counts = list(read(OLD / "final.tsv"))
    assert len(counts) == 993 and sum(int(r["count"]) for r in counts) == 8313617
    assert Counter(r["exit"] for r in counts) == {"0":796,"1":79,"2":118}
    assert counts == list(read(SRC / "join/manifest.tsv"))
    partial = {r["query"] for r in counts if r["exit"] == "2"}
    assert partial == {r["query"] for r in read(OLD/"counts.tsv") if r["newExit"]=="2"}
    labels = {r["id"]:r for r in read(OLD/"review.tsv")}
    todo = {i for i,r in labels.items() if r["contract"] in "NXPRU"}
    if appendix:
        data = Path(appendix).read_text().split("group\tcount\tvalues\n")[1].split("\n" + chr(96)*3)[0]
        for line in data.splitlines():
            key,n,items = line.split("\t")
            values = items.split(",")
            assert int(n)==len(values)==len(set(values))
            assert set(values)==(partial if key=="partial" else {i for i,r in labels.items() if r["contract"]==key})
    assert len(todo)==445
    cards = {int(r["line"]):[] for r in read(OLD/"cards.tsv")}
    for c in read(OLD/"cards.tsv"):
        cards[int(c["line"])].append(c)
    blocked = {r["doc"] for r in read(OLD/"passive.tsv")}
    queries = [r["query"] for r in counts]+EXTRA
    assert len(queries)==len(set(queries))
    write(OUT/"queries.tsv","lemma",[(q,) for q in queries])
    seen = Counter()
    blind = []
    with (SRC/"test.txt").open() as test, (SRC/"reserve.txt").open() as reserve, \
            (OUT/"hold.txt").open("w") as hold, (OUT/"positions.tsv").open("w") as pos:
        print("doc\tpart\thash",file=pos)
        for r in read(SRC/"locations.tsv"):
            split = r["split"]
            seen[split]+=1
            if split not in ("test","reserve"):
                continue
            line = next(test if split=="test" else reserve).rstrip("\n")
            if split=="reserve":
                if r["doc"] not in blocked:
                    assert sha(line)==r["hash"]
                    print(line,file=hold)
                    print(r["doc"],r["part"],r["hash"],sep="\t",file=pos)
                continue
            for c in cards.get(seen[split],()):
                assert c["location"]==r["doc"]+"/"+r["part"] and sha(line)==r["hash"]==c["hash"]
                a,b=int(c["a"]),int(c["b"])
                raw=line.encode()
                left,word,right=raw[:a].decode(),raw[a:b].decode(),raw[b:].decode()
                assert word
                if c["id"] in todo or labels[c["id"]]["contract"]!=labels[c["id"]]["raw"]:
                    blind.append((c["id"],c["q"],left,word,right))
        assert not test.read() and not reserve.read()
    assert seen["test"]==3890401 and len(labels)==sum(map(len,cards.values()))==2638
    blind.sort(key=lambda r:sha(SEED+r[0]))
    write(OUT/"blind.tsv","id q left word right",blind)
    for name in ("hold.txt","positions.tsv","queries.tsv","blind.tsv"):
        with (OUT/name).open("rb") as f:
            print(hashlib.file_digest(f,"sha256").hexdigest(), " "+str(OUT/name))


if __name__=="__main__":
    freeze(sys.argv[1] if len(sys.argv)>1 else None)
