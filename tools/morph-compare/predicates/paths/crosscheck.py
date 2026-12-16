"""기존 대조의 선정 근거, 질의 계획, 실제 반환을 같은 키로 묶는다."""
from collections import Counter, defaultdict
import csv
from pathlib import Path

from freeze import read, sha, write
from history import FIELDS, history, key, unique
from restore import HERE, OUT, ROOT


def sources():
    for name, folder in (("main", ROOT.parent / "grammar"),
                         ("fresh", ROOT.parent / "grammar/fresh"),
                         ("sealed", ROOT / "sealed"), ("reserve", ROOT / "reserve")):
        for row in read(folder / "gold.tsv"):
            if row["expected"] == "-":
                key = "/".join(row[f] for f in ("line", "query", "start", "end"))
                yield (name, key, row["query"]), (row["surface"], row["surface"])
    gold = list(read(HERE.parent / "precision/gold.tsv"))
    spans = {r["card"]: r["expected"] for r in gold if r["role"] in ("W", "U")}
    lines = (ROOT.parent / "precision/gold.txt").read_text().splitlines()
    for row in gold:
        if row["expected"] == "-":
            text = lines[int(row["line"]) - 1]
            assert sha(text) == row["hash"]
            start, end = map(int, spans[row["card"]].split("-"))
            surface = text.encode()[start:end].decode()
            yield ("compound", row["card"], row["query"]), (row["whole"], surface)
    for row in read(OUT / "manual.tsv"):
        key = "/".join(row[f] for f in ("doc", "part", "no"))
        yield ("manual", key, row["no"]), (row["surface"], row["surface"])


def audit():
    controls = {(r["set"], r["target"], r["query"]): r for r in read(OUT / "controls.tsv")}
    targets = dict(sources())
    counts = Counter()
    dictionary = list(read(ROOT / "merged-audit/evaluation.tsv"))
    candidates = list(read(ROOT / "merged-audit/candidates.tsv"))
    for r in read(OUT / "competition.tsv"):
        name, key, q = r["set"], r["key"], r["query"]
        link = head = source = "-"
        if name == "candidate":
            index, form = map(int, key.split("/"))
            item = candidates[index - 1]
            assert item["first"] == q and r["kind"] == "미지정"
            link, head, source = item["link"], item["head"], item["sources"]
            word = item["whole"]
            surface = [word, word[:-1] + "고", *filter(None, item["past"].split(","))][form]
            reason = "연결형 후보"
        elif name == "dictionary":
            item = dictionary[int(key) - 1]
            assert (item["first"], item["expected"], item["after"]) == (
                q, r["expected"], r["got"])
            word, surface, source = item["whole"], item["input"], item["source"]
            reason = item["split"]
        elif name in ("main", "fresh", "sealed", "reserve", "compound", "manual") and r["kind"] == "음성":
            word, surface = targets.pop((name, key, q))
            reason = controls[name, word, q]["reason"]
            counts[name, word, q] += 1
        else:
            continue
        yield (name, key, word, surface, q, reason, r["category"], r["anchors"],
               r["expected"], r["got"], link, head, source)
    assert not targets
    assert counts == {k: int(v["count"]) for k, v in controls.items()}


def candidate_evidence(rows):
    # 관계 판정의 단위는 활용 입력이 아닌 네 성분의 조합이다.
    candidates = unique(read(ROOT / "merged-audit/candidates.tsv"))
    reviewed = dict(history(candidates.keys()))
    stems = defaultdict(set)
    for pos in ("VV", "VX", "VA"):
        with (Path("target/mecab-ko-dic-2.1.1-20180720") / (pos + ".csv")).open() as source:
            for row in csv.reader(source):
                stems[row[0] + "다"].add(row[4])
    forms = defaultdict(list)
    for r in rows:
        if r[0] == "candidate":
            i, j = map(int, r[1].split("/"))
            assert j == len(forms[i])
            forms[i].append(r)
    for i, item in enumerate(candidates.values(), 1):
        group = forms.pop(i)
        identity = key(item)
        surfaces = [item["whole"], item["whole"][:-1] + "고", *filter(None, item["past"].split(","))]
        if [r[3] for r in group] != surfaces or any(
                (r[2], r[4], r[10], r[11]) != identity for r in group):
            raise ValueError((i, identity))
        review = reviewed.pop(identity)
        yield (i, *identity, item["sources"], item["direct"] or "-", item["rules"] or "-",
               ",".join(sorted(stems[item["first"]])) or "-", *review,
               ",".join(r[6] for r in group), "/".join(r[9] for r in group))
    assert not forms and not reviewed


if __name__ == "__main__":
    rows = list(audit())
    write(OUT / "crosscheck.tsv",
          "set key target surface query reason category anchors expected got link head source", rows)
    print(Counter((r[5], r[6], r[9] != "-") for r in rows if r[0] != "manual"))
    evidence = list(candidate_evidence(rows))
    write(OUT / "candidate-evidence.tsv",
          f"index whole first link head sources direct rules mecabStem {FIELDS} categories got",
          evidence)
    print(Counter((r[-4], r[-2].split(",")[0]) for r in evidence))
