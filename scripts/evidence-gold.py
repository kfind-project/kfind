"""결과를 읽지 않고 최종 확인 문장과 허용·금지 주장을 고정한다."""
import json
from pathlib import Path
import re
import sys

rows = []


def case(axis, positive, lemma, sentence, host, expect, forbid, source):
    left = sentence.index(host)
    start = len(sentence[:left].encode())
    rows.append(dict(axis=axis, positive=positive, query="v:"+lemma, text=sentence,
                     token=[start, start+len(host.encode())], expect=expect,
                     forbid=forbid, rule=source))


# 활용표의 받침 뒤 어미와 어간·어미 융합을 대조한다.
verbs = "먹 읽 씻 입 웃 울 잡 찾 놓 받 닫 열 앉 찍 심 담 넣 접 벗 뽑 쌓 밀 잡아먹 빚 묶 안 삶 넘 참 뱉".split()
fresh = "--fresh" in sys.argv
supplement = "--supplement" in sys.argv
if supplement:
    verbs = "뒤집 엮 껴입 내뱉 넘겨짚 들이받".split()
if fresh:
    verbs = "닦 맡 막 박 삼 꺾 뜯 뚫 덮 엎 얻 적 끊 업 뻗 집 짚 신 씹 익 움직 섞 붙 쫓 좇 헛짚 끌어안 붙잡 되찾 짓밟".split()
for stem in verbs:
    lemma = stem+"다"
    past = "았" if stem[-1] in "잡찾놓받닫앉담뽑쌓안삶참" else "었"
    if fresh:
        past = "았" if stem[-1] in "닦맡막박삼잡쫓좇안찾밟" else "었"
    form = stem+past+"다"
    key = "ending.past + ending.final-da"
    case("inflection", True, lemma, "어제 "+form+".", form, ["-었-", "-다"], "-시-", key)
    case("coordinates", True, lemma, "어제 "+form+".", form, [past, "다"], "shared", key)
    present = {"울":"우","열":"여","밀":"미"}.get(stem,stem)+"는"
    case("inflection", False, lemma, present+" 중이다.", present, "adnominal", "-었-", "ending.present-adnominal")
    shared = {"울":"우","열":"여","밀":"미"}.get(stem,stem)+("" if stem in ("울","열","밀") else "으")+"셨다"
    case("coordinates", False, lemma, "어제 "+shared+".", shared, ["셨","셨","다"], "exact-prefinals", "ending.honorific + ending.past")
    for ending, following, aux in [("고","있었다","있다"),("지","않았다","않다")]:
        host = stem+ending
        case("auxiliary",True,lemma,host+" "+following+".",host,aux,"host-past","krdict-auxiliary-frames")
        other = "쉬지 않았다" if aux=="않다" else "쉬고 있었다"
        case("auxiliary",False,lemma,stem+"고 "+other+".",stem+"고",[],aux,"인접 숙주 쉬다")

for lemma,form,change in [("듣다","들었다","d-to-l"),("짓다","지었다","drop-s"),("보다","봤다","contraction.o-a")]:
    case("change",True,lemma,form+".",form,change,"host-regular","alternations + contractions")
    case("change",False,lemma,lemma[:-1]+"고 있다.",lemma[:-1]+"고",[],change,"ending.connective-go")

for lemma, host, following, aux in [
    ("열다","열어","봤다","보다"),("먹다","먹어","봤다","보다"),
    ("앉다","앉아","있었다","있다"),("눕다","누워","있었다","있다")]:
    case("auxiliary",True,lemma,host+" "+following+".",host,aux,"host-past","krdict-auxiliary-frames")

table=Path("data/rules/compound-verbs.rs").read_text()
for whole in "갈아매다 갉아먹다 감싸안다 감아올리다 거두어들이다 건네받다 걸려들다 고쳐먹다 고해바치다 골라잡다 곯아떨어지다 구워삶다 굴러다니다 귀담아듣다 긁어내리다 기대서다 기어다니다 깎아내리다 깔아뭉개다 꿇어앉다 끌어내리다 끓어넘치다 낚아채다 날아내리다 남아돌다 내려디디다 넘겨받다 넘쳐흐르다 녹아내리다 달려들다".split():
    first, link = re.search(r'Compound::new\("([^"]+)", "([^"]+)", "'+whole+'"',table).groups()
    case("compound",True,first,whole+".",whole,[first,link,whole],"whole","compound-verbs")
    case("compound",False,whole,whole+".",whole,[first,link,whole],"verified-first","compound-verbs")
if fresh:
    rows = [row for row in rows if row["axis"] in ("inflection","coordinates","auxiliary") and row["query"][2:-1] in verbs]
    for whole in "뜯어읽다 막아서다 말라붙다 말려들다 말아먹다 맞받아치다 맞아떨어지다 매달다 먹혀들다 메어꽂다 모여들다 몰라보다 몰려들다 몰아붙이다 물러서다 미어터지다 밀려들다 바꿔치다 바라보다 발라내다 밝혀지다 배어들다 버려두다 벌어들이다 부둥켜안다 불러들이다 불어넣다 붙어살다 비켜서다 빨아들이다".split():
        first, link = re.search(r'Compound::new\("([^"]+)", "([^"]+)", "'+whole+'"',table).groups()
        case("compound",True,first,whole+".",whole,[first,link,whole],"whole","compound-verbs")
        case("compound",False,whole,whole+".",whole,[first,link,whole],"verified-first","compound-verbs")
if supplement:
    rows = [r for r in rows if r["axis"] in ("inflection","coordinates","auxiliary") and r["query"][2:-1] in verbs]
for row in rows:
    print(json.dumps(row,ensure_ascii=False,sort_keys=True))
