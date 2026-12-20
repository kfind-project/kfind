"""고정 원천에서 어미 결합과 활용형을 탐색한다. 결과는 승인표와 구분한다."""
from collections import Counter, defaultdict
import csv
import hashlib
import json
from pathlib import Path
import sys
import unicodedata

from auto_review import cases


def detect(directory, audit, cache):
    if hashlib.sha256(audit.read_bytes()).hexdigest() != "b4fe44e524c22baa6c5e5d98a6cc28f249e18dbd6204d8f5cba287eacd5e480e":
        raise ValueError("원장 불일치")
    with audit.open(encoding="utf-8-sig") as f:
        history = {r["source"] + "#" + r["line"]: r
                   for r in csv.DictReader(f, delimiter="\t")}
    known = defaultdict(list)
    for name, checksum in [
        ("krdict", "38a5d4ae8474d48bd70c5a4c419527b22a5007426fd13e7d62bce360f3e39c84"),
        ("stdict", "6feb656dbe91dcb78b1d6cd90aa646331d3ef546b93fad24a49bfdd766c90d05"),
        ("opendict", "26c6ba7e13da0ab663e0505472854dce8d40993b15d7c75432af2d468b22686d"),
    ]:
        data = (cache / (name + ".json")).read_bytes()
        if hashlib.sha256(data).hexdigest() != checksum:
            raise ValueError(name)
        for row in json.loads(data):
            known[row[0]].append(row)

    def source(name):
        with (directory / (name + ".csv")).open() as f:
            yield from enumerate(csv.reader(f), 1)

    stems = defaultdict(list)
    for tag in ["VV", "VA"]:
        for number, fields in source(tag):
            key = f"{tag}.csv#{number}"
            if fields[0] != history[key]["surface"] or fields[4] != tag:
                raise ValueError(key)
            stems[fields[0]].append(key)
    rivals = defaultdict(list)
    for i, fields in source("Inflect"):
        stem, start, end, analysis = fields[0], fields[9], fields[10], fields[-1]
        if stem not in stems or start not in ("VV", "VA") or analysis.startswith(stem + "/"):
            continue
        root = analysis.split("/")[0]
        if (end in ("EC", "EF", "EP", "ETM", "ETN") or
                (start == end == "VA" and unicodedata.normalize("NFD", root)
                 == unicodedata.normalize("NFD", stem) + "\u11c2")):
            rivals[stem].append([i, analysis])
    prefinals = {r[0] for _, r in source("EP")}
    reviewed = {s: (word, rival) for (s, word, _), rival, _ in cases()}
    found = set()
    stats = Counter()
    for stem, keys in stems.items():
        if (stem not in rivals and stem not in prefinals and not
                (stem.endswith(("었", "았", "였", "으", "어", "아")) and stem[:-1] in stems)):
            continue
        for key in keys:
            r = history[key]
            word = r["lemma"]
            matches = [x for x in known[word] if x[1] == r["raw_pos"]]
            if key in reviewed:
                lemma, rival = reviewed[key]
                if lemma != word or known[word] or not known[rival]:
                    raise ValueError((key, word))
                found.add(key)
                status = "자동 제한"
            elif r["rule"] != "keep":
                status = "기존 교정"
            elif matches:
                status = "동일 품사 대조"
            else:
                status = "별도 검토"
            stats[status] += 1
            print(json.dumps([key, word, status, rivals[stem], known[word]], ensure_ascii=False))
    if found != reviewed.keys():
        raise ValueError(reviewed.keys() - found)
    print(sum(map(len, stems.values())), stats, file=sys.stderr)


if __name__ == "__main__":
    detect(*map(Path, sys.argv[1:]))
