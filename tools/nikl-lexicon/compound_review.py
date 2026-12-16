"""원천별 경계와 형태 증거를 대조하고 검색 경로를 별도로 집계한다."""
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

from compound_mine import read
from compound_report import key
from compound_sample import FIXTURES, rank
from compound_sources import write_table


def matrix(pairs):
    tp = fp = fn = tn = 0
    for expected, actual in pairs:
        tp += expected == actual != "-"
        tn += expected == actual == "-"
        fp += actual != "-" and actual != expected
        fn += expected != "-" and actual != expected
    return tp, fp, fn, tn


def classify(r, records, forms, segments, auxiliary):
    word, first, link, head = key(r)
    if link + head != word or int(r["offset"]) != len(link):
        raise ValueError(key(r))
    standard = [s for s in records[word] if s["source"] == "stdict"]
    boundary = {s["raw"].rstrip("0123456789") for s in standard}
    aligned = link + "-" + head
    corroborated = {i for i, surface in segments[first, head] if surface.startswith(link)}
    flags = []
    if not r["rules"] or not any(link in f["link"] for f in forms[first].values()):
        flags.append("link")
    if aligned not in boundary:
        flags.append("boundary")
    if not any(all(any(link + tail in whole[state] for tail in suffix[state])
                   for state in ("base", "link", "past", "modifier"))
               for whole in forms[word].values() for suffix in forms[head].values()):
        flags.append("inflection")
    if not all(records[w] for w in (first, head, word)):
        flags.append("modern")
    if not any(s["forms"] and s["raw"].rstrip("0123456789") == aligned for s in standard):
        flags.append("attestation")
    if boundary - {aligned}:
        flags.append("conflict")
    if int(r["alternatives"]) > 1:
        flags.append("ambiguous")
    if link == first[:-1] and not corroborated:
        flags.append("invisible")
    if head in auxiliary:
        flags.append("auxiliary")
    if not corroborated:
        flags.append("composition")
    if r["runtime"] != "True":
        flags.append("missing-vv")
    return flags, sorted(corroborated)


def audit(source, out, complete):
    candidates = {key(r): r for r in read(source / "returns.tsv")}
    words = {w for whole, first, _, head in candidates for w in (whole, first, head)}
    records = defaultdict(list)
    forms = defaultdict(lambda: defaultdict(lambda: defaultdict(set)))
    segments = defaultdict(set)
    auxiliary = set()
    for s in read(source / "evidence.tsv"):
        if s["lemma"] in words and s["status"] == "일반어":
            records[s["lemma"]].append(s)
    for s in read(complete):
        if s["lemma"] in words:
            forms[s["lemma"]][s["class"]][s["state"]].add(s["surface"])
    for s in read(source / "segments.tsv"):
        if s["file"] == "VX":
            auxiliary.add(s["surface"] + "다")
        m = re.fullmatch(r"([가-힣]+)/VV/[*]\+[아어여]/EC/[*]\+([가-힣]+)/VV/[*](?:\+[^+]+/E[A-Z]/[*])*", s["analysis"])
        if m:
            segments[m[1]+"다", m[2]+"다"].add((s["id"], s["surface"]))
    reviewed = {key(r) for r in read(source / "decisions.tsv") if r["status"] in ("기존", "채택")}
    decisions = []
    stages = defaultdict(set)
    for k, r in candidates.items():
        flags, ids = classify(r, records, forms, segments, auxiliary)
        if k in reviewed:
            stages["manual"].add(k)
        if r["rules"] and r["runtime"] == "True":
            stages["B"].add(k)
        if not {"link", "boundary", "inflection", "missing-vv"}.intersection(flags):
            stages["aligned"].add(k)
        if set(flags) <= {"composition"}:
            stages["competition"].add(k)
        if set(flags) <= {"composition", "missing-vv"}:
            stages["extended"].add(k)
        if not flags:
            stages["confirmed"].add(k)
        if len(flags) == 1:
            stages["only-" + flags[0]].add(k)
        evidence = ",".join(s["source"]+":"+s["id"]+":"+s["raw"] for s in records[k[0]])
        verdict = "reviewed" if k in reviewed else "reject-path" if "link" in flags else "hold" if flags else "proposal"
        decisions.append((*k, r["offset"], k[0][:-1], r["rules"], evidence, ",".join(ids),
                          ",".join(flags), verdict))
    write_table(out / "review.tsv", "whole first link head offset stem rules evidence inflect flags verdict", decisions)
    print(Counter(r[-1] for r in decisions))
    print("sample", sorted(stages["confirmed"] - reviewed, key=lambda k: rank("/".join(k)))[:200])
    print("single blockers", {s: len(stages[s]) for s in sorted(stages) if s.startswith("only-")})
    gold = [r for name in ("compound-gold", "compound-nouns") for r in read(FIXTURES / (name+".tsv"))
            if r["split"] != "dev"]
    reserve = [r for r in read(out / "reserve.tsv") if r["expected"] != "?"]
    for label, rows in (("regression", gold), ("reserve", reserve)):
        for stage in ("manual", "B", "aligned", "competition", "extended", "confirmed"):
            pairs = {(w, f) for w, f, _, _ in stages[stage]}
            def predict(row):
                if label == "regression":
                    return key(row) in stages[stage]
                w, f = row["whole"], row["first"]
                if row["expected"] == "-":
                    return (w, f) in pairs
                return (w, f, row["left"], row["right"]) in stages[stage]
            print(label, stage, len(stages[stage]), matrix(
                ("+" if r["expected"] != "-" else "-", "+" if predict(r) else "-") for r in rows))
    diagnose(out, candidates, reviewed, gold)


def diagnose(out, candidates, reviewed, gold):
    references = {(r["whole"], r["first"]): r for r in gold}
    groups = defaultdict(list)
    reasons = []
    cuts = []
    for r in read(out / "paths.tsv"):
        if r["kind"] == "suffix":
            continue
        expected, actual = r["expected"], r["actual"]
        if r["group"].endswith("-partial"):
            reason = "none" if actual == "-" else "whole" if actual == "0-"+str(len(r["input"].encode())) else "partial"
            groups["cut"].append(reason)
            cuts.append((r["group"], r["first"], r["input"], actual, reason, r["path"] or "-"))
            continue
        if r["kind"] == "reserve" or r["group"] == "dev":
            groups[r["kind"]].append((expected, actual))
            continue
        groups["regression"].append((expected, actual))
        ref = references[r["whole"], r["first"]]
        k = key(ref)
        c = candidates[k]
        if expected == "-":
            reason = "derived" if r["group"] == "blind-noun" else "homograph"
        elif actual == expected:
            reason = "compound" if "structural.compound-verb" in r["path"] else (
                "auxiliary" if "ending.auxiliary-" in r["path"] else "alternative")
        elif actual != "-":
            reason = "range"
        elif c["runtime"] != "True":
            reason = "missing-vv"
        elif r["input"] not in c["past"].split(","):
            reason = "inflection"
        else:
            reason = "unreviewed" if k not in reviewed else "grammar"
        reasons.append((*k, c["offset"], ref["source"], c["rules"], r["input"], expected, actual, reason, r["path"] or "-"))
    write_table(out / "cuts.tsv", "group first input actual reason path", cuts)
    write_table(out / "causes.tsv", "whole first link head offset source rules input expected actual reason path", reasons)
    print(Counter(r[-2] for r in reasons))
    for group, pairs in groups.items():
        print(group, Counter(pairs) if group == "cut" else matrix(pairs))


if __name__ == "__main__":
    audit(*map(Path, sys.argv[1:]))
