"""원문 동형을 아는 경우 교정 결과를 억제하는 실험과 병기하는 실험을 대조한다."""
import sys
from pathlib import Path
from freeze import OLD,read,write
from seal import ROOT
sys.path.insert(0,str(OLD))
from probe import search,spans

exe,data,name=sys.argv[1:]
def collect():
    for q,other,rows in [
        ("걷다","걸다",[("돈을 걸었다","걸었다",1,1),("길을 걸었다","걸었다",1,1),
                     ("돈을 걸다","걸다",0,0),("길을 걸다","걸다",0,1),
                     ("팔을 걷어붙이고","걷어붙이고",1,1)]),
        ("먹다","멀다",[("집이 멀다","멀다",0,0),("밥을 멀다","멀다",0,1)]),
        ("보다","보다",[("영화를 봣으나","봣으나",0,1)])]:
        texts=[r[0] for r in rows]
        plain=search(exe,data,q,texts)
        real=search(exe,data,other,texts)
        fuzzy=search(exe,data,q,texts,True)
        for (s,w,smart,intent),a,b,c in zip(rows,plain,real,fuzzy,strict=True):
            start=len(s.split(w)[0].encode())
            span=f"{start}-{start+len(w.encode())}"
            assert spans(a)==(span if smart else "-"),(q,s,spans(a))
            edits=",".join(f'{e["rule"]}/{e["cost"]}/{e["corrected"]}' for h in c for e in h.get("recoveries",[]))
            yield q,other,s,smart,intent,spans(a),spans(b),spans(c),edits or "-",spans(a if span in spans(b).split(",") else c)
write(ROOT/(name+"-policy.tsv"),"query rival input smart intent plain other both edits suppress",collect())
