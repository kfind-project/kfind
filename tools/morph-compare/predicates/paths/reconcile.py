"""사전별 항목과 과거 검토, 새 빌드의 분석 경로를 관계별로 연결한다."""
from collections import Counter, defaultdict
from hashlib import file_digest
from pathlib import Path
import sys

from freeze import read, write
from history import BASE, RULES, check, compare_inputs, relation_id, unique
from restore import OUT, ROOT

SOURCE = Path("target/compound-audit/run1")
REVIEW = Path("target/generalization/review.tsv")


def independent():
    sources = {}
    for group in ("natural", "outside"):
        for r in read(ROOT / f"independent/{group}.tsv"):
            index = group, r.get("sid", r["whole"]), r.get("token", r["whole"])
            if index in sources:
                raise ValueError(index)
            sources[index] = r
    for r in read(BASE / "audit1335/independent-results.tsv"):
        item = sources.pop((r["group"], r["id"], r["input"]))
        link, head = item["boundary"].split("-", 1)
        yield (item["whole"], r["query"].removeprefix("v:"), link, head), (
            r["group"], r["id"], r["input"], r["expected"], item["source"])
    for r in read(BASE / "generalization/reserve.tsv"):
        if r["expected"] != "?":
            yield (r["whole"], r["first"], r["left"], r["right"]), (
                "reserve", r["whole"], r["whole"], r["expected"], r["source"])


def independent_index(evidence):
    index = defaultdict(set)
    rows = []
    for k, (group, source_id, text, expected, source) in independent():
        check(k[0], k[2] + k[3])
        index[k].add("불성립" if expected == "-" else "성립")
        rows.append((relation_id(k), *k, group, source_id, text, expected, source, int(k in evidence)))
    write(OUT / "independent-check.tsv",
          "id whole first link head group sourceId input expected source linked", rows)
    return index


def records():
    by_lemma = defaultdict(list)
    for r in read(SOURCE / "records.tsv"):
        by_lemma[r["lemma"]].append(":".join(r[f] for f in
            ("source", "source_id", "pos", "lexical_status", "conjugations")))
    return {word: ";".join(values) for word, values in by_lemma.items()}


def reconcile():
    evidence = unique(read(OUT / "candidate-evidence.tsv"))
    old = unique(read(SOURCE / "decisions.tsv"))
    review = unique(read(REVIEW))
    check(old.keys(), evidence.keys())
    check(review.keys(), evidence.keys())
    entries = records()
    tests = independent_index(evidence)
    traces = {}
    for r in read(OUT / "trace-controls.tsv"):
        if r["set"] == "candidate":
            if r["key"] in traces:
                raise ValueError(r["key"])
            traces[r["key"]] = r
    for k, r in evidence.items():
        state = r["label"]
        if state == "미연결":
            if old[k]["status"] == "기각":
                state = "기존기각"
            elif r["approval"] != "-":
                state = "기존승인"
            elif review[k]["verdict"] == "reject-path":
                state = "기계경로기각"
        paths, actual = [], []
        for j, expected in enumerate(r["got"].split("/")):
            t = traces.pop(f'{r["index"]}/{j}')
            check((t["query"], t["old"]), (r["first"], expected))
            paths.append(t["paths"])
            actual.append(t["got"])
        state = compare_inputs(state, tests[k])
        yield (*r.values(), old[k]["status"], old[k]["reason"], review[k]["verdict"],
               review[k]["flags"], *(entries.get(word, "-") for word in (k[0], k[1], k[3])),
               "/".join(paths), "/".join(actual), ",".join(sorted(tests[k])) or "-", state)
    check(len(traces), 0)


def manifest(binary):
    paths = [binary, ROOT / "merged-audit/candidates.tsv", REVIEW,
             ROOT / "independent/natural.tsv", ROOT / "independent/outside.tsv",
             *(SOURCE / f for f in ("sources.json", "decisions.tsv", "records.tsv")),
             *RULES.glob("compound-*"), *BASE.glob("paths/*.py"),
             *BASE.glob("**/*.tsv"), *Path("target/pred-data").glob("*"),
             *OUT.glob("*.tsv")]
    for path in sorted(paths):
        if path.is_file():
            with path.open("rb") as stream:
                yield file_digest(stream, "sha256").hexdigest(), path.relative_to(Path.cwd()) if path.is_relative_to(Path.cwd()) else path


if __name__ == "__main__":
    header = " ".join(next(read(OUT / "candidate-evidence.tsv")))
    rows = list(reconcile())
    write(OUT / "relations.tsv", header + " prior priorReason screening flags wholeIds firstIds "
          "headIds paths actual independent state", rows)
    print(Counter(r[-1] for r in rows))
    write(OUT / "sources.sha256", "sha256 path", manifest(Path(sys.argv[1])))
