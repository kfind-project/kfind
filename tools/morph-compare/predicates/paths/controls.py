"""기존 선주석 대조쌍의 구성 근거를 반환과 분리해 기록한다."""
from collections import Counter

from freeze import read, write
from restore import ROOT, OUT, HERE

# 표면형마다 원래 음성 질의가 하나인 grammar/gold.py와 수기 표의 자체 검토다.
GROUPS = {
    "활용 교체": "걸고 걷고 살고 들고 들어가서 들어오는 떠서 지은",
    "파생 대조": "걸었다 돌아가는 알아보고 돌아왔다 알아야 먹는 보는 먹이고 보았다 피며 익는다",
    "성분 경계": (
        "받아들여 받아들인 올라가는 지켜보고 지키는 잡고 미루고 도망치는 부르는 기다리는 "
        "쫓기는 걸리는 밀리는 팔리는 끌리는 풀리는 열리는 뽑히는 살려 나라의 사람을 사람이"
    ),
    "표기 유사": (
        "내려가는 가는 주는 사는 나는 받는 보이는 쓰는 읽는 있는 없는 하던 하고 한다 했지만 "
        "막고 찾아 만들어 보고 울고 잃고 끊고 밟고 갚아 가르치는 들은 밀려 앉아 보여 죽이는 "
        "알려 남겨 맡겨 놓고 나가는 해주세요 해주시는 해보니 해주신 모두 모든 학교에 합니다 "
        "본다 심은 나눈다 되는 하는 들려오는 받는다 하면"
    ),
}
types = {word: name for name, words in GROUPS.items() for word in words.split()}


def rows():
    for name, folder in (("main", ROOT.parent / "grammar"),
                         ("fresh", ROOT.parent / "grammar/fresh"),
                         ("sealed", ROOT / "sealed"), ("reserve", ROOT / "reserve")):
        for r in read(folder / "gold.tsv"):
            if r["expected"] == "-":
                yield name, r["surface"], r["query"], types[r["surface"]]
    for r in read(OUT / "manual.tsv"):
        yield "manual", r["surface"], r["no"], types[r["surface"]]
    for r in read(HERE.parent / "precision/gold.tsv"):
        if r["expected"] != "-":
            continue
        whole, q = r["whole"], r["query"]
        if r["role"] == "UN":
            reason = "파생 대조" if q.endswith("되다") else "표기 유사"
        elif (whole, q) in {("물려받다", "물러서다"), ("넘어서다", "넘겨주다"),
                           ("살펴보다", "살리다"), ("나오다", "내오다")}:
            reason = "표기 유사"
        elif whole.startswith(q[:-1]) or q.startswith(whole[:-1]):
            reason = "어간 포함"
        elif (whole, q) in {("뛰어들다", "들어서다"), ("살아남다", "남기다")}:
            reason = "성분 경계"
        else:
            reason = "합성 성분 대조"
        yield "compound", whole, q, reason


if __name__ == "__main__":
    counts = Counter(rows())
    totals = Counter()
    for (name, _, _, reason), n in counts.items():
        totals[name, reason] += n
    print(totals)
    write(OUT / "controls.tsv", "set target query reason count",
          ((*key, n) for key, n in sorted(counts.items())))
    # 원본 gold.tsv는 보존하고 검토용 분모와 제외 사유를 분리한다.
    reasons = {(r["doc"], r["part"], r["no"]): types[r["surface"]]
               for r in read(OUT / "manual.tsv")}
    reviewed = []
    for r in read(OUT / "gold.tsv"):
        reason = "양성" if r["expected"] != "-" else reasons[r["doc"], r["part"], r["query"]]
        reviewed.append((*r.values(), reason, int(reason != "표기 유사")))
    write(OUT / "reviewed.tsv", "group doc part hash query a b expected reason include", reviewed)
