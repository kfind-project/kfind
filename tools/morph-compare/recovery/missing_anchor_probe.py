"""Estimate a one-syllable seed fallback on the frozen no-target-anchor cases."""

import argparse
import json
import re
import subprocess
import unicodedata
from collections import Counter
from pathlib import Path


def edit_distance(left, right):
    left, right = (unicodedata.normalize("NFD", text) for text in (left, right))
    row = list(range(len(right) + 1))
    for index, a in enumerate(left, 1):
        previous, row = row, [index]
        for column, b in enumerate(right, 1):
            row.append(min(row[-1] + 1, previous[column] + 1, previous[column - 1] + (a != b)))
    return row[-1]


def proposals(surface, text):
    seeds = set(surface)
    for word in re.finditer("[가-힣]+", text):
        observed = word.group()
        if abs(len(observed) - len(surface)) <= 1 and seeds.intersection(observed):
            distance = edit_distance(observed, surface)
            if distance <= 2:
                start = len(text[:word.start()].encode())
                yield {"token": [start, start + len(observed.encode())],
                       "observed": observed, "distance": distance}


def learn_surfaces(engine, cases, target_id, query):
    binary, resources = engine
    texts = [case["text"] for case in cases.values()
             if case["id"].endswith("/corrected") and case["id"] != target_id + "/corrected"]
    run = subprocess.run(
        [binary, "--data-dir", resources, "--raw", "--json", "--", query, "-"],
        input="\n".join(texts), encoding="utf8", capture_output=True, check=False,
    )
    if run.returncode not in (0, 1) or run.stderr:
        raise RuntimeError(f"{query}: {run.returncode}: {run.stderr}")
    surfaces = {span["surface"] for line in run.stdout.splitlines()
                for span in json.loads(line)["spans"] if " " not in span["surface"]}
    return surfaces, texts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("losses", "policy_cases"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--standard-engine", nargs=2, metavar=("KFIND", "RESOURCES"))
    args = parser.parse_args()
    cases = {row["id"]: row for line in args.policy_cases.read_text().splitlines()
             if (row := json.loads(line))["id"].startswith("ksl-202/")}
    group = json.loads(args.losses.read_text())["losses"]
    for loss in group:
        if loss["cause"] != "no-target-anchor":
            continue
        case_id = "ksl-202/" + loss["id"]
        corrected = cases[case_id + "/corrected"]
        original = cases[case_id + "/original"]
        if args.standard_engine:
            surfaces, texts = learn_surfaces(args.standard_engine, cases, case_id, loss["query"])
            target_hits = sorted(surface for surface in surfaces if any(
                row["token"] == loss["target_bytes"] for row in proposals(surface, original["text"])
            ))
            neighbors = Counter()
            for text in texts:
                hits = {(tuple(row["token"]), row["observed"])
                        for surface in surfaces for row in proposals(surface, text)
                        if row["observed"] != surface}
                neighbors.update(observed for _, observed in sorted(hits))
            print(json.dumps({
                "id": loss["id"], "query": loss["query"], "forms": sorted(surfaces),
                "targetHits": target_hits, "proposalCount": sum(neighbors.values()),
                "neighbors": neighbors,
            }, ensure_ascii=False))
            continue
        surface = corrected["text"].encode()[slice(*loss["corrected_target_bytes"])].decode()
        observed = original["text"].encode()[slice(*loss["target_bytes"])].decode()
        at_source = list(proposals(surface, original["text"]))
        across_corpus = Counter()
        for case in cases.values():
            if case["id"].endswith("/corrected"):
                across_corpus.update(row["observed"] for row in proposals(surface, case["text"]))
        print(json.dumps({
            "id": loss["id"], "corrected": surface, "observed": observed,
            "distance": edit_distance(observed, surface), "source_proposals": at_source,
            "target_proposed": any(row["token"] == loss["target_bytes"] for row in at_source),
            "corpus_proposals": dict(across_corpus),
        }, ensure_ascii=False))


if __name__ == "__main__":
    main()
