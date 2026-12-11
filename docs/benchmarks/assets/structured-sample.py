"""Attribute macOS sample stacks to disjoint structured-search CPU stages."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re


FRAME = re.compile(r"^([ +!|:]+)(\d+) (.+?)\s+\(in (.+?)\)")
WAITING = ("__ulock_wait", "semaphore_wait_trap", "__psynch", "kevent")


def stacks(report):
    frames = []
    graph = report.split("Call graph:\n", 1)[1].split("\nTotal number", 1)[0]
    for line in graph.splitlines():
        if re.match(r"^\s+\d+ Thread_", line):
            while frames:
                _, samples, children, _ = frames[-1]
                yield samples - children, [frame[3] for frame in frames]
                frames.pop()
            continue
        match = FRAME.match(line)
        if not match:
            continue
        indent, count, symbol, image = match.groups()
        while frames and len(indent) <= frames[-1][0]:
            _, samples, children, _ = frames[-1]
            yield samples - children, [frame[3] for frame in frames]
            frames.pop()
        samples = int(count)
        if frames:
            frames[-1][2] += samples
        frames.append([len(indent), samples, 0, (symbol, image)])
    while frames:
        _, samples, children, _ = frames[-1]
        yield samples - children, [frame[3] for frame in frames]
        frames.pop()


def classify(stack):
    leaf, image = stack[-1]
    path = " ".join(symbol for symbol, _ in stack)
    contains = lambda *names: any(name in path for name in names)
    if leaf.startswith(WAITING):
        return "wait", "wait"
    if contains("inspect_remainder", "ReferenceMarkers", "collect_reference_labels", "reference_root_checkpoint"):
        caller = "reference-prepass"
    elif contains("local_search_is_complete", "independent_local_prefix", "parser_cost", "reference_root_block"):
        caller = "boundary"
    elif contains("raw_windows") and contains("Windows4fill"):
        caller = "auto-raw"
    elif contains("10structured8markdown") and contains("visit_regions", "visit_local"):
        caller = "presentation"
    elif contains("raw_windows"):
        caller = "auto-merge"
    else:
        caller = "other"

    if "libsystem_malloc" in image or leaf.startswith(("malloc", "free", "realloc")):
        stage = "allocation"
    elif leaf.startswith(("_platform_memmove", "_platform_memcpy", "memcpy", "memmove")):
        stage = "copy"
    elif contains("input6source") and leaf in ("read", "write", "lseek", "pread", "pwrite"):
        stage = "temporary-store-io"
    elif contains("aho_corasick", "AnchorHits", "first_line_local_start"):
        stage = "anchor-scan"
    elif contains("unicode_normalization", "10normalize", "9normalize"):
        stage = "unicode-normalization"
    elif contains("candidate_execution", "verified_matches", "verify_program", "structural_evidence"):
        stage = "morphology-verification"
    elif contains("RegionBuilder", "LogicalRegion", "SentenceText", "project_match"):
        stage = "source-projection"
    elif contains("10structured8comments"):
        stage = "comment-classification"
    elif contains("pulldown_cmark") and contains("OffsetIter", "handle_inline", "item_to_event"):
        stage = "markdown-inline-events"
    elif contains("pulldown_cmark") and contains("firstpass", "new_with_broken_link_callback"):
        stage = "markdown-blocks"
    elif caller == "reference-prepass":
        stage = "reference-collection"
    elif caller == "boundary":
        stage = "boundary"
    elif caller == "auto-merge":
        stage = "auto-merge"
    elif contains("DecodedReader", "validate_utf8"):
        stage = "decode"
    else:
        stage = "other"
    return caller, stage


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sample", type=Path)
    parser.add_argument("--cpu-seconds", type=float)
    args = parser.parse_args()
    stages = Counter()
    call_paths = Counter()
    unknown = Counter()
    for count, stack in stacks(args.sample.read_text()):
        if count < 0:
            raise ValueError(f"invalid sample count for {stack[-1]}")
        if not count:
            continue
        caller, stage = classify(stack)
        stages[stage] += count
        call_paths[f"{caller}/{stage}"] += count
        if stage == "other":
            unknown[stack[-1][0]] += count
    active = stages.total() - stages["wait"]
    if active == 0:
        raise ValueError("the profile contains no active samples")
    estimates = None
    if args.cpu_seconds is not None:
        estimates = {
            stage: round(1000 * args.cpu_seconds * samples / active, 3)
            for stage, samples in stages.items() if stage != "wait"
        }
    print(json.dumps({
        "samples": dict(stages.most_common()),
        "active": active,
        "call_paths": dict(call_paths.most_common()),
        "other_leaves": dict(unknown.most_common(15)),
        "estimated_cpu_ms": estimates,
    }, indent=2))


if __name__ == "__main__":
    main()
