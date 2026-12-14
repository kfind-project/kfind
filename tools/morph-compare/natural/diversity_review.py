"""동결 표본의 자체 판정과 독립 검수지를 검색 결과와 분리한다."""
import json
from collections import Counter

from corpus import WORK, sha256
from diversity import INTERNAL, WORD
from freeze import atom

DIGEST = "c6754683f1f0a179d4a3053fe00973677bcac9c15e5c1e6370008c336616e16a"

# 조사 뒤 명사구를 지시하는 관형사, 열거를 받는 관형사, 감탄사.
SEPARATE = set("""
9197857 8482606 9453672 9831904 9619585 9993448 5529505 9578236 9285817
10139006 8369254 7652849 9647247 9271263 9536763 9820975 3239432 6487143
9131298 4535059 8725770 3087268 8035634
""".split())
UNCERTAIN = {"8581436", "8834241", "8935844", "10247461"}
RIVALS = {
    "9220244": "독립 용언",
    "9844941": "보조 용언 해석 가능",
    "6976582": "붙여 쓴 복합 용언 내부",
    "7650105": "완결 활용의 초성 교체",
    "9743409": "완결 활용의 초성 교체",
    "7658312": "완결 활용의 높임 교체",
    "6695580": "주격 조사와 후행 용언 일부의 결합",
}


def inventory():
    path = WORK / "diversity.jsonl"
    if sha256(path) != DIGEST:
        raise ValueError("validation digest")
    return list(map(json.loads, path.read_text().splitlines()))


def review(doc):
    row, = doc["cases"]
    key, text = doc["location"], doc["text"]
    if doc["error"] == "particle" and doc["version"] == "original":
        if key in SEPARATE:
            target, = row["gold"]
            part, = target["atoms"]
            return "독립 어절", [dict(target, span=part["core"],
                                   atoms=[dict(part, token=part["core"])])]
        if key in UNCERTAIN:
            return "분리 미판정", row["gold"]
        return "조사 분리", row["gold"]
    if doc["error"] == "compound":
        word = row["reason"].split()[0]
        lemma = INTERNAL[word]
        if word == "줄거리":
            return "거리의 독립성 미판정", []
        if word in ("완성도", "몰입도"):
            return "정도 접미사와 보조사 경쟁", []
        match, = (m for m in WORD.finditer(text) if m[1] == word)
        start = match.start() + word.index(lemma)
        end = start + len(lemma)
        part = atom(text, start, end, match.end() if end == match.end(1) else end, lemma)
        if word.startswith("여"):
            kind = "접두 요소 뒤 명사"
        elif word in ("영상미", "예고편", "등장인물"):
            kind = "복합명사 성분"
        else:
            kind = "접미 요소 앞 명사"
    elif doc["error"] == "contrast":
        if key != "9220244":
            return RIVALS.get(key, "조사 동형 대조"), []
        start = text.index("갑니다")
        part = atom(text, start, start + 1, start + 3, "가다", "verb")
        kind = RIVALS[key]
    else:
        return "자동", row["gold"]
    return kind, [dict(span=part["token"], atoms=[part], fragments=[])]


if __name__ == "__main__":
    counts = Counter()
    with (WORK / "diversity-blind.jsonl").open("w") as blind, (
        WORK / "diversity-self.jsonl"
    ).open("w") as reviewed:
        for doc in inventory():
            if doc["version"] != "original":
                continue
            row, = doc["cases"]
            item = dict(document=doc["document"], text=doc["text"], query=row["query"])
            print(json.dumps(item, ensure_ascii=False), file=blind)
            kind, gold = review(doc)
            counts[kind] += 1
            print(json.dumps(dict(document=doc["document"], kind=kind, gold=gold),
                             ensure_ascii=False), file=reviewed)
    print(counts)
