"""검색과 무관하게 원문 후보와 경쟁 원형을 묶는다."""
from population import HERE, ROOT, read, write, relations, digest
from collections import defaultdict
import re
import sys

# 같은 연결형의 다른 후행어, 같은 후행어의 다른 연결형, 표기 경쟁
pairs = """
나가다 나서다 따라가다 나가떨어지다
나오다 나가다 따라오다 내오다
나서다 나오다 올라서다 내려서다
내놓다 내주다 돌려놓다 빼놓다
내주다 내놓다 넘겨주다 건네주다
지나가다 지나오다 따라가다 지나다니다
올라가다 올라오다 지나가다 올라타다
올라오다 올라가다 따라오다 올라앉다
따라가다 따라오다 지나가다 따라잡다
따라오다 따라가다 올라오다 따라붙다
살아남다 살아가다 남기다 살아나다
받아들이다 받아들다 끌어들이다 받아쓰다
지켜보다 지켜내다 살펴보다 올려보다
살펴보다 살리다 지켜보다 올려보다
들어서다 들어앉다 돌아서다 들어차다
돌아서다 돌아다니다 들어서다 돌아앉다
돌아다니다 돌아서다 걸어다니다 찾아다니다
넘어서다 넘어지다 따라서다 넘겨주다
물러나다 물러가다 새나다 물러서다
알아듣다 알아채다 넘겨듣다 알아먹다
다가오다 다가가다 따라오다 다가서다
건너가다 건너오다 따라가다 건너뛰다
돌려받다 돌려주다 건네받다 돌려보다
올려놓다 올려보다 내려놓다 돌려놓다
뛰어들다 뛰어넘다 들어서다 뛰어놀다
흘러가다 흘러오다 따라가다 흘러넘치다
물려받다 물려주다 넘겨받다 물러서다
""".strip()
# 별도 어휘군
other = """
처벌하다 처분하다 처벌되다
해결하다 해명하다 해결되다
보호하다 보도하다 보호되다
요구하다 요청하다 요구되다
신고하다 신청하다 신고되다
"""
words = {w: (f,l,h) for w,f,l,h in relations()}
specs = {w:neg for w,*neg in map(str.split,(pairs+other).splitlines())}
tails = {"가":"가 간 갈 갑 갔", "오":"오 온 올 옵 왔", "서":"서 선 설 섭 섰",
         "주":"주 준 줄 줍 줬", "보":"보 본 볼 봅 봤", "나":"나 난 날 납 났",
         "이":"이 인 일 입 였", "니":"니 닌 닐 닙 녔", "하":"하 한 할 합 해 했",
         "들":"들 든 들었"}
ending = "(?:고|지|기|는|다|요|며|면|서|어|아|게|지만|고자|니|는데|습니다|니다|던|다는|겠어요|습니까|세요|죠|라|려고|고요|십시오|겠습니다|고있다|겠습니다|라고|자|을|은|으니|아서|어서|으면|거나|더니|음|으세요|았[다어]|었[다어])?"
def candidates():
    pattern = {}
    for w in specs:
        last = w[-2]
        pattern[w] = w[:-2]+"(?:"+"|".join(tails.get(last,last).split())+")"+ending
    finder = re.compile(r"(?<![가-힣])(?:"+"|".join(pattern.values())+r")(?![가-힣])")
    groups = defaultdict(list)
    for i,s in enumerate((ROOT/"gold.txt").read_text().splitlines(),1):
        if len(s)>55:
            continue
        matches=list(finder.finditer(s))
        if len(matches)!=1:
            continue
        m=matches[0]
        w=next(k for k,v in pattern.items() if re.fullmatch(v,m[0]))
        groups[w].append((i,s,m.start(),m.end()))
    for w in specs:
        rows=sorted(groups[w],key=lambda r:(len(r[1]),digest(str(r[0]))))
        for i,s,a,b in rows[:16]:
            yield w,i,s,a,b


selected = set(map(int,"""
1 2 3 4 5 7 10 16 17 18 19 21 26 27 28 32 34 35 36 37 38 41 44 48 50 51 54 55 57 58 60 62 65 67 68 69 70 72 75 76 81 82 84 85 86 89 93 96 97 98 99 101 102 104 106 108 113 114 115 116 117 119 120 126 130 132 133 135 136 137 138 139 145 146 147 149 152 153 155 156
162 164 166 167 168 169 170
177 178 179 180 181 183 185 186
193 194 196 197 198 200 201 202
209 210 211 212 213 214 216 217
225 226 227 229 230 231 232 234
241 242 243 244 247 248 249 250
258 259 261 262 263 265 266
273 275 276 277 278 279 280 282
289 290 292 293 294 295 298
305 306 307 308 309 310 312 313
321 322 323 324 325 327 328 330
338 339 340 341 342 343 344 345
353 354 355 356 357 358 360 362
369 371 373 374 376 377 378
385 386 387 388 391 392 393 394
401 402 403 405 406 407 408 410
417 418 420 421 422 423 424 425
434 435 436 437 438 440 441 442
449 450 451 452 454 455 457 458
465 467 468 469 470 471 472 473
481 482 483 484 485 486 487 488
497 498 499 501 502 503 505 506
""".split()))


def annotate():
    chosen = {i:(n,w,s,a,b) for n,(w,i,s,a,b) in enumerate(candidates(),1) if n in selected}
    assert len(chosen)==len(selected)
    evidence = defaultdict(set)
    for r in read(ROOT.parent/"compound-audit/run1/evidence.tsv"):
        if r["source"]=="stdict":
            evidence[r["lemma"]].add(r["id"].split(":")[0])
    prior={r[k] for r in read(HERE.parent/"audit1335/review-1335.tsv") for k in ("whole","first","head")}
    assert not prior.intersection(other.split()) and not set(other.split()).intersection(
        q for w,f,l,h in relations() for q in (w,f,h))
    for i,loc in enumerate((r for r in read(ROOT/"locations.tsv") if r["split"]=="gold"),1):
        if i not in chosen:
            continue
        n,w,s,a,b=chosen[i]
        queries=[("W" if w in words else "U",w,a,"표제어 활용")]
        if w in words:
            f,l,h=words[w]
            assert s[a:b].startswith(l)
            queries.extend([("F",f,a,l+"+"+h),("H",h,a+len(l),l+" 뒤 "+h)])
        for q in specs[w]:
            queries.append(("N" if w in words else "UN",q,None,w+"의 활용과 어간 불일치"))
        assert len(set(q for role,q,start,reason in queries))==len(queries)
        for role,q,start,reason in queries:
            span="-" if start is None else f"{len(s[:start].encode())}-{len(s[:b].encode())}"
            yield n,i,loc["doc"],loc["part"],loc["hash"],w,role,q,span,reason,",".join(sorted(evidence[w])) or "647"


if __name__=="__main__" and len(sys.argv)>1:
    write(HERE/"gold.tsv","card line doc part hash whole role query expected reason source",annotate())
elif __name__=="__main__":
    for n,(w,i,s,a,b) in enumerate(candidates(),1):
        print(n,s[:a]+"["+s[a:b]+"]"+s[b:])
