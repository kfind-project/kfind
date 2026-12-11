"""Trace the frozen KSL targets through the existing native recovery runner."""

import argparse
import json
import os
import subprocess
from collections import Counter
from pathlib import Path

from ksl_independent_natural_errors import fixed_cases


POSITIONS = {
    "n": "noun",
    "adv": "adverb",
    "v": "verb",
    "adj": "adjective",
    "pro": "pronoun",
    "det": "determiner",
    "num": "numeral",
}


def trace_cases(cases):
    for case, start, original, corrected in cases:
        for variant, text, field in (
            ("original", original, "surface"),
            ("corrected", corrected, "corrected"),
        ):
            pos, query = case["query"].split(":", 1)
            yield {
                "id": f'{case["sent_id"]}/{variant}',
                "query": query,
                "pos": POSITIONS[pos],
                "text": text,
                "expected": True,
                "gold_byte_start": start,
                "gold_byte_end": start + len(case[field].encode()),
            }


def by_id(path):
    return {row["id"]: row for row in json.loads(path.read_text())["results"]}


def hits(row, target):
    return any(
        [span["byte_start"], span["byte_end"]] == target for span in row["spans"]
    )


def audit(output, cli_observations):
    with cli_observations.open() as stream:
        cli = {
            f'{row["id"]}/{row["variant"]}': row
            for line in stream
            if (row := json.loads(line))["policy"] == "fuzzy"
            and row["variant"] in ("original", "corrected")
        }
    traces = by_id(output / "trace.json")
    ablations = {
        mode: by_id(output / f"{mode}.json")
        for mode in ("ablate-source", "ablate-local", "ablate-both")
    }
    counts = Counter()
    losses = []
    for row_id, original in cli.items():
        if original["variant"] != "original":
            continue
        original_exact = original["raw"] in original["matches"]["token"]
        trace = traces[row_id]
        target = original["raw"]
        if original_exact != hits(trace, target):
            raise ValueError(f"{row_id}: CLI token and native trace span disagree")
        corrected = cli[f'{original["id"]}/corrected']
        full_corrected = corrected["raw"] in corrected["matches"]["token"]
        corrected_contract = (
            corrected["contract"] in corrected["matches"][corrected["contract_scope"]]
        )
        counts["targets"] += 1
        counts["original_exact"] += original_exact
        counts["corrected_exact"] += full_corrected
        counts["corrected_contract"] += corrected_contract
        start, end = target
        events = [
            event for event in trace["recovery_trace"]
            if start <= event["anchor"]["start"] < event["anchor"]["end"] <= end
        ]
        stages = sorted({event["stage"] for event in events})
        proposed = any(event["raw_window"] is not None for event in events)
        analyzed = any(event["analysis_input"] is not None for event in events)
        verified = any(
            event["stage"] == "Verified"
            and event["raw_candidate"] == {"start": start, "end": end}
            for event in events
        )
        counts["target_anchor"] += "Anchor" in stages
        counts["target_window_with_edit"] += proposed
        counts["target_window_analyzed"] += analyzed
        counts["exact_recovery_verified"] += verified
        if original_exact:
            continue

        shorter = any(start <= a < b <= end for a, b in original["matches"]["token"])
        rescued = [mode for mode, rows in ablations.items() if hits(rows[row_id], target)]
        if not corrected_contract:
            cause = "corrected-contract-miss"
        elif not full_corrected:
            cause = "corrected-token-scope"
        elif shorter:
            cause = "original-shorter-token"
        elif rescued:
            cause = "competition"
        elif not events:
            cause = (
                "no-recovery-plan"
                if trace.get("recovery_plan_anchors") == 0
                else "no-target-anchor"
            )
        elif not proposed:
            cause = "no-edit-proposed"
        elif not analyzed:
            cause = "edit-before-verification"
        elif verified:
            cause = "final-selection"
        else:
            cause = "morphology-or-edit-support"
        losses.append({
            "id": original["id"],
            "query": original["query"],
            "target_bytes": original["raw"],
            "corrected_target_bytes": corrected["raw"],
            "cause": cause,
            "stages": stages,
            "proposed": proposed,
            "analyzed": analyzed,
            "verified": verified,
            "rescued": rescued,
        })
    return {"counts": counts, "losses": losses}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("corpus", "fixtures", "kolla", "runner", "resources", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--cli-observations", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    cases = list(fixed_cases(args.corpus, args.fixtures, args.kolla))
    fixture = args.output / "targets.jsonl"
    with fixture.open("w", encoding="utf-8") as stream:
        for row in trace_cases(cases):
            print(json.dumps(row, ensure_ascii=False), file=stream)
    env = {
        **os.environ,
        "KFIND_FULL_POS_LEXICON": str(args.resources / "lexicon.bin"),
        "KFIND_ENRICHED_PREDICATES": str(args.resources / "predicates.enriched.tsv"),
        "KFIND_COMPONENT_RESOURCE": str(args.resources / "morphology-component-compact.kfc"),
    }
    for mode in ("trace", "ablate-source", "ablate-local", "ablate-both"):
        subprocess.run(
            [
                args.runner.resolve(), "robustness", "full-pos", "exploratory",
                fixture, args.output / f"{mode}.json", mode,
            ],
            env=env,
            check=True,
        )
    if args.cli_observations:
        print(json.dumps(audit(args.output, args.cli_observations), ensure_ascii=False))


if __name__ == "__main__":
    main()
