"""#1724 원본에서 관계 단위 모집단과 전체어 단위 분할을 고정한다."""
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

from compound_mine import read
from compound_report import key
from compound_sources import write_table

BASE = "7ceb5a8dcd7224823d291da2b667e27d6072a62e"
SEED = "kfind-1335-v1/"
D = Path("tools/morph-compare/predicates")
TABLE = D / "audit1335"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def rank(word):
    return digest((SEED + word).encode())


def flags(row):
    return set(filter(None, row["flags"].split(",")))


def population(source, general, out):
    review = general / "review.tsv"
    if digest(review.read_bytes()) != "16b86567f2dd132a78b3ddc9d6e659489e0c37719bb0990939eb051097379864":
        raise ValueError("검토 원본 해시 불일치")
    rows = list(read(review))
    groups = {
        "aligned": set(), "competition": set(), "extended": set(), "confirmed": set()
    }
    for r in rows:
        f = flags(r)
        k = key(r)
        if k[2] + k[3] != k[0] or len(k[2]) != int(r["offset"]):
            raise ValueError(k)
        if not f.intersection({"link", "boundary", "inflection", "missing-vv"}):
            groups["aligned"].add(k)
        if f <= {"composition"}:
            groups["competition"].add(k)
        if f <= {"composition", "missing-vv"}:
            groups["extended"].add(k)
        if not f:
            groups["confirmed"].add(k)
    if len(set(map(key, rows))) != len(rows) or len(rows) != 10560 or list(map(len, groups.values())) != [1335, 146, 244, 3]:
        raise ValueError("기준 모집단 불일치")
    groups["missing"] = groups["extended"] - groups["competition"]
    baseline = subprocess.check_output(["git", "show", BASE + ":data/rules/compound-verbs.tsv"]).decode()
    fixed = {tuple(line.split("\t")[:3]) for line in baseline.splitlines()[1:]}
    prior = {key(r) for r in read(source / "decisions.tsv") if r["status"] in {"기존", "채택"}}
    gold = [r for name in ("compound-gold", "compound-nouns") for r in read(D / (name + ".tsv"))]
    reserve = list(read(D / "generalization/reserve.tsv"))
    pairs = list(read(D / "observed.tsv"))
    known = {"225": {(r["whole"], r["first"]) for r in gold if r["split"] != "dev"},
             "361": {(r["whole"], r["first"]) for r in reserve if r["expected"] != "?"},
             "227": {(r["whole"], r["component"]) for r in pairs}}
    exposed = {r["whole"] for r in gold + reserve + pairs} | {link + head for _, link, head in fixed}
    examples = subprocess.check_output([
        "git", "grep", "-h", "-I", "-E", "[가-힣]", BASE, "--",
        "crates/*/tests*", "crates/*/src/*test*.rs", "tools/morph-compare/predicates/*.mjs",
        "docs/benchmarks/*compound*.md", "README.md", "specs/*.md"
    ], env={**os.environ, "LC_ALL": "C.UTF-8"}).decode()
    examples += " 물어뜯다 가꾸다 가공하다 걸어다니다 걷어붙이다 내어보내다 들어맞다 붙이다 받아쓰다"
    stems = set(re.findall("[가-힣]+", examples))
    aligned = groups["aligned"]
    exposed.update(w for w, *_ in aligned if any(x.startswith(w[:-1]) for x in stems))
    fresh = {w for w, *_ in aligned} - exposed
    family = {w for w, f, _, h in aligned if w in fresh and (h == "내다" or f == "돌다")}
    held = family | set(sorted(fresh - family, key=rank)[:max(0, round(len(fresh)/4) - len(family))])
    def fold(w):
        return "seen" if w in exposed else "sealed" if w in held else "dev"
    def overlap(k):
        return [int(k in prior), int(k[1:] in fixed), *(int(k[:2] in v) for v in known.values())]
    info = {"base": BASE, "seed": SEED, "family": len(family), "fresh": len(fresh),
            "hashes": {p.name: digest(p.read_bytes()) for p in [*source.iterdir(), review, general / "forms/complete.tsv"] if p.is_file()},
            "sources": {k: v["sha256"] for k, v in json.loads((source / "sources.json").read_text()).items() if isinstance(v, dict)}}
    for name, keys in groups.items():
        info[name] = [len(keys), len({k[0] for k in keys}), *map(sum, zip(*map(overlap, keys)))]
    for split in ("seen", "dev", "sealed"):
        selected = sorted(k for k in aligned if fold(k[0]) == split)
        info[split] = [len(selected), digest(json.dumps(selected).encode())]
    write_table(out / "population.tsv", "id whole first link head offset split old91 old96 reg225 reg361 pairs227",
                ((rank("/".join(k))[:16], *k, len(k[2]), fold(k[0]) if k in aligned else "missing", *overlap(k))
                 for k in aligned | groups["missing"]))
    info["population"] = digest((out / "population.tsv").read_bytes())
    (out / "split.json").write_text(json.dumps(info, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    population(*map(Path, sys.argv[1:]))
