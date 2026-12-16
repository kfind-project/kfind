"""엔진 결과와 예측을 제외한 원천 대조표를 50개씩 만든다."""
import re
import sys
from collections import defaultdict
from pathlib import Path

from compound_population import TABLE, D, key, read, rank, write_table

HEADER = "id whole first link head source_ids boundary first_ids head_ids support classes alternative samples"


def clean(row):
    return row["raw"].rstrip("0123456789")


def index(source, general):
    sources = defaultdict(list)
    forms = defaultdict(lambda: defaultdict(lambda: defaultdict(set)))
    for r in read(source / "evidence.tsv"):
        if r["status"] == "일반어":
            sources[r["lemma"]].append(r)
    for r in read(general / "forms/complete.tsv"):
        forms[r["lemma"]][r["class"]][r["state"]].add(r["surface"])
    return sources, forms


def draw(k, sources, forms, aux, segments):
    w, f, l, h = k
    boundary = l + "-" + h
    exact = [r for r in sources[w] if r["source"] == "stdict" and clean(r) == boundary]
    def ids(rows):
        return ",".join(sorted({r["source"] + ":" + r["id"] for r in rows})) or "-"
    def given(r):
        return set(r["forms"].split(",")) - {""}
    def links(lemma, left):
        return [r for r in sources[lemma] if left in given(r)]
    first = links(f, l)
    whole_links = set().union(*(given(r) for r in exact))
    matched = {}
    heads = []
    for c, states in forms[w].items():
        for suffix in forms[h].values():
            shared = {s: states[s] & {l + x for x in suffix[s]} for s in ("base", "link", "past", "modifier")}
            if not all(shared.values()):
                continue
            for link in sorted(shared["link"]):
                records = links(h, link[len(l):])
                if records and link in whole_links:
                    heads.extend(records)
                    matched[c] = [w, link, min(shared["past"]), min(shared["modifier"]), w[:-1]+"고"]
    rivals = sorted({s for s in segments[l] if s != f})
    risk = []
    if rivals:
        risk.append("동형:" + ",".join(rivals))
    if h in aux:
        risk.append("보조")
    if l == f[:-1]:
        risk.append("무표")
    if any(clean(r) != boundary and r["source"] != "krdict" for r in sources[w]):
        risk.append("경계경쟁")
    if any("-" in clean(r) for r in sources[f]+sources[h]):
        risk.append("중첩")
    if any(r["history"] == "True" for r in exact):
        risk.append("역사")
    return (ids(exact), boundary, ids(first), ids(heads), ids(sources[w]),
            ",".join(sorted(matched)) or "-", "/".join(risk) or "단일",
            ",".join(next(iter(matched.values()), [])) or "-")


def cards(source, general, out, mode):
    sources, forms = index(source, general)
    aux = {r["surface"]+"다" for r in read(source / "segments.tsv") if r["file"] == "VX"}
    segments = defaultdict(set)
    for lemma, classes in forms.items():
        if sources[lemma]:
            for states in classes.values():
                for link in states["link"]:
                    segments[link].add(lemma)
    rows = [r for r in read(TABLE/"population.tsv")
            if (r["split"] if r["split"] != "seen" else "dev") == mode]
    rows.sort(key=key)
    for start in range(0, len(rows), 50):
        batch = rows[start:start+50]
        data = [(r["id"], *key(r), *draw(key(r), sources, forms, aux, segments)) for r in batch]
        if len(set(data)) != len(batch) or any(x[5] == "-" for x in data):
            raise ValueError(start)
        write_table(out / f"{mode}-{start//50:02}.tsv", HEADER, data)


def fresh(source, corpus, out):
    known = {r["whole"] for r in read(TABLE/"population.tsv") if r["split"] in {"seen","dev"}}
    for name in ("observed", "compound-gold", "compound-nouns", "generalization/reserve"):
        known.update(r["whole"] for r in read(D/(name+".tsv")))
    words = {}
    for r in read(source/"evidence.tsv"):
        w = r["lemma"]
        if w not in known and r["status"] == "일반어" and r["source"] == "stdict":
            if re.fullmatch("[가-힣]+-[가-힣]+다", clean(r)) and not w.endswith(("하다","되다","시키다")):
                words.setdefault(w, (clean(r), r["id"]))
    by_link = {surface for r in read(source/"evidence.tsv") if r["status"] == "일반어"
               for surface in r["forms"].split(",") if surface}
    sample = sorted((w for w in words if words[w][0].split("-")[0] in by_link
                     or words[w][0].split("-")[0].endswith(("어","아","여"))), key=rank)[:160]
    write_table(out/"outside.tsv", "whole boundary source", ((w,*words[w]) for w in sample))
    texts = {}
    for line in corpus.read_text().splitlines():
        if line.startswith("# sent_id = "):
            sid = line[12:]
        elif line.startswith("# text = "):
            text = line[9:]
        elif line and line[0].isdigit():
            _, token, analysis, _, pos, *_ = line.split("\t")
            lemma = analysis.split("+")[0]+"다"
            if lemma in words and pos.startswith("VV+") and text.count(token) == 1:
                texts.setdefault(lemma, (sid, token, *words[lemma]))
    write_table(out/"natural.tsv", "whole sid token boundary source",
                ((w,*texts[w]) for w in sorted(texts,key=rank)[:60]))


if __name__ == "__main__":
    if sys.argv[1] == "fresh":
        fresh(*map(Path, sys.argv[2:]))
    else:
        cards(*map(Path, sys.argv[2:]), sys.argv[1])
