"""관형형 끝 검사로 복원된 범위를 검산하고 최초 기준선과의 차이를 산출한다."""
from collections import Counter
from freeze import OUT, OLD, read, write

for trial, folder, source in (("end","test-ram",OLD),("candidate","hold-ram",OUT)):
    stage=OUT/folder
    index={r["local"]:r["line"] for r in read(stage/"delta-input.tsv")}
    selected=set(index.values())
    changes=list(read(OUT/(trial+"-delta.tsv")))
    def key(r):
        return (r["query"],r["line"],r["start"],r["end"],r["c0"],r["d0"],r["rule0"])
    removed={key(r) for r in changes if r["action"]=="drop"}
    restored=set()
    for row in read(source/"queries.tsv"):
        q=row["lemma"]
        with (stage/(q+".tsv")).open() as part:
            actual={(q,index[i],*rest) for i,*rest in (s.rstrip().split("\t") for s in part)}
        with (OUT/trial/(q+".tsv")).open() as full:
            old={(q,i,*rest) for i,*rest in (s.rstrip().split("\t") for s in full) if i in selected}
        assert old<=actual,q
        restored.update(actual-old)
    assert restored<=removed,restored-removed
    final=[r for r in changes if key(r) not in restored]
    write(OUT/(trial+"-final.tsv")," ".join(changes[0]),(r.values() for r in final))
    print(trial,len(restored),len(final),Counter((r["action"],r["query"]) for r in final))
