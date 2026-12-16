"""관계 판정 이력과 특정 입력의 기대 범위를 분리한다."""
from collections import defaultdict
from hashlib import sha256
from pathlib import Path
import re

from freeze import read

BASE = Path(__file__).resolve().parent.parent
RULES = BASE.parents[2] / "data/rules"
REPORT = "docs/benchmarks/2026-12-16-compound-natural-precision.md"


def key(row):
    return tuple(row[f] for f in ("whole", "first", "link", "head"))


def relation_id(k):
    return sha256(("kfind-1335-v1/" + "/".join(k)).encode()).hexdigest()[:16]


def unique(rows):
    result = {}
    for row in rows:
        k = key(row)
        if k in result or not all(k) or k[0] != k[2] + k[3]:
            raise ValueError(("중복 또는 분할 오류", k))
        result[k] = row
    return result


def check(actual, expected):
    if actual != expected:
        raise ValueError(("원장 불일치", actual, expected))


def reviews():
    initial = unique(r for name in ("review-1335", "missing-vv-98")
                     for r in read(BASE / f"audit1335/{name}.tsv"))
    population = unique(read(BASE / "audit1335/population.tsv"))
    check(initial.keys(), population.keys())
    for k, r in initial.items():
        check((r["id"], population[k]["id"]), (relation_id(k),) * 2)
    second = unique(r for name in ("reclassification", "additional")
                    for r in read(BASE / f"reclass/{name}.tsv"))
    check({k for k, r in second.items() if r["group"] in ("A", "B")},
          {k for k, r in initial.items() if r["label"] == "근거부족" or r["split"] == "missing"})
    for k in initial.keys() & second.keys():
        check(initial[k]["id"], second[k]["id"])
    final = unique(read(BASE / "precision/ledger.tsv"))
    cards = unique(read(BASE / "precision/B.tsv"))
    check(final.keys(), cards.keys())
    for n, ((k, card), reading) in enumerate(zip(
            cards.items(), read(BASE / "precision/reading.tsv"), strict=True), 1):
        row = final[k]
        check((row["n"], reading["n"], row["id"], card["id"], row["blind"], row["old"]),
              (str(n), str(n), second[k]["id"], second[k]["id"], reading["label"],
               second[k]["label"]))
    return initial, second, final


def approvals(second, final):
    approved = defaultdict(list)
    for name in ("reviewed", "reclassified"):
        for k, row in unique(read(RULES / f"compound-{name}.tsv")).items():
            check(row["id"], second[k]["id"] if name == "reclassified" else relation_id(k))
            approved[k].append(name)
    lookup = {r["id"]: k for k, r in final.items()}
    check(len(lookup), len(final))
    for r in read(RULES / "compound-reassessed.tsv"):
        k = lookup[r["id"]]
        check(k[0], r["whole"])
        check(final[k]["verdict"], "성립")
        approved[k].append("reassessed")
    for name in ("compound-verbs.tsv", "compound-heads.tsv"):
        for r in read(RULES / name):
            approved[r["link"] + r["head"], r["first"], r["link"], r["head"]].append(r["group"])
    return approved


def active_keys():
    source = (RULES / "compound-verbs.rs").read_text()
    entries = re.findall(r'Compound::\w+\("(.+?)", "(.+?)", "(.+?)",', source)
    result = unique(dict(whole=w, first=f, link=l, head=w[len(l):]) for f, l, w in entries)
    check(len(result), int(re.search(r"\[Compound; (\d+)\]", source)[1]))
    return result.keys()


def compare_inputs(label, signs):
    # 특정 입력의 기대값과 관계 판정이 갈리면 양쪽을 보존하고 검토 대상으로 표시한다.
    if label in ("성립", "불성립"):
        signs = signs | {label}
    if len(signs) > 1:
        return "충돌"
    if label == "미연결" and signs:
        return "독립입력" + next(iter(signs))
    return label


def resolve(label, alternatives):
    labels = {r["label"] for r in alternatives}
    if label:
        labels.add(label)
    if len(labels - {"근거부족"}) > 1:
        return "충돌"
    return label or next(iter(labels - {"근거부족"}), "근거부족" if labels else "미연결")


FIELDS = ("id group original reclassified reading verdict report alternativeParents "
          "alternativeLabels approval active_explicit fixedInputs label rationale")


def history(candidates):
    initial, second, final = reviews()
    approved = approvals(second, final)
    active = active_keys()
    alternatives = defaultdict(list)
    parents = {r["id"]: k for k, r in second.items()}
    for row in read(BASE / "reclass/alternatives.tsv"):
        k = key(row)
        check(row["id"], relation_id(k))
        check(parents[row["parent"]][0], k[0])
        if row["label"] != "어간 병렬":
            check(k[0], k[2] + k[3])
        alternatives[k].append(row)
    fixed = defaultdict(list)
    for name in ("compound-gold", "compound-nouns", "generalization/causes"):
        for k, r in unique(read(BASE / f"{name}.tsv")).items():
            fixed[k].append(f'{name}:{r["input"]}:{r["expected"]}')
    check((initial.keys() | second.keys() | fixed.keys()) - candidates, set())
    for k in candidates:
        old, revised, last = (source.get(k, {}) for source in (initial, second, final))
        alt = alternatives[k]
        label = last.get("verdict") or revised.get("label") or old.get("label")
        reason = last.get("reason") or revised.get("rationale") or old.get("rationale")
        change = last and last["blind"] != last["verdict"]
        group = ("98" if old.get("split") == "missing" else "1335") if old else revised.get("group", "-")
        yield k, (relation_id(k), group, old.get("label", "-"), revised.get("label", "-"),
                  last.get("blind", "-"), last.get("verdict", "-"), REPORT if change else "-",
                  ",".join(r["parent"] for r in alt) or "-", ",".join(r["label"] for r in alt) or "-",
                  ",".join(approved[k]) or "-", int(k in active), "|".join(fixed[k]) or "-",
                  resolve(label, alt), reason or "-")
