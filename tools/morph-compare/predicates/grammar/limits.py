"""한도 의심 구간에 동일 질의를 반복 실행해 종료 상태와 정확 범위를 대조한다."""
import json
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from freeze import OLD, OUT, SRC, read, write


def run(q, lines, binary, data, file=None):
    command = [binary, "--raw", "--threads", "1", "--json", "--data-dir", data, "v:"+q]
    if file:
        command.append(file)
    p = subprocess.run(command, input=None if file else "\n".join(lines)+"\n",
                       text=True, capture_output=True, timeout=120)
    if p.returncode not in (0,1) and not (p.returncode==2 and p.stderr.rstrip().endswith(": partial")):
        raise ValueError(q,p.stderr[:300])
    result = {}
    for line in p.stdout.splitlines():
        r=json.loads(line)
        result[r["line"]] = [(s["token"]["start"],s["token"]["end"],
                              sorted({"+".join(o["rules"]) for o in s["origins"]})) for s in r["spans"]]
    return p.returncode,result,p.stderr


def extract():
    with (SRC/"test.txt").open() as f:
        write(OUT/"long.tsv","line text",((n,s.rstrip("\n")) for n,s in enumerate(f,1)
                                         if len(s)>64 and re.search(r"\S{65}",s)))


if __name__=="__main__":
    extract()
    lines = [r["text"] for r in read(OUT/"long.tsv")]
    queries = [r["query"] for r in read(OLD/"final.tsv") if r["exit"]=="2"]
    def test(q):
        code,hits,err=run(q,lines,*sys.argv[1:3])
        return q,code,len(hits),err.splitlines()[0] if err else "-"
    with ThreadPoolExecutor(5) as pool:
        write(OUT/(sys.argv[3]+".tsv"),"q exit lines diagnostic",pool.map(test,queries))
