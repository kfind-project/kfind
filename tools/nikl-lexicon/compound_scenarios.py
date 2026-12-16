"""동일한 103개 입력으로 격리한 자료별 실제 UTF-8 범위를 기록한다."""
from pathlib import Path
import sys

from compound_population import TABLE, read, write_table
from compound_missing import search
from compound_isolation import candidates


def run(base, data, folder, target):
    fixed = {r["whole"]:r["form_evidence"] for r in read(TABLE/"missing-vv-98.tsv")}
    tests = []
    for w, f, _, _, _, _ in candidates():
        forms = fixed.get(w, "-").split(",")
        if forms == ["-"]:
            forms = [w,w[:-1]+"고"]
        forms.append(w+"힣")
        for role, q in (("first","v:"+f),("whole","v:"+w),("noun","n:"+w[:-1])):
            result = [search(binary,resource,q,forms) for binary,resource in (
                (base,data),(folder/"B",data),(base,folder/"common"),
                (folder/"B",folder/"common"),(folder/"E",data))]
            tests.append((w,role,q,",".join(forms),*result))
    write_table(target,"whole role query forms baseline relation common both scoped",tests)


if __name__=="__main__":
    run(*map(Path,sys.argv[1:]))
