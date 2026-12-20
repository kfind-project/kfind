"""검토 대상의 실제 원천, 같은 어간으로 시작하는 활용, 사전 근거와 검색을 대조한다."""
from collections import defaultdict
from contextlib import redirect_stdout
import csv
from io import StringIO
import json
from pathlib import Path
import sys

from auto_review import REPORT
from auto_sources import detect
from followup import run

L1 = {
    "VV": [15, 81, 316, 497, 663, 1234, 1755, 1766, 2716, 2783, 3020, 3094,
           3108, 3595, 3764, 6073, 6126],
    "VA": [87, 477, 793, 869, 1472, 1815, 1927, 1944, 1970],
}
P0 = {"VV": [628, 1199, 2337, 2491, 3002, 3096, 3208, 4213, 4424],
      "VA": [309, 345, 2026, 2040, 2128]}
LINKS = {4137, 37396, 13748, 13754, 13756, 13762, 13764, 13768, 13772, 14617, 17845, 26488}


def identifiers(table):
    return {f"{pos}.csv#{n}" for pos, numbers in table.items() for n in numbers}


def read(name):
    with (REPORT / ("2026-12-20-" + name + ".tsv")).open() as f:
        yield from csv.DictReader(f, delimiter="\t")


def collect(source, audit, cache):
    raw = StringIO()
    with redirect_stdout(raw):
        detect(source, audit, cache)
    active = {key: [lemma, tag, competing] for key, lemma, tag, competing, _ in
              map(json.loads, raw.getvalue().splitlines()) if tag == "별도 검토"}
    p0 = {r["원천"]: r["원형"] for r in read("pos-p0") if r["처분"] == "보류"}
    p1 = {r["원천"]: r["원형"] for r in read("pos-p1") if r["판정"] == "보류"}
    links = {int(r["행"]): r for r in read("pos-inflect") if r["처분"] == "보류"}
    if (set(active) != identifiers(L1) or set(p0) != identifiers(P0) or set(links) != LINKS
            or set(p1) != {"K600818", "K601541", "K67414", "O298431:1"}):
        raise ValueError("보류 원천 누락")
    records = {}
    for pos in ["VV", "VA"]:
        with (source / (pos + ".csv")).open() as f:
            for n, row in enumerate(csv.reader(f), 1):
                key = f"{pos}.csv#{n}"
                if key in active or key in p0:
                    records[key] = row
    words = {key: r[0] for key, r in active.items()} | p0 | p1
    for row in read("compound-review"):
        if row["ID"] in ("P3462", "P10074"):
            words[row["ID"]] = row["질의"]
    words.update({"P3462/선행": "두르다", "P10074/선행": "진대다"})
    if len(words) != 48:
        raise ValueError(words)
    forms = defaultdict(list)
    targets = set(words.values())
    with (source / "Inflect.csv").open() as f:
        for n, row in enumerate(csv.reader(f), 1):
            lemma = row[-1].split("/")[0] + "다"
            if n in links and (lemma not in p0.values() or row[0] != links[n]["표면형"]
                               or row[-1] != links[n]["분해"]):
                raise ValueError(n)
            if lemma in targets and row[9] in ("VV", "VA"):
                forms[lemma].append([n, row[0], row[-1]])
    entries = defaultdict(list)
    for name in ["krdict", "stdict", "opendict"]:
        for row in json.loads((cache / (name + ".json")).read_bytes()):
            if row[0] in targets:
                entries[row[0]].append(row)
    for key, word in words.items():
        yield key, word, records.get(key), active.get(key), forms[word], entries[word]


def main():
    source, audit, cache, baseline, candidate, resources, out = map(Path, sys.argv[1:])
    out.mkdir()
    probes = []
    with (out / "sources.jsonl").open("x") as f:
        for record in collect(source, audit, cache):
            key, word, _, _, forms, entries = record
            print(json.dumps(record, ensure_ascii=False), file=f)
            stem = word[:-1]
            items = [word, stem + "는", stem + "은", stem + "고", stem + "니까",
                     *[r[1] for r in forms], *[v for r in entries for v in r[5]]]
            for prefix in ["", "v:", "adj:"]:
                probes.append(dict(index=key + "/" + prefix, query=prefix + word,
                                   text=" ".join(dict.fromkeys(items))))
    for name, version in [("S", baseline), ("F", candidate)]:
        run(version, resources, out / name, probes)
    def stable(path):
        with path.open() as f:
            return [row[:-1] for row in map(json.loads, f)]
    if stable(out / "S") != stable(out / "F"):
        raise ValueError("원천 대조 결과 변경")


if __name__ == "__main__":
    main()
