"""미등록 98개에 대한 다섯 실험군의 동일 입력 범위 비교."""
import json
import subprocess
import sys
from pathlib import Path
from compound_population import TABLE, read, write_table


def search(binary, data, query, forms):
    proc = subprocess.run([binary,"--raw","--threads","1","--json","--data-dir",data,query],
                          text=True,input="\n".join(forms),capture_output=True)
    if proc.returncode not in (0,1):
        raise ValueError(proc.stderr)
    results = ["-"]*len(forms)
    for line in proc.stdout.splitlines():
        match = json.loads(line)
        results[match["line"]-1] = ",".join(f'{s["token"]["start"]}-{s["token"]["end"]}' for s in match["spans"])
    return "/".join(results)


def run(base, common, data, folder, out):
    rows = []
    for row in read(TABLE/"missing-vv-98.tsv"):
        w = row["whole"]
        forms = row["form_evidence"].split(",") if row["form_evidence"]!="-" else [w,w[:-1]+"고"]
        forms += [w+"힣"]
        for role,q in (("first","v:"+row["first"]),("whole","v:"+w),("noun","n:"+w[:-1])):
            hits = [search(binary,resource,q,forms) for binary,resource in (
                (base,data),(folder/"all-B",data),(base,common),(folder/"all-B",common),(folder/"all-E",data))]
            rows.append((row["id"],w,role,q,",".join(forms),*hits))
    write_table(out/"missing-comparison.tsv","id whole role query forms A B C D E",rows)


if __name__=="__main__":
    run(*map(Path,sys.argv[1:]))
