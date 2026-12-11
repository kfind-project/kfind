"""Validate the fixed KoLLA set holdout and search original, corrected, and control rows."""

import argparse
import csv
import hashlib
import json
import re
import subprocess
import unicodedata
from collections import defaultdict
from pathlib import Path

from kolla_consensus import read_consensus
from ksl_fixture import DIGESTS, source_rows

ROOT = Path(__file__).resolve().parent
GROUP_DIGESTS = {
    "FB": "19792ce32d15683a3b81ee57edd4991231035c73433d2f6883cf40cfc67336ea",
    "FI": "ed5cf13fdd2f4dba407d95232361fb1900e1b05f5189a318b4133936850efaa7",
    "HB": "dec2f765577294d7df1100726e2135de9472c7d532a0f3d06f58f6dd4c8661d4",
    "HI": "e41b109738ca6d93e5f1f1f4517f1a275e53e76dfc1cc0e105d9c5f38a6a079c",
}


def canonical(text):
    return "".join(ch for ch in unicodedata.normalize("NFC", text) if ch.isalnum())


def load_groups(directory):
    groups = defaultdict(set)
    for key, digest in GROUP_DIGESTS.items():
        path = directory / f"kolla-{key}.csv"
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"unexpected source checksum for {key}")
        with path.open(encoding="utf-8-sig") as stream:
            for header in next(csv.reader(stream)):
                label = re.search(r"<set(\d+)>", header)
                if label:
                    body = re.sub(r"<.*?>[^\n<]*</.*?>|<.*?>", "", header)
                    groups[label.group(1)].add(canonical(body))
    return groups


def groups_for(sentences, text, minimum):
    text = canonical(text)
    if len(text) < minimum:
        return set()
    return {name for name, docs in sentences.items() if any(text in doc for doc in docs)}


def fixed_cases(sentences, corrections, groups, ksl_dir):
    prior_records = set()
    for path in sorted(ROOT.glob("kolla-*.tsv")):
        if path.name == "kolla-document-holdout.tsv":
            continue
        with path.open() as stream:
            prior_records.update(int(row["record"]) for row in csv.DictReader(stream, delimiter="\t"))
    prior = {canonical(sentences[i - 1]) for i in prior_records}
    seen = set().union(*(groups_for(groups, sentences[i - 1], 4) for i in prior_records))
    for split in DIGESTS:
        prior.update(map(canonical, source_rows(ksl_dir, split)[1].values()))
    manifest = ROOT / "kolla-document-holdout.tsv"
    with manifest.open() as stream:
        for case in csv.DictReader(stream, delimiter="\t"):
            record, position = int(case["record"]), int(case["token"])
            sentence = sentences[record - 1]
            text_key = canonical(sentence)
            group = case["group"]
            tokens = sentence.split(" ")
            if (
                groups_for(groups, sentence, 12) != {group}
                or group in seen
                or text_key in prior
                or tokens[position] != case["observed"]
                or corrections.get((record, position)) != case["corrected"]
            ):
                raise ValueError(f"fixed case failed source validation: {case}")
            seen.add(group)
            prior.add(text_key)
            position_bytes = sum(len(token.encode()) + 1 for token in tokens[:position])
            tokens[position] = case["corrected"]
            yield case, position_bytes, sentence, " ".join(tokens)


def search(binary, resources, text, query, flags):
    run = subprocess.run(
        [binary, "--data-dir", resources, "--raw", "--json", *flags, "--", query, "-"],
        input=text, text=True, capture_output=True, check=False,
    )
    if run.returncode not in (0, 1) or run.stderr:
        raise RuntimeError(f"{query}: {run.returncode} {run.stderr}")
    spans = {"core": set(), "token": set()}
    for line in run.stdout.splitlines():
        row = json.loads(line)
        offset = row["absolute_byte_offset"]
        for match in row["spans"]:
            for field, values in spans.items():
                values.add(tuple(offset + match[field][side] for side in ("start", "end")))
    return {field: sorted(values) for field, values in spans.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "resources", "m2", "groups", "ksl"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    sentences, corrections, _ = read_consensus(args.m2)
    groups = load_groups(args.groups)
    cases = list(fixed_cases(sentences, corrections, groups, args.ksl))
    for case, start, original, corrected in cases:
        for policy, flags in [("smart", []), ("fuzzy", ["--fuzzy"]), ("precise", ["--precise"]),
                              ("combined", ["--fuzzy", "--precise"])]:
            for version, text, query in [("original", original, case["query"]),
                                         ("corrected", corrected, case["query"]),
                                         ("negative", original, case["negative"])]:
                target = case["observed" if version == "original" else "corrected"]
                core = int(case["core_scalars"])
                gold = None if version == "negative" else {
                    "token": [start, start + len(target.encode())],
                    "contract": [start, start + len((target[:core] if core else target).encode())],
                }
                matches = search(args.binary, args.resources, text, query, flags)
                print(json.dumps({
                    "group": case["group"], "record": int(case["record"]),
                    "category": case["category"], "policy": policy, "version": version,
                    "gold": gold, "contract_field": "core" if core else "token", "matches": matches,
                }, ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
