"""Check the frozen KSL reserve and report exact original and corrected ranges."""

import argparse
import csv
import json
import re
import subprocess
import unicodedata
from pathlib import Path

from kolla_consensus import read_consensus
from ksl_fixture import DIGESTS, author_group, source_rows

ROOT = Path(__file__).resolve().parent
MANIFEST = ROOT / "ksl-independent-natural-errors.tsv"


def normalized(text):
    return "".join(ch for ch in unicodedata.normalize("NFC", text) if ch.isalnum())


def fixed_cases(corpus, fixtures, kolla):
    splits = {split: source_rows(corpus, split)[1] for split in DIGESTS}
    sentences = {key: text for split in splits.values() for key, text in split.items()}
    previous = set()
    for path in [*ROOT.glob("ksl-*.tsv"), *(ROOT.parents[2] / "docs/benchmarks/assets").glob("natural-ksl*.tsv")]:
        if path != MANIFEST:
            previous.update(re.findall(r"(?:ARG|KL|KH)-[A-Za-z\d_-]+", path.read_text()))
    prior_texts = {normalized(sentences[key]) for key in previous if key in sentences}
    for path in fixtures.glob("*.jsonl"):
        for line in path.read_text().splitlines():
            row = json.loads(line)
            if row.get("sent_id") in sentences:
                previous.add(row["sent_id"])
            if row.get("text"):
                prior_texts.add(normalized(row["text"]))
    kolla_sentences, _, _ = read_consensus(kolla)
    for path in ROOT.glob("kolla-*.tsv"):
        with path.open() as stream:
            for row in csv.DictReader(stream, delimiter="\t"):
                prior_texts.add(normalized(kolla_sentences[int(row["record"]) - 1]))
    used_writers = {author_group(key) for key in previous}
    overlap = []
    with MANIFEST.open() as stream:
        for case in csv.DictReader(stream, delimiter="\t"):
            sent_id = case["sent_id"]
            writer = author_group(sent_id)
            text = splits[case["split"]][sent_id]
            key = normalized(text)
            observed = case["surface"]
            corrected = case["corrected"]
            if writer != case["writer"] or writer in used_writers or key in prior_texts:
                overlap.append(sent_id)
                continue
            if text.count(observed) != 1 or observed == corrected:
                raise ValueError(f"unclear source target: {sent_id}")
            used_writers.add(writer)
            prior_texts.add(key)
            at = text.index(observed)
            start = len(text[:at].encode())
            altered = text[:at] + corrected + text[at + len(observed):]
            yield case, start, text, altered
    if overlap:
        raise ValueError(f"overlapping source or writer: {', '.join(overlap)}")


def search(binary, resources, query, text, flags):
    cli = subprocess.run(
        [binary, "--data-dir", resources, "--raw", "--json", "--no-pager", *flags, "--", query, "-"],
        input=text, text=True, capture_output=True, check=False,
    )
    if cli.returncode not in (0, 1, 2):
        raise RuntimeError(f"{query}: {cli.returncode} {cli.stderr}")
    spans = {"core": set(), "token": set()}
    for line in cli.stdout.splitlines():
        row = json.loads(line)
        for match in row["spans"]:
            for field in spans:
                at = row["absolute_byte_offset"]
                spans[field].add(tuple(at + match[field][edge] for edge in ("start", "end")))
    return {field: sorted(values) for field, values in spans.items()}, cli.returncode, cli.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("corpus", "fixtures", "kolla"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--scan", nargs=2, metavar=("BINARY", "RESOURCES"), type=Path)
    parser.add_argument(
        "--policy", action="append", choices=("smart", "fuzzy", "precise", "combined", "recall"),
        help="repeat to select policies; defaults to all four",
    )
    args = parser.parse_args()
    cases = list(fixed_cases(args.corpus, args.fixtures, args.kolla))
    if args.scan is None:
        print(json.dumps({"targets": len(cases), "writers": len({row[0]["writer"] for row in cases})}))
        return

    for case, start, original, corrected in cases:
        for policy, flags in [("smart", []), ("fuzzy", ["--fuzzy"]), ("precise", ["--precise"]),
                              ("combined", ["--fuzzy", "--precise"]), ("recall", ["--fuzzy-recall"])]:
            if policy == "recall" and not args.policy:
                continue
            if args.policy and policy not in args.policy:
                continue
            for variant, text, query in [
                ("original", original, case["query"]),
                ("corrected", corrected, case["query"]),
                ("negative", original, case["negative"]),
            ]:
                target = case["surface" if variant == "original" else "corrected"]
                core_scalars = int(case["core_scalars"] or 0)
                scope = "core" if core_scalars else "token"
                contract_target = target[:core_scalars] if core_scalars else target
                raw = [start, start + len(target.encode())]
                contract = [start, start + len(contract_target.encode())]
                matches, status, diagnostic = search(*args.scan, query, text, flags)
                print(json.dumps({
                    "id": case["sent_id"], "writer": case["writer"], "query": query, "policy": policy,
                    "variant": variant, "raw": None if variant == "negative" else raw,
                    "contract": None if variant == "negative" else contract, "contract_scope": scope,
                    "matches": matches, "status": status, "diagnostic": diagnostic,
                }, ensure_ascii=False))


if __name__ == "__main__":
    main()
