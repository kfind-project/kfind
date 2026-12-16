"""각 질의를 원문 파일 전체에 대해 한 번 실행하고 원문 좌표를 보존한다."""
import concurrent.futures
import hashlib
import json
import subprocess
import sys
from pathlib import Path

from population import HERE, ROOT, read


def run(args):
    binary,data,corpus,out,q=args
    cmd=[binary,"--raw","--threads","1","--json","--data-dir",data,"v:"+q,corpus]
    path=out/(q+".tsv")
    count=0
    with path.open("w") as f, subprocess.Popen(cmd,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as proc:
        for line in proc.stdout:
            row=json.loads(line)
            tokens=set()
            for hit in row["spans"]:
                core,tok=hit["core"],hit["token"]
                key=tok["start"],tok["end"]
                if key in tokens:
                    raise ValueError((q,row["line"],key))
                tokens.add(key)
                assert row["text"].encode()[slice(*key)].decode()==hit["surface"]
                rules="|".join(sorted({"+".join(o["rules"]) for o in hit["origins"]}))
                print(row["line"],*key,core["start"],core["end"],rules,sep="\t",file=f)
                count+=1
        err=proc.stderr.read().decode().strip()
        code=proc.wait()
        if code not in (0,1) and not (code==2 and err.endswith(": partial")):
            raise RuntimeError((q,code,err))
    with path.open("rb") as stream:
        return q,count,code,hashlib.file_digest(stream,"sha256").hexdigest()


if __name__=="__main__":
    binary,data,corpus,out=map(Path,sys.argv[1:])
    out.mkdir(exist_ok=True)
    queries=[r["lemma"] for r in read(HERE/"queries.tsv")]
    with concurrent.futures.ProcessPoolExecutor(7) as pool:
        jobs=[pool.submit(run,(binary,data,corpus,out,q)) for q in queries]
        results=[]
        for task in concurrent.futures.as_completed(jobs):
            results.append(task.result())
            if len(results)%50==0:
                print(len(results),sum(x[1] for x in results),flush=True)
    from population import write
    write(out/"manifest.tsv","query count exit sha256",sorted(results))
