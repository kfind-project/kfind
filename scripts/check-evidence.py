"""사전에 고정한 기대값과 전체 반환을 대조한다. 미도달은 검사 성공과 분리한다."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import subprocess
import sys

rows = [json.loads(line) for line in sys.stdin]


def check(row):
    axis, positive = row["axis"], row["positive"]
    text, expected = row["text"], row["expect"]
    flags = ["--precise"] if axis == "auxiliary" else []
    p = subprocess.run([sys.argv[1], "--raw", "--threads", "1", "--json", "--morphology",
                        "--data-dir", sys.argv[2], *flags, row["query"]],
                       input=text, text=True, capture_output=True)
    assert p.returncode in (0, 1), p.stderr
    hits = [json.loads(line) for line in p.stdout.splitlines()]
    origins = [o for h in hits for a in [h, *h.get("alternate_analyses", [])]
               for s in a["spans"] if [s["token"][k] for k in ("start", "end")] == row["token"]
               for o in s["origins"] if o["lemma"] == row["query"][2:]]
    views = [o["morphology"] for o in origins]
    if not views:
        return "unreached", origins
    pre = [f for v in views for f in v["prefinals"]]
    if axis == "coordinates":
        observed = []
        for v in views:
            c = v["coordinates"]
            points = [*c["prefinals"], c["ending"]]
            if len(points) != len(expected):
                continue
            for i, point in enumerate(points):
                if not point or not point["range"]:
                    continue
                r = point["range"]
                fragment = text.encode()[r["start"]:r["end"]].decode()
                status = "exact" if positive or i == 2 else "shared"
                if fragment != expected[i] or point["status"] != status:
                    return "error", origins
                observed.append(i)
        passed = len(set(observed)) == len(expected)
    elif axis == "compound":
        compounds = [c for v in views for c in v["compound"]]
        if any(c["position"] != ("first" if positive else "whole") or
               (not positive and c["evidence"] == "verified") for c in compounds):
            return "error", origins
        passed = any([c[k] for k in ("first", "connective", "lemma")] == expected
                     and c["evidence"] == ("verified" if positive else "candidate") for c in compounds)
    elif axis == "auxiliary":
        links = [link for v in views for link in v["auxiliaries"]]
        following = [item for link in links for item in link["analyses"]]
        if "-었-" in pre or any(item["lemma"] != expected or item["prefinals"] != ["-었-"]
                                or item["ending"]["canonical"] != "-다" for item in following):
            return "error", origins
        passed = bool(following) if positive else not links
    elif axis == "change":
        changes = [f for v in views for f in v["appliedChanges"]]
        if not positive and row["forbid"] in changes:
            return "error", origins
        passed = expected in changes if positive else not changes
    else:
        if row["forbid"] in pre:
            return "error", origins
        ends = [v["ending"] for v in views if v["ending"]]
        passed = any(expected[0] in v["prefinals"] and v["ending"] and
                     v["ending"]["canonical"] == expected[1] for v in views) if positive else any(
                         e["category"] == expected for e in ends)
    return ("ok" if passed else "miss"), origins


counts = Counter()
with ThreadPoolExecutor(4) as pool:
    for row, (status, origins) in zip(rows, pool.map(check, rows), strict=True):
        counts[row["axis"], row["positive"], status] += 1
        print(json.dumps(dict(**row, status=status, origins=origins), ensure_ascii=False))
print(len(rows), len({r["text"] for r in rows}), len({r["query"] for r in rows}), counts, file=sys.stderr)
assert all(k[-1] != "error" for k in counts)
