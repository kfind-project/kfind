"""잔여 어휘와 문장의 교차 검색을 실행하고 위치별 근거를 보존한다."""
import argparse
from collections import defaultdict
import csv
import hashlib
import io
import json
from pathlib import Path
import subprocess

from predicate_inputs import checked, write, HASHES

REPORT = Path(__file__).resolve().parents[3] / "docs/benchmarks"
STANDARD = "c076df4453ee6bf47cd51e341fc0d0fee3b9ec79b945626a1c0d48adaa502217"
FILES = ("lexicon.bin", "morphology-component-compact.kfc", "predicates.enriched.tsv", "krdict.kfpf")


def resources(directory):
    return {name: hashlib.sha256((directory / name).read_bytes()).hexdigest() for name in FILES}


def queries(audit):
    hold = set()
    for name, field in (("p0", "처분"), ("p1", "판정")):
        with (REPORT / f"2026-12-20-pos-{name}.tsv").open(encoding="utf-8") as source:
            hold.update(r["원형"] for r in csv.DictReader(source, delimiter="\t") if r[field] == "보류")
    for r in csv.DictReader(io.StringIO(audit.decode("utf-8-sig")), delimiter="\t"):
        residual = (r["verdict"] in ("미확인", "비일반")
                    and r["action"] not in ("P1-활용충돌", "검사-표기"))
        if (r["source"] in ("VV.csv", "VA.csv") and r["rule"] == "keep"
                and (residual or r["lemma"] in hold)):
            yield [r["source"] + "#" + r["line"], r["lemma"], r["raw_pos"]]


def documents(directory):
    sources = defaultdict(set)
    for name in ("ud", "standard", "reviews"):
        path = directory / (name + ".jsonl")
        data = path.read_bytes()
        digest = STANDARD if name == "standard" else HASHES[name]
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"{name} SHA-256 불일치")
        for row in map(json.loads, data.splitlines()):
            if name == "reviews":
                key = "cards:" + row["original"]["doc"]
            elif name == "ud":
                key = f'ud:{row["group"]}:{row["id"]}'
            else:
                key = f'standard:{row["id"]}'
            sources[row["text"]].add(key)
    for i, text in enumerate(sorted(sources)):
        yield dict(index=i, text=text, ids=sorted(sources[text]))


def query_modes(rows):
    modes = {}
    for source, word, pos in rows:
        prefix = {"VA": "adj:", "VV": "v:"}[pos]
        for mode, query in (("auto", word), ("forced", prefix + word)):
            if (source, query) in modes:
                raise ValueError(f"중복 질의 {source} {query}")
            modes[source, query] = mode
    return modes


def positions(lines, modes):
    auto, tagged = set(), set()
    for source, query, index, spans, progress in lines:
        if progress != ("SearchProgress { enumeration: Complete, verification: Complete, "
                        "precision_profile: None, presentation_limited: false }"):
            raise ValueError((source, query, index, progress))
        group = tagged if modes[source, query] == "forced" else auto
        group.update((source, index, start, end) for start, end in spans)
    return auto, tagged


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audit", type=Path)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("resources")
    parser.add_argument("output", type=Path)
    parser.add_argument("--upgrade", default="target/upgrade")
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True, exist_ok=False)
    words = out / "queries.jsonl"
    texts = out / "documents.jsonl"
    raw = out / "hits.jsonl"
    write(words, queries(checked(args.audit, "audit")))
    write(texts, documents(args.inputs))
    write(out / "resources.json", [resources(Path(args.resources))])
    with texts.open("rb") as src, raw.open("xb") as dest:
        subprocess.run([args.upgrade, args.resources, "residual", words, out / "routes.jsonl"],
                       stdin=src, stdout=dest, check=True)
    data = raw.read_bytes()
    rows = data.splitlines()
    modes = query_modes(map(json.loads, words.read_bytes().splitlines()))
    auto, tagged = positions(map(json.loads, rows), modes)
    print(hashlib.sha256(data).hexdigest(), len(rows), len({k[0] for k in auto | tagged}))
    print("자동, 지정, 공통, 자동 전용, 지정 전용",
          len(auto), len(tagged), len(auto & tagged), len(auto - tagged), len(tagged - auto))


if __name__ == "__main__":
    main()
