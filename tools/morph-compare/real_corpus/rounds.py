"""고정 명령 재생의 원시 출력과 과제별 추가 지표를 검증한다."""

import json
import tempfile
from statistics import median
from pathlib import Path

from edit_replay import compare, edit
from operations import prepare_copy, replay, validate


def details(case, trial, parse):
    row, gold, files = case
    matches = []
    for event in trial["events"]:
        if event["status"] == "timeout":
            if len(bytes.fromhex(event["partial_hex"])) != event["bytes"] or event["matches"]:
                raise ValueError("timeout output")
            continue
        raw = event["stdout"].encode()
        parsed = parse(raw, event["command"][0] == "rg")
        if parsed != event["matches"] or len(raw) != event["bytes"]:
            raise ValueError("stdout mismatch")
        matches.extend(parsed)
    lines = {(str(Path(m["path"])), m["line"]) for m in matches}
    targets = {(p, n) for p, n, _, _ in gold}
    full = {g for g in gold for m in matches
            if (str(Path(m["path"])), m["line"]) == g[:2]
            and any(s["byte_start"] <= g[2] and s["byte_end"] >= g[3] for s in m["spans"])}
    content = json.dumps(matches, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    result = dict(full=len(full), other_lines=len(lines-targets), normalized=len(content.encode()))
    if "replacement" in row:
        old, new = row["anchor"].encode(), row["replacement"].encode()
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            prepare_copy(root, files)
            for name in files:
                if name.match(row["file"]):
                    selected = {n for p, n in lines if p == str(name)}
                    if selected:
                        edit(root / name, selected, old, new)
            report = compare(root, files, row["file"], old, new)
            result["strict"] = (trial["summary"]["success"]
                                and all(r["difference"] is None for r in report))
            result["files"] = report
    return result


def run_rounds(cases, args, lexicon, parse):
    rounds = []
    by_id = {c[0]["id"]: c for c in cases}
    for i in range(args.warmups + args.runs):
        trials = replay(cases, args, lexicon, parse, bool(i % 2))
        for trial in trials:
            trial["details"] = details(by_id[trial["id"]], trial, parse)
        rounds.append(trials)
    return rounds


def verify_rounds(data, cases, args, parse):
    by_id = {c[0]["id"]: c for c in cases}
    if data["warmups"] != args.warmups or len(data["rounds"]) != args.warmups + args.runs:
        raise ValueError("missing round")
    for i, trials in enumerate(data["rounds"]):
        validate(trials, cases, bool(i % 2))
        for trial in trials:
            if trial["details"] != details(by_id[trial["id"]], trial, parse):
                raise ValueError("trial mismatch")
    if data["summary"] != aggregate(cases, data["rounds"][args.warmups:]):
        raise ValueError("aggregate mismatch")


def aggregate(cases, rounds):
    result = {}
    for group in ["all", *sorted({row["kind"] for row, _, _ in cases})]:
        ids = [row["id"] for row, _, _ in cases if group in ("all", row["kind"])]
        samples = [{(trial["id"], trial["arm"]): trial for trial in run} for run in rounds]
        counts = {key: 0 for key in ("both", "A", "B", "neither")}
        for task in ids:
            passed = "".join(arm for arm in "AB"
                             if all(s[task, arm]["summary"]["success"] for s in samples))
            counts[{"AB": "both", "": "neither"}.get(passed, passed)] += 1
        result[group] = dict(paired=counts)
        for arm in "AB":
            metrics = []
            for sample in samples:
                trials = [sample[task, arm] for task in ids]
                totals = {key: sum(t["summary"][key] or 0 for t in trials)
                          for key in ("calls", "bytes", "tool_ms", "found", "anchors")}
                totals.update({key: sum(t["details"].get(key, 0) for t in trials)
                               for key in ("normalized", "other_lines", "full", "strict")})
                first = [t["summary"]["first_ms"] for t in trials
                         if t["summary"]["first_ms"] is not None]
                totals["first_ms"] = median(first) if first else None
                totals["elapsed_ms"] = sum(t["elapsed_ms"] for t in trials)
                metrics.append(totals)
            result[group][arm] = metrics
    return result
