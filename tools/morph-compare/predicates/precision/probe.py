"""개별 어절과 반복 문장의 core, token, 분석 경로를 추출한다."""
import json
import subprocess
import sys
from pathlib import Path

from population import read, write, HERE


def search(binary, data, q, texts, fuzzy=False):
    p = subprocess.run([binary,"--data-dir",data,"--raw","--threads","1","--json",
                        *(["--fuzzy"] if fuzzy else []),"v:"+q],
                       input="\n".join(texts)+"\n",text=True,capture_output=True)
    if p.returncode not in (0,1):
        raise ValueError((q,p.stderr))
    rows = [[] for _ in texts]
    for line in p.stdout.splitlines():
        r=json.loads(line)
        rows[r["line"]-1]=r["spans"]
    return rows


def spans(row,key="token"):
    return ",".join(str(z[key]["start"])+"-"+str(z[key]["end"]) for z in row) or "-"


def paths(row):
    return "|".join(sorted({"+".join(o["rules"]) for s in row for o in s["origins"]})) or "-"


def compare(binary,data,out):
    records=[]
    for i,r in enumerate(read(HERE/"A.tsv"),1):
        s=r["input"]
        q=r["first"]
        negative=q[:-1]+"겠힣"
        positive=q[:-1]+"고"
        parts=[s,negative,positive,s]
        solo,mixed,valid,invalid=search(binary,data,q,[s," ".join(parts),positive,negative])
        expected=[]
        offset=0
        for word,hits in zip(parts,[solo,invalid,valid,solo]):
            expected.extend((z["token"]["start"]+offset,z["token"]["end"]+offset) for z in hits)
            offset+=len(word.encode())+1
        actual=[(z["token"]["start"],z["token"]["end"]) for z in mixed]
        records.append((f"A{i:02}",q,s,spans(solo,"core"),spans(solo),paths(solo),
                        spans(mixed),spans(valid),spans(invalid),int(expected==actual)))
    write(out,"test query input core token paths mixed valid invalid stable",records)


if __name__=="__main__":
    compare(*map(Path,sys.argv[1:]))
