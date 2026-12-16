"""판정이 끝난 층의 규칙별 승인과 추가·제거 효과를 집계한다."""
from collections import Counter
from math import sqrt
from pathlib import Path
import sys

from compound_population import TABLE, read, write_table
from compound_policy import CORE


def wilson(n, total):
    if not total:
        return "-"
    p = n/total
    z = 1.95996398454
    mid = p + z*z/(2*total)
    width = z*sqrt((p*(1-p)+z*z/(4*total))/total)
    return "/".join(f"{100*x/(1+z*z/total):.3f}" for x in (mid-width, mid+width))


def score(rows, name, yes):
    tp = sum(r["label"] == "성립" and yes(r) for r in rows)
    fp = sum(r["label"] == "불성립" and yes(r) for r in rows)
    unk = sum(r["label"] == "근거부족" and yes(r) for r in rows)
    fn = sum(r["label"] == "성립" for r in rows)-tp
    tn = sum(r["label"] == "불성립" for r in rows)-fp
    def pct(a, b):
        return f"{100*a/b:.3f}" if b else "-"
    return (name, len(rows), tp+fp+unk, tp, fp, fn, tn, unk, pct(tp,tp+fp), pct(tp,tp+fp+unk),
            pct(tp,tp+fn), pct(2*tp,2*tp+fp+fn), wilson(tp,tp+fp), pct(tp+fp+unk,len(rows)))


def compare(folder, out):
    preds = {r["id"]:r for r in read(folder/"prediction.tsv")}
    ledger = {r["id"]:r for r in read(out/"review-1335.tsv")}
    results = []
    for group in ("dev","sealed","all"):
        rows = [{**r, **preds[i]} for i,r in ledger.items()
                if group == "all" or (r["split"] == "sealed") == (group == "sealed")]
        def emit(name, fn):
            results.append((group, *score(rows,name,fn)))
        for j in range(5):
            emit(f"R{j}",lambda r: r[f"R{j}"] == "1")
        def risks(r):
            return set(r["flags"].split(","))-{"-"}
        for flag in sorted(set.union(*(risks(r) for r in rows))):
            emit("R1+"+flag,lambda r: flag not in risks(r))
            emit("R0-"+flag,lambda r: risks(r) <= {flag})
            emit("R2-"+flag,lambda r: risks(r) <= {"composition",flag})
            emit("R4중-"+flag,lambda r: flag in risks(r) and r["R4"]=="1")
        emit("복수위험",lambda r: len(risks(r))>1)
    write_table(out/"rule-comparison.tsv",
                "group rule n approved tp fp fn tn unknown precision conservative recall f1 wilson rate",results)
    print("전체 예측", [sum(int(r[f"R{i}"]) for r in preds.values()) for i in range(5)],
          Counter(r["prediction"] for r in preds.values()))


if __name__ == "__main__":
    compare(*map(Path,sys.argv[1:]))
