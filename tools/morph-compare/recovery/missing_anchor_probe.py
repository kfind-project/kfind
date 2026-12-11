"""Estimate a one-syllable seed fallback on the frozen no-target-anchor cases."""

import argparse
import json
import re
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("losses", "policy_cases"):
        parser.add_argument(name, type=Path)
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
