"""511개 기준의 별도 작업 트리에 실험용 자료를 생성한다."""
import csv
import sys
from pathlib import Path

from compound_population import TABLE, read
from compound_release import approved
from compound_table import TABLE as ORIGINAL, render

EXTRA = [
    ("날아돌다","날다","날아","돌다","60290:60290001","Regular"),
    ("날아예다","날다","날아","예다","60291:60291001","Regular"),
    ("모아쓰다","모다","모아","쓰다","118631:118631001","Regular"),
    ("불어세우다","불다","불어","세우다","159443:159443001","Regular"),
    ("지어붓다","짓다","지어","붓다","316929:316929001","DropS"),
]


def candidates():
    for r in read(TABLE/"missing-vv-98.tsv"):
        alt = r["classes"]
        if alt.startswith("Regular") or alt in ("inferred","-"):
            alt = "Regular"
        yield r["whole"],r["first"],r["link"],r["head"],r["source_ids"].split(",")[0][7:],alt
    yield from EXTRA


def generate(lab, mode, source):
    if lab.resolve() == Path.cwd() or not (lab/".git").is_file() or mode not in ("B","E"):
        raise ValueError("분리된 작업 트리에서 B 또는 E를 선택하세요")
    rows = list(read(ORIGINAL)) + list(approved())
    if len(rows) != 511:
        raise ValueError("기준 브랜치에서 실행하세요")
    fixed = {(r["first"],r["link"],r["head"]) for r in rows}
    with source.open() as stream:
        vv = {r[0]:r for r in csv.reader(stream) if r[4]=="VV"}
    with (lab.parent/"common.csv").open("w") as stream:
        writer = csv.writer(stream,lineterminator="\n")
        for w,f,l,h,s,alt in candidates():
            stem = w[:-1]
            # 공통 사전 비교만을 위한 가상 행. 후행 VV가 없으면 종성만 맞춘다.
            template = vv.get(h[:-1],vv["먹" if (ord(stem[-1])-44032)%28 else "가"])
            writer.writerow([stem,*template[1:7],stem,*template[8:]])
            if (f,l,h) in fixed:
                continue
            rows.append(dict(first=f,link=l,head=h,alternation=alt,group="Reviewed" if mode=="B" else "Scoped",
                             source="stdict:"+s,evidence=w,reason="격리 비교"))
    text = render(rows)
    (lab/ORIGINAL.with_suffix(".rs")).write_text(text)


if __name__=="__main__":
    generate(Path(sys.argv[1]),sys.argv[2],Path(sys.argv[3]))
