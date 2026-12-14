"""Export a blind annotation sheet and compare returned ranges with the freeze."""
import argparse
import csv
import hashlib
import json
import random
import sys
from collections import Counter
from pathlib import Path

from gold import documents, validate

KEYS = ("document", "version", "query_id")
FIELDS = (*KEYS, "scope", "text", "query", "derived", "review", "reason", "gold")


def rows():
    for doc in documents():
        for case in doc["cases"]:
            opaque = hashlib.sha256(case["query_id"].encode()).hexdigest()
            yield (doc["document"], doc["version"], opaque), doc, case


def export_sheet(stream):
    writer = csv.DictWriter(stream, fieldnames=FIELDS, dialect="excel-tab")
    writer.writeheader()
    batch = list(rows())
    random.Random(220).shuffle(batch)
    for key, doc, case in batch:
        writer.writerow(dict(zip(KEYS, key), scope=doc["scope"],
                             text=json.dumps(doc["text"], ensure_ascii=False),
                             query=case["query"], derived=case["derived"], review="pending"))


def compare_sheet(stream):
    counts = Counter()
    index = {key: (doc, case) for key, doc, case in rows()}
    for row in csv.DictReader(stream, dialect="excel-tab"):
        key = tuple(row[k] for k in KEYS)
        if key not in index:
            raise ValueError(f"unknown or repeated ID: {key}")
        doc, case = index.pop(key)
        if (json.loads(row["text"]), row["scope"], row["query"], row["derived"]) != (
                doc["text"], doc["scope"], case["query"], str(case["derived"])):
            raise ValueError(f"changed input: {key}")
        status = row["review"]
        if status == "pending":
            counts[status] += 1
            continue
        if not row["reason"].strip() or status not in {"reviewed", "uncertain"}:
            raise ValueError(f"missing decision: {key}")
        if status == "uncertain":
            counts[status] += 1
            continue
        hits = json.loads(row["gold"])
        if not isinstance(hits, list):
            raise ValueError(f"expected a hit list: {key}")
        reviewed = dict(case, gold=hits, expected=bool(hits), review=status)
        validate(dict(doc, cases=[reviewed]))
        if hits != case["gold"]:
            print(json.dumps(key, ensure_ascii=False))
            counts["difference"] += 1
        else:
            counts["agree"] += 1
    if index:
        raise ValueError(f"missing {len(index)} cases")
    print(counts, file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("sheet", type=Path)
    parser.add_argument("--compare", action="store_true")
    args = parser.parse_args()
    with args.sheet.open("r" if args.compare else "x", newline="") as stream:
        (compare_sheet if args.compare else export_sheet)(stream)
