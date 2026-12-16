"""임시 작업 트리에만 미등록 VV 가설 또는 규모별 검토 자료를 생성한다."""
import csv
import sys
from pathlib import Path
from compound_population import TABLE, rank, read
from compound_release import APPROVALS, review_rows, entry
from compound_table import TABLE as ORIGINAL, render


def inputs(lab, mode):
    if lab.resolve() == Path.cwd() or not (lab/".git").is_file():
        raise ValueError("별도 실험 작업 트리가 필요합니다.")
    rows = list(read(ORIGINAL))
    if mode in ("B","E"):
        for r in read(TABLE/"missing-vv-98.tsv"):
            if r["existing"]=="1":
                continue
            alt = r["classes"]
            if alt in {"inferred","-"} or alt.startswith("Regular"):
                alt = "Regular"
            rows.append(dict(first=r["first"],link=r["link"],head=r["head"],alternation=alt,
                             group="Reviewed",source=r["source_ids"].split(",")[0],
                             reason="미등록 격리 시험",evidence=r["whole"]))
    else:
        selected = {r["id"] for r in read(APPROVALS)}
        candidates = sorted((r for r in review_rows() if r["id"] in selected),
                            key=lambda r:rank("size/"+r["id"]))
        if not len(rows) <= int(mode) <= len(rows)+len(candidates):
            raise ValueError(mode)
        rows.extend(entry(r) for r in candidates[:int(mode)-len(rows)])
    (lab/ORIGINAL.with_suffix(".rs")).write_text(render(rows, trial_stems=mode=="E"))


def supplemental(csv_path, output):
    with csv_path.open() as stream:
        vv = {r[0]:r for r in csv.reader(stream) if r[4]=="VV"}
    with output.open("x") as stream:
        writer = csv.writer(stream,lineterminator="\n")
        for r in read(TABLE/"missing-vv-98.tsv"):
            stem = r["whole"][:-1]
            # 후행 어간이 없으면 종성만 일치하는 가상 VV로 공통 사전의 영향을 관측한다.
            template = vv.get(r["head"][:-1],vv["먹" if (ord(stem[-1])-44032)%28 else "가"])
            writer.writerow([stem,*template[1:7],stem,*template[8:]])


if __name__=="__main__":
    if sys.argv[1]=="csv":
        supplemental(*map(Path,sys.argv[2:]))
    else:
        inputs(Path(sys.argv[1]),sys.argv[2])
