"""불변 좌표로 검수 묶음을 복원한다. 원문은 target에만 기록한다."""
import sys
from collections import defaultdict
from seal import ROOT, SEED
from freeze import OUT, SRC, HERE, read, write, sha

groups = {}
for row in open(sys.argv[1]).read().split("group\tcount\tids\n")[1].split("\n" + chr(96)*3)[0].splitlines():
    name, n, ids = row.split("\t")
    groups[name] = set(ids.split(","))
    assert len(groups[name]) == int(n)

fixed = {}
for key in "grammar span prior_removed keep spelling unresolved prior_U".split():
    for i in groups[key]:
        assert i not in fixed
        fixed[i] = key
assert len(fixed) == 445
docs = defaultdict(dict)
cases = []
for file in ("grammar-review", "controls"):
    for r in read(HERE / (file + ".tsv")):
        kind = fixed[r["id"]] if file == "grammar-review" else "controls"
        assert (kind == "prior_removed") == ("drop" in r["groups"] or r["removed"] == "1")
        assert (kind == "grammar") == (r["evidence"] in ("E","G") and r["removed"] == "0")
        assert (kind == "span") == (r["evidence"] == "R")
        a,b = r["span"].split("-")
        cases.append(("o"+r["id"],kind,"test",r["line"],r["hash"],r["query"],a,b))
        docs["test"][int(r["line"])] = r["location"]
for r in read(OUT / "fresh/review.tsv"):
    for code in "XU":
        assert (r["grammar"] == code) == (r["order"] in groups["fresh_"+code])
    cases.append(("f"+r["order"],"fresh_"+r["grammar"],"fresh",r["line"],r["hash"],r["query"],r["a"],r["b"]))
    docs["fresh"][int(r["line"])] = r["doc"]+"/"+r["part"]
passives = list(read(HERE / "passive-review.tsv"))
assert groups["passive"] == {r["line"] for r in passives if r["query"]=="리다" and r["expected"]=="-" and r["candidate"]!="-"}
for r in passives:
    cases.append(("p"+r["line"]+r["query"],"passive","reserve",r["line"],r["hash"],r["query"],r["start"],r["end"]))
    docs["reserve"][int(r["line"])] = r["doc"]+"/"+r["part"]
for name,split,total in (("end","test",3617),("candidate","hold",265)):
    past = {tuple(r.values()) for r in read(OUT/(name+"-sample-delta.tsv"))}
    rows = list(read(HERE/(name+"-final.tsv")))
    todo = [r for r in rows if tuple(r.values()) not in past]
    assert len(todo)==total==len(rows)-len(past)
    for j,r in enumerate(todo,1):
        cases.append((name[0]+str(j),"deletion",split,r["line"],r["hash"],r["query"],r["start"],r["end"]))
        docs[split].setdefault(int(r["line"]),None)
locations = defaultdict(dict)
for split,source in (("test",SRC/"test.txt"),("reserve",SRC/"reserve.txt"),
                     ("hold",OUT/"hold.txt"),("fresh",OUT/"fresh/hold.txt")):
    if split in ("test","reserve"):
        ids = (r for r in read(SRC/"locations.tsv") if r["split"]==split)
    else:
        ids = read(source.parent/"positions.tsv")
    with source.open() as stream:
        for i,(line,r) in enumerate(zip(stream,ids,strict=True),1):
            if i in docs[split]:
                path = r["doc"]+"/"+r["part"]
                assert docs[split][i] in (None,path)
                text = line.rstrip("\n")
                assert r["hash"] == sha(text)
                locations[split][str(i)] = (path,text)

def restored():
    for k,kind,split,i,h,q,a,b in cases:
        path,text = locations[split][i]
        assert sha(text)==h
        s = text.encode()
        left,word,right = s[:int(a)].decode(),s[int(a):int(b)].decode(),s[int(b):].decode()
        assert word
        yield k,kind,split,i,h,q,a,b,path,left,word,right

all_rows = list(restored())
assert len({r[0] for r in all_rows})==len(all_rows)==6500
write(ROOT/"cases.tsv","key kind split line hash q a b location left word right",all_rows)
blind = sorted((r for r in all_rows if r[1] in ("unresolved","prior_U","spelling","fresh_X","fresh_U")),
               key=lambda r:sha(SEED+r[0]))
assert len(blind)==568
write(ROOT/"blind.tsv","order key q left word right",((n,r[0],r[5],*r[-3:]) for n,r in enumerate(blind,1)))
