"""첫 진단 줄과 정상 줄을 섞고 파일, 작은 청크, 일괄 입력의 결과를 대조한다."""
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from tempfile import NamedTemporaryFile
from freeze import OUT, OLD, read, write
from limits import run

binary,data=sys.argv[1:]
lines={r["line"]:r["text"] for r in read(OUT/"long.tsv")}
counts=list(read(OLD/"final.tsv"))
pool=[r for r in counts if r["exit"]=="0"]


def compare(row):
    q=row["query"]
    n=next(int(r["count"]) for r in counts if r["query"]==q)
    control=min((r for r in pool if len(r["query"])==len(q)),
                key=lambda r:abs(int(r["count"])-n))
    texts=[q,lines[row["line"]],q,lines[row["line"]],q]
    raw=("\n".join(texts)+"\n").encode()
    code,expected,_=run(q,texts,binary,data)
    assert code==2 and expected.get(1)==expected.get(3)==expected.get(5)
    with NamedTemporaryFile() as f:
        f.write(raw)
        f.flush()
        assert run(q,[],binary,data,f.name)[:2]==(code,expected)
    with subprocess.Popen([binary,"--raw","--threads","1","--json","--data-dir",data,"v:"+q],
                          stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as p:
        for i in range(0,len(raw),17):
            p.stdin.write(raw[i:i+17])
            p.stdin.flush()
        out,err=p.communicate()
        assert p.returncode==2 and err.rstrip().endswith(b": partial")
        chunks={r["line"]:[(s["token"]["start"],s["token"]["end"],
                            sorted({"+".join(o["rules"]) for o in s["origins"]})) for s in r["spans"]]
                for r in map(json.loads,out.splitlines())}
        assert chunks==expected
    other,hits,_=run(control["query"],list(lines.values()),binary,data)
    assert other!=2
    return q,n,control["query"],control["count"],other,sum(map(len,hits.values())),len(expected.get(1,[])),code


with ThreadPoolExecutor(4) as executor:
    write(OUT/"streams.tsv","query count control frequency status spans normal repeated",
          executor.map(compare,read(OUT/"partial-impact.tsv")))
