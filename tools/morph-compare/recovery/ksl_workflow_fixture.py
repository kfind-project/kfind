"""Emit the frozen KSL natural-error queries for the common search workflow."""

import argparse
import json
from pathlib import Path

from ksl_independent_natural_errors import fixed_cases
from ksl_recovery_trace import POSITIONS


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("corpus", "fixtures", "kolla"):
        parser.add_argument(name, type=Path)
    parser.add_argument("version", choices=("original", "corrected"))
    args = parser.parse_args()
    for case, start, original, corrected in fixed_cases(args.corpus, args.fixtures, args.kolla):
        text, surface = (
            (original, case["surface"])
            if args.version == "original"
            else (corrected, case["corrected"])
        )
        for kind, expected in (("query", True), ("negative", False)):
            tag, query = case[kind].split(":", 1)
            row = {
                "id": f"{case['sent_id']}/{kind}",
                "pos": POSITIONS[tag],
                "text": text,
                "query": query,
                "expected": expected,
            }
            if expected:
                row.update(gold_byte_start=start, gold_byte_end=start + len(surface.encode()))
            print(json.dumps(row, ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
