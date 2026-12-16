"""검수 원문과 대조 문장에서 품사·core·token·경로를 수집한다."""
import json
import subprocess
import sys
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from seal import ROOT
from freeze import read, write

binary, data, name = sys.argv[1:]
groups = defaultdict(list)
for r in read(ROOT / "cases.tsv"):
    groups[r["q"]].append((r["key"], r["left"] + r["word"] + r["right"]))
    if r["kind"] in ("grammar", "span", "passive"):
        left = r["left"].split(" ")[-1]
        right = r["right"].split(" ")[0]
        groups[r["q"]].append((r["key"]+"-min", left + r["word"] + right))
        groups[r["q"]].append((r["key"]+"-local", " ".join(r["left"].split(" ")[-3:])
                               + r["word"] + " ".join(r["right"].split(" ")[:3])))


def run(q):
    items = groups[q]
    p = subprocess.run([binary, "--data-dir", data, "--raw", "--threads", "1", "--json", "v:"+q],
                       input="\n".join(s for _,s in items)+"\n", text=True, capture_output=True)
    assert p.returncode in (0,1), (q,p.stderr)
    results = {row["line"]: row["spans"] for row in map(json.loads,p.stdout.splitlines())}
    for i,(key,s) in enumerate(items,1):
        spans = results.get(i,[])
        def offsets(field):
            return ",".join(str(h[field]["start"])+"-"+str(h[field]["end"]) for h in spans) or "-"
        paths = ",".join("|".join(sorted({"+".join(o["rules"]) for o in h["origins"]}))
                         for h in spans)
        yield key,q,offsets("core"),offsets("token"),paths or "-"


with ThreadPoolExecutor(5) as pool:
    write(ROOT / (name+".tsv"), "key query core token paths",
          (r for group in pool.map(lambda q:list(run(q)),groups) for r in group))
