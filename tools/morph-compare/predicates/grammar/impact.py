"""각 한도에서 같은 파일 조각, 첫 실패 줄, 어절, 순서를 바꾼 대조를 측정한다."""
import sys
from concurrent.futures import ThreadPoolExecutor
from freeze import OLD, OUT, SRC, read, write
from limits import run

binary, data = sys.argv[1:]
lines = list(read(OUT/"long.tsv"))
texts = [r["text"] for r in lines]
queries = [r["query"] for r in read(OLD/"final.tsv") if r["exit"]=="2"]


def collect(q):
    def search(group, factor=1):
        return run(q,group,OUT/f"build{factor}/release/kfind",data)
    base, result, _ = run(q,texts,binary,data)
    assert base==2
    def coords(res):
        return {(int(lines[i-1]["line"]),a,b,"|".join(path)) for i,hits in res.items() for a,b,path in hits}
    start=coords(result)
    changes=[]
    levels=[]
    for factor in (1,2,4):
        code,res,err=search(texts,factor)
        found=coords(res)
        if factor==1:
            assert (code,res)==(base,result)
        levels.extend((code,len(found),len(found-start),len(start-found)))
        for action,items in (("+",found-start),("-",start-found)):
            changes.extend((q,factor,action,*item) for item in sorted(items))
    lo,hi=0,len(texts)
    while hi-lo>1:
        mid=(lo+hi)//2
        if search(texts[lo:mid])[0]==2:
            hi=mid
        else:
            lo=mid
    text=texts[lo]
    status,alone,diag=search([text])
    assert status==2
    cause,a,b,c,d=diag.splitlines()[0].split()
    a,b,c,d=map(int,(a,b,c,d))
    word=text.encode()[a:b].decode()
    token_status=search([word])[0]
    least=word if token_status==2 else text
    for side in (0,-1):
        while len(least)>1:
            short=least[1:] if side==0 else least[:-1]
            if search([short])[0]!=2:
                break
            least=short
    control=q+"."
    ok,ctrl,_=search([control])
    assert ok!=2
    for order in ([text,control,control],[control,text,control],[control,control,text],[text,text,control]):
        s,hits,_=search(order)
        assert s==2
        for i,t in enumerate(order,1):
            assert hits.get(i)==(alone if t==text else ctrl).get(1)
    min_start=text.encode().find(least.encode())
    with (SRC/"join"/(q+".tsv")).open() as f:
        expected=[(int(a),int(b)) for i,a,b,*_ in map(str.split,f) if int(i)==int(lines[lo]["line"])]
    assert expected==[(a,b) for a,b,_ in alone.get(1,[])]
    return (q,lines[lo]["line"],cause,a,b,c,d,len(word),b-a,token_status,min_start,
            min_start+len(least.encode()),len(expected),ok,*levels),changes


with ThreadPoolExecutor(5) as pool:
    rows=list(pool.map(collect,queries))
write(OUT/"partial-impact.tsv","query line stage start end coreStart coreEnd scalars bytes tokenExit minStart minEnd returned controlExit "+
      " ".join(f"{field}{factor}" for factor in (1,2,4) for field in ("status","count","add","drop")),
      (r for r,_ in rows))
write(OUT/"limit-delta.tsv","query factor change line start end paths",(x for _,delta in rows for x in delta))
