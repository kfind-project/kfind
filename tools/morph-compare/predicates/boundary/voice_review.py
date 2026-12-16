"""피동 문장 안 다른 위치의 반환을 분리한다."""
from freeze import HERE,read,write
from seal import ROOT

sources={r["key"]:r for r in read(ROOT/"cases.tsv") if r["kind"]=="passive"}
builds=[{r["key"]:r for r in read(ROOT/(name+".tsv"))} for name in ("start","exact")]

def reviewed():
    for r in read(HERE/"passive-review.tsv"):
        key="p"+r["line"]+r["query"]
        source=sources[key]
        assert source["hash"]==r["hash"]
        a,b=int(r["start"]),int(r["end"])
        def local(spans):
            return ",".join(s for s in spans.split(",") if s!="-" and int(s.split("-")[0])<b
                            and int(s.split("-")[1])>a) or "-"
        old,new=[build[key] for build in builds]
        assert local(new["token"])==r["expected"]
        assert local(old["token"])==r["candidate"]
        assert [s for s in old["token"].split(",") if s!="-" and local(s)=="-"]==[
            s for s in new["token"].split(",") if s!="-" and local(s)=="-"]
        status=("유지" if old==new else "제거" if r["expected"]=="-" else "복구")
        yield (key,source["location"],source["hash"],a,b,r["expected"],status,
               *(row[field] for row in [old,new] for field in ("core","token","paths")))
write(ROOT/"passive.tsv","key location hash a b expected status oldCore oldTokens oldPaths core tokens paths",reviewed())
