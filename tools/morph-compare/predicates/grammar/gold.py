"""예비 문서의 완전한 어절에 한정해 활용과 혼동 원형을 먼저 주석한다."""
from collections import defaultdict
import os
import re
from freeze import OUT, HERE, SEED, read, write, sha

# 표면, 양성 원형(여럿이면 쉼표), 음성 원형. 아래 표는 관측 전 고정한다.
pairs = """
걸었다 걷다,걸다 걸리다
걸고 걸다 걷다
걷고 걷다 걸다
받아들여 받아들이다 들다
받아들인 받아들이다 들다
들어가서 들어가다 듣다
들어오는 들어오다 듣다
올라가는 올라가다 오다
돌아가는 돌아가다 돌리다
내려가는 내려가다 내놓다
알아보고 알아보다 알리다
돌아왔다 돌아오다 돌리다
지켜보고 지켜보다 지다
알아야 알다 알리다
가는 가다,갈다 감다
주는 주다,줄다 줍다
사는 사다,살다 싸다
나는 나다,날다 낳다
먹는 먹다 먹이다
받는 받다 받치다
보는 보다 보이다
보이는 보이다 보태다
쓰는 쓰다 씻다
읽는 읽다 잃다
있는 - 잇다
없는 - 업다
하던 하다 핥다
하고 하다 헐다
한다 하다 핥다
했지만 하다 헐다
막고 막다 맡다
찾아 찾다 차다
만들어 만들다 만나다
지키는 지키다 지다
잡고 잡다 자다
보고 보다 볶다
살고 살다 사다
울고 울다 웃다
잃고 잃다 읽다
끊고 끊다 끓다
밟고 밟다 밝다
미루고 미루다 밀다
도망치는 도망치다 돌다
갚아 갚다 가다
가르치는 가르치다 가리키다
부르는 부르다 불다
들은 듣다 들이다
들고 들다 듣다
기다리는 기다리다 기다
쫓기는 쫓기다 기다
걸리는 걸리다 리다
밀리는 밀리다 리다
밀려 밀리다 미루다
팔리는 팔리다 리다
끌리는 끌리다 리다
풀리는 풀리다 리다
열리는 열리다 리다
뽑히는 뽑히다 히다
앉아 앉다 안다
보여 보이다 보내다
살려 살리다 사다
죽이는 죽이다 주다
먹이고 먹이다 먹히다
알려 알리다 앓다
남겨 남기다 낳다
맡겨 맡기다 맞다
놓고 놓다 놀다
나가는 나가다 낳다
보았다 보다 보이다
해주세요 하다 주무시다
해주시는 하다 주무시다
해보니 하다 헐다
해주신 하다 헐다
모두 - 모으다
나라의 - 나다
사람을 - 사다
사람이 - 사다
모든 - 모르다
학교에 - 하다
합니다 하다 핥다
"""
if __name__=="__main__":
    mapping={s:(yes,no) for s,yes,no in (row.split() for row in pairs.strip().splitlines())}
    candidates=defaultdict(list)
    with (OUT/"hold.txt").open() as lines:
        for n,(s,r) in enumerate(zip(lines,read(OUT/"positions.tsv"),strict=True),1):
            for m in re.finditer(r"(?<!\w)[가-힣]+(?!\w)",s):
                token=m[0]
                if token in mapping:
                    start=len(s[:m.start()].encode())
                    candidates[token].append((sha(SEED+"gold/"+r["hash"]),n,r["doc"],r["hash"],
                                               start,start+len(token.encode())))
    def sample():
        docs=set()
        for word,(yes,no) in mapping.items():
            k=0
            for _,n,doc,digest,a,b in sorted(candidates[word]):
                if doc in docs:
                    continue
                docs.add(doc)
                for q in yes.split(","):
                    if q!="-":
                        yield n,doc,digest,a,b,word,q,f"{a}-{b}"
                yield n,doc,digest,a,b,word,no,"-"
                k+=1
                if k==int(os.environ.get("GRAMMAR_EXAMPLES",12)):
                    break
    write(OUT/"gold.tsv","line doc hash start end surface query expected",sample())
