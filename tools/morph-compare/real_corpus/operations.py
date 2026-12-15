"""고정 검색 명령을 새 사본에서 교대로 재생한다."""

import csv
import re
import subprocess
import tempfile
import time
from pathlib import Path


def prepare_copy(root, files):
    for path, data in files.items():
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_bytes(data)


def prepare_trial(cases, task, root):
    for row, _, files in cases:
        if row["id"] == task:
            root.mkdir(parents=True, exist_ok=False)
            prepare_copy(root, files)
            return row["prompt"]
    raise ValueError(task)


def operations(fixture, paths, cache):
    files = {p.relative_to(cache): p.read_bytes() for group in paths.values() for p in group}
    seen = set()
    with fixture.open() as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            if row["id"] in seen or not all(row.values()):
                raise ValueError(row)
            seen.add(row["id"])
            gold = set()
            for path, data in files.items():
                if not path.match(row["file"]):
                    continue
                for line, text in enumerate(data.splitlines(), 1):
                    for match in re.finditer(re.escape(row["anchor"].encode()), text):
                        gold.add((str(path), line, *match.span()))
            if (not gold) != (row["kind"] == "absent") or row["kind"] == "multi" and len({g[0] for g in gold}) < 2:
                raise ValueError(row)
            yield row, gold, files


def hits(matches, gold):
    return {g for g in gold for m in matches
            if str(Path(m["path"])) == g[0] and m["line"] == g[1]
            and any(s["byte_start"] < g[3] and s["byte_end"] > g[2] for s in m["spans"])}


def summarize_trial(events, gold):
    found, viewed, elapsed, size, first = set(), set(), 0, 0, None
    for event in events:
        elapsed += event["ms"]
        size += event["bytes"]
        viewed.update(m["path"] for m in event["matches"])
        found.update(hits(event["matches"], gold))
        if found and first is None:
            first = elapsed
    failed = any(e["status"] not in (0, 1) for e in events)
    return dict(success=not failed and found == gold and (bool(gold) or not viewed), failed=failed,
                anchors=len(gold), found=len(found), files=len(viewed),
                target_files=len({g[0] for g in gold}), hit_files=len({g[0] for g in found}),
                first_ms=first, tool_ms=elapsed, calls=len(events), bytes=size)


def validate(trials, cases, reverse=False):
    expected = [(row["id"], arm, gold) for i, (row, gold, _) in enumerate(cases)
                for arm in ("BA" if (i % 2) ^ reverse else "AB")]
    for trial, (task, arm, gold) in zip(trials, expected, strict=True):
        if (trial["id"], trial["arm"]) != (task, arm) or not 1 <= len(trial["events"]) <= 2:
            raise ValueError(task)
        if trial["summary"] != summarize_trial(trial["events"], gold):
            raise ValueError(task)


def replay(cases, args, lexicon, parse, reverse=False):
    trials = []
    for i, (row, gold, files) in enumerate(cases):
        rg = ["rg", "--no-config", "--json", "--", row["pattern"], "."]
        for arm in ("BA" if (i % 2) ^ reverse else "AB"):
            commands = [rg]
            if arm == "B" and row["lemma"] != "-":
                commands.insert(0, [str(args.candidate.resolve()), "--embedded", "--broad",
                                    "--json", "--no-pager", "--threads", "1",
                                    "--data-dir", str(args.data_dir.resolve()),
                                    "--user-lexicon", str(lexicon), "--", row["lemma"], "."])
            start = time.perf_counter()
            events = []
            with tempfile.TemporaryDirectory() as root:
                prepare_copy(Path(root), files)
                for cmd in commands:
                    at = time.perf_counter()
                    try:
                        result = subprocess.run(cmd, capture_output=True, cwd=root, timeout=60)
                        ms = (time.perf_counter() - at) * 1000
                        matches = parse(result.stdout, cmd == rg)
                        events.append(dict(command=cmd, status=result.returncode, ms=ms,
                                           stdout=result.stdout.decode(), bytes=len(result.stdout), matches=matches,
                                           stderr=result.stderr.decode()))
                    except subprocess.TimeoutExpired as error:
                        events.append(dict(command=cmd, status="timeout", matches=[],
                                           ms=(time.perf_counter() - at) * 1000,
                                           partial_hex=(error.stdout or b"").hex(), bytes=len(error.stdout or b"")))
                        break
                    if result.returncode != 1:
                        break
            trials.append(dict(id=row["id"], arm=arm, events=events,
                               elapsed_ms=(time.perf_counter() - start) * 1000,
                               summary=summarize_trial(events, gold)))
    validate(trials, cases, reverse)
    return trials
