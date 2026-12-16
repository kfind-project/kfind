"""개발 원문에서 직접 판정한 오기와 정상 동사 사이의 교정 대조."""
from population import ROOT,write,read
from probe import search
import sys

CASES = """
가다 갓 1216 178496
보다 봣 191608 95072 96334
하다 햇 147460 145667 187977 191613
오다 왓 179099 133994 173586 165178
주다 줫 169705
걸다 걷 59399 109214 1193 70261
걷다 걸 54955 71768 7597
낳다 낫 189960 63658 101639
맞다 막 205612 138194 147291 120612
막다 맞 22163 113135 141042 163900
멀다 먹 31266 61517 131618 949
밟다 받 160347 212311 162737 168553
사다 살 75684 65592 65593 135713
잃다 읽 119858 143799 172609 7484
주다 죽 63045 14573 19448 63131
차다 찾 215899 78679 58716 98092
"""


def compare(binary,data):
    texts=(ROOT/"dev.txt").read_text().splitlines()
    loc=[r for r in read(ROOT/"locations.tsv") if r["split"]=="dev"]
    for case in CASES.strip().splitlines():
        q,stem,*ids=case.split()
        inputs=[texts[int(i)-1] for i in ids]
        for i,s,sm,fu in zip(ids,inputs,search(binary,data,q,inputs),search(binary,data,q,inputs,True),strict=True):
            a=s.index(stem)
            b=a+1
            while b<len(s) and "가"<=s[b]<="힣":
                b+=1
            x,y=len(s[:a].encode()),len(s[:b].encode())
            hits=lambda row:[h for h in row if h["token"]==dict(start=x,end=y)]
            edits=[e for h in hits(fu) for e in h.get("recoveries",[])]
            l=loc[int(i)-1]
            yield (i,l["doc"],l["part"],l["hash"],q,f"{x}-{y}",s[a:b],int(stem in "갓봣햇왓줫"),
                   len(hits(sm)),len(hits(fu)),",".join(f'{e["rule"]}/{e["cost"]}/{e["corrected"]}' for e in edits) or "-")


if __name__=="__main__":
    write(ROOT/(sys.argv[3]+".tsv"),
          "line doc part hash query target surface typo smart fuzzy edits",compare(*sys.argv[1:3]))
