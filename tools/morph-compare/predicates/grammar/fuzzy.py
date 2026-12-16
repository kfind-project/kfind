"""미사용 문서의 오기와 정상 활용에서 같은 위치의 무편집·편집 결과를 비교한다."""
import sys
from freeze import OUT,OLD,read,write,sha
sys.path.insert(0,str(OLD))
from probe import search

cases = """
되다 됬습니다 됐습니다 18434
하다 햇던 했던 34758
되다 됬네 됐네 42772
되다 되요 돼요 81786 99185 100430 100472
되다 됬다고 됐다고 100268
낳다 낫다고 - 2606
낳다 낫다 - 4908 5484 7981 8214 23905 31485
막다 맞다 - 4872 5784 15143 25143
맞다 막다 - 4724
걸다 걷다가 - 12684 35900
걷다 걸다니 - 28117
걷다 걸다가 - 33883 33885 34477
낫다 낳다가 - 38331
"""
docs=list(read(OUT/"positions.tsv"))
texts=(OUT/"hold.txt").read_text().splitlines()
def compare():
    for case in cases.strip().splitlines():
        q,word,goal,*ids=case.split()
        lines=[texts[int(i)-1] for i in ids]
        for i,line,plain,fuzzy in zip(ids,lines,search(*sys.argv[1:3],q,lines),
                                     search(*sys.argv[1:3],q,lines,True),strict=True):
            doc=docs[int(i)-1]
            assert doc["hash"]==sha(line)
            start=len(line[:line.index(word)].encode())
            end=start+len(word.encode())
            def exact(hits):
                return [h for h in hits if h["token"]==dict(start=start,end=end)]
            edits=[e for h in exact(fuzzy) for e in h.get("recoveries",[])]
            yield (i,*doc.values(),q,word,goal,start,end,len(exact(plain)),len(exact(fuzzy)),
                   ",".join(f'{e["corrected"]}/{e["cost"]}' for e in edits) or "-",
                   int(any(e["corrected"]==goal for e in edits)))
write(OUT/(sys.argv[3]+".tsv"),"line doc part hash query surface goal start end smart fuzzy edits intended",compare())
