"""표제어 경계와 생성한 연결형의 역색인을 결합한다."""
import csv
import hashlib
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

from compound_sources import write_table


def read(path):
    with path.open(encoding="utf8") as stream:
        yield from csv.DictReader(stream, delimiter="\t")


def split(word, known):
    if word in known:
        return "dev"
    if word.endswith(("오다", "가다")):
        return "family"
    digest = hashlib.sha256(("compound-1716/"+word).encode()).digest()
    return "blind" if digest[0] < 128 else "dev"


def mine(out):
    words = defaultdict(set)
    boundaries = defaultdict(set)
    explicit = defaultdict(set)
    for r in read(out/"evidence.tsv"):
        word, source = r["lemma"], r["source"]
        if not re.fullmatch("[가-힣]+다", word):
            continue
        words[word].add(source)
        if "-" in r["raw"]:
            link = r["raw"].split("-")[0]
            boundaries[word].add(link)
            if r["roots"]:
                first, _, head = r["roots"].split("+")
                if link+head+"다" == word:
                    explicit[word, first+"다", link, head+"다"].add(source)
    index = defaultdict(lambda: defaultdict(set))
    forms = defaultdict(set)
    for r in read(out/"forms.tsv"):
        if "honorific" in r["rules"]:
            continue
        lemma, surface = r["lemma"], r["surface"]
        forms[lemma].add((r["state"], surface))
        if r["state"] == "AOrEo":
            index[surface][lemma].add(r["class"]+":"+r["rules"])
    vv = {w[:-1] for w in words if "mecab" in words[w]}
    naive = {(w+"다", w[:i]+"다", w[:i+1], w[i+1:]+"다")
             for w in vv for i in range(1, len(w)-1)
             if w[i] in "아어" and w[:i] in vv and w[i+1:] in vv}
    observed = {r["whole"] for r in read(Path("tools/morph-compare/predicates/observed.tsv"))}
    print("naive", len(vv), len(naive), len({k[0] for k in naive}), len({k[0] for k in naive}-observed))
    old = {(r["link"]+r["head"],r["first"],r["link"],r["head"])
           for r in read(Path("data/rules/compound-verbs.tsv")) if r["group"] == "1716"}
    known = observed | set("갈아입다 갈아타다 갈아엎다 감아올리다 긁어모으다 기어오르다 알아듣다 들어맞다 받아쓰다 손쓰다 악쓰다 못쓰다 집어내리다".split())
    rules = {}
    for word in words:
        for i in range(1, len(word)-1):
            link, head = word[:i], word[i:]
            if head in words and link in index:
                for first, paths in index[link].items():
                    rules[word, first, link, head] = ",".join(sorted(paths))
    keys = naive | rules.keys() | explicit.keys()
    supported = {r["lemma"] for r in read(out/"whole-vv.tsv")}
    alternatives = Counter(k[0] for k in keys)
    rows = []
    for key in keys:
        word, first, link, head = key
        common = sorted(s+"다" for state,s in forms[word]
                        if state == "Past" and s.startswith(link) and (state,s[len(link):]) in forms[head])
        rows.append((*key,len(link),"VV+EC+VV",",".join(sorted(words[word])),
                     ",".join(sorted(explicit.get(key,()))),rules.get(key,""),key in naive,
                     link in boundaries[word],",".join(common),alternatives[word],
                     first in alternatives or head in alternatives,key in old,split(word, known),word in supported))
    print("A B union C old", len(explicit), len(rules), len(keys),
          len(keys-rules.keys()-explicit.keys()), len(old & rules.keys()))
    write_table(out/"candidates.tsv",
                "whole first link head offset pos sources direct rules naive boundary past alternatives nested old split runtime", rows)
    write_table(out/"observations.tsv","whole source boundary",
                ((w,",".join(sorted(src)),",".join(sorted(boundaries[w]))) for w,src in words.items()
                 if w not in alternatives and ("mecab" in src or boundaries[w])))


if __name__ == "__main__":
    mine(Path(sys.argv[1]))
