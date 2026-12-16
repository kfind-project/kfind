"""예비 문서에서 직접 확인한 피동 표면과 어간 안쪽의 경쟁 질의를 대조한다."""
import re
import sys
from pathlib import Path
from population import read, write, ROOT
from probe import search, spans

# 첫 세 관측 중 고유 명칭·단위, 뜯기+도, 옛말 뽑히우고는 별도로 둔다.
selected = {
    "뚫리": [1467,85164,96606], "끌리": [1534,13157,27615],
    "풀리": [1631,4877], "꺾이": [1797,23786,25209], "밀리": [4191],
    "찔리": [4683,30535,62240], "뽑히": [26745,46630],
    "눌리": [36591,42219,60697], "꽂히": [37599,65161,97096],
    "찢기": [38024,39672,40355], "쫓기": [40713,40729,42951],
    "팔리": [43131,66369,82966], "뜯기": [63854,211175],
    "털리": [109673,132234,230667],
}


def verify(old, new, data):
    lines=(ROOT/"reserve.txt").read_text().splitlines()
    ids=[r for r in read(ROOT/"locations.tsv") if r["split"]=="reserve"]
    for stem,numbers in selected.items():
        texts=[lines[i-1] for i in numbers]
        for q in (stem+"다", stem[1:]+"다"):
            for i,text,x,y in zip(numbers,texts,search(old,data,q,texts),search(new,data,q,texts),strict=True):
                m=re.search("(?<![가-힣])"+stem+"[가-힣]+",text)
                start=len(text[:m.start()].encode())
                end=start+len(m[0].encode())
                local=lambda hits:spans([s for s in hits if s["token"]["start"]<end and s["token"]["end"]>start])
                ref=ids[i-1]
                yield (i,ref["doc"],ref["part"],ref["hash"],q,start,end,
                       f"{start}-{end}" if len(q)==3 else "-",local(x),local(y))


if __name__=="__main__":
    write(ROOT/"passive.tsv","line doc part hash query start end expected before after",verify(*map(Path,sys.argv[1:])))
