"""동일 난수 순서로 전체 반환에서 표본을 추출한다."""
from concurrent.futures import ProcessPoolExecutor
from heapq import nsmallest
import sys
from freeze import OUT,OLD,SEED,sha,read,write
sys.path.insert(0,str(OLD))
from scan import run

def extract(job):
    q,count,code,digest=run(job)
    return q,count,code,digest


def population(folder,positions):
    for path in folder.glob("*.tsv"):
        if path.name=="manifest.tsv":
            continue
        q=path.stem
        with path.open() as results:
            for line in results:
                i,a,b,c,d,rule=line.strip().split("\t")
                r=positions[int(i)-1]
                key=sha(f"{SEED}{q}/{r['doc']}/{r['part']}/{a}/{b}")
                yield key,i,q,a,b,c,d,rule,r["doc"],r["part"],r["hash"]


if __name__=="__main__":
    binary,data,name=sys.argv[1:]
    folder=OUT/name
    folder.mkdir(exist_ok=True)
    if not (folder/"manifest.tsv").exists():
        jobs=[(binary,data,OUT/"hold.txt",folder,r["lemma"]) for r in read(OUT/"queries.tsv")]
        with ProcessPoolExecutor(6) as pool:
            write(folder/"manifest.tsv","query count exit sha256",pool.map(extract,jobs))
    positions=list(read(OUT/"positions.tsv"))
    rows=nsmallest(2000,population(folder,positions))
    write(OUT/(name+"-sample.tsv"),"key line query a b c d rule doc part hash",rows)
