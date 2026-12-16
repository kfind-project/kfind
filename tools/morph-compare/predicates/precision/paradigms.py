from population import HERE,read,write
from probe import search,paths,spans
from pathlib import Path
import sys
import unicodedata


def cases():
    previous={r["id"]:r for r in read(HERE.parent/"reclass/reclassification.tsv")}
    for i,b in enumerate(read(HERE/"B.tsv"),1):
        w,f,l,h=(b[k] for k in ("whole","first","link","head"))
        forms=previous[b["id"]]["forms"].split(",")
        extended=[w[:-1]+"겠습니다",w[:-1]+"지만",w[:-1]+"지"]
        if b["kind"]=="technical" and i!=70:
            invalid=[w[:-1]+s for s in ("어","었다","으면","으시다","어보다","은","을")]
            extended.extend([w[:-1]+"습니"+"다",w[:-1]+"지 않았다"])
        else:
            invalid=[w[:-1]+"겠힣"]
            if forms[1]!="-":
                extended.extend([forms[1]+"봤다"])
        for role,q,start in (("W",w,0),("F",f,0),("H",h,len(l))):
            for s in forms+extended+invalid:
                if s=="-":
                    continue
                yield i,role,q,s,None if s in invalid else s[start:].split()[0]
    for q,stem in [("찾아뵈다","찾아뵈"),("내려디디다","내려디디"),("열어젖뜨리다","열어젖뜨리")]:
        for s in {"찾아뵈":["찾아뵈어","찾아봬","찾아뵀다","찾아뵈시다"],
                  "내려디디":["내려디뎠다","내려디디어","내려디뎌","내려디디시다"],
                  "열어젖뜨리":["열어젖뜨렸다","열어젖뜨리고"]}[stem]:
            yield 0,"W",q,s,s
            yield 0,"H",q[2:],s,s[2:]
            yield 0,"other",{"찾아뵈":"찾아뵙다","내려디디":"내려딛다","열어젖뜨리":"열어젖트리다"}[stem],s,None
    for w in "뵙다 몰라뵙다 딛다 벋딛다 뻗딛다 헛딛다 내딛다".split():
        for e in ["고","는","겠습니다","어","었다","으면","을","으시다"]:
            s=w[:-1]+e
            yield 0,"class",w,s,None if e[0] in "어었으을" else s


def verify(binary,data):
    groups={}
    for i,role,q,s,expected in cases():
        for norm in ["NFC","NFD"]:
            normalize=lambda word: unicodedata.normalize(norm,word)
            text=normalize(s)
            gold="-"
            if expected:
                start=text.index(normalize(expected))
                left=len(text[:start].encode())
                gold=f"{left}-{left+len(normalize(expected).encode())}"
            groups.setdefault(q,[]).append((i,role,norm,text,gold))
    for q,rows in groups.items():
        for (i,role,norm,s,gold),hits in zip(rows,search(binary,data,q,[r[3] for r in rows]),strict=True):
            yield i,role,q,norm,unicodedata.normalize("NFC",s),gold,spans(hits),spans(hits,"core"),paths(hits)


if __name__=="__main__":
    binary,data,out=map(Path,sys.argv[1:])
    write(out,"n role query norm input diagnostic token core paths",verify(binary,data))
