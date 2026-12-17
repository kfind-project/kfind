"""감사 반환 차이를 원문과 기존 판정에 연결한다. 원문이 포함된 출력은 로컬에 둔다."""

import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import json
from pathlib import Path
import subprocess


def sha(data):
    return hashlib.sha256(data).hexdigest()


def tsv(path):
    with path.open(encoding="utf-8") as stream:
        yield from csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)


def rows(path):
    with path.open(encoding="utf-8") as stream:
        yield from map(json.loads, stream)


def key(row):
    return (row["doc"], row["part"], row["hash"], row["query"], int(row["a"]), int(row["b"]))


def paths(data):
    result = {}
    for line in data.splitlines():
        match = json.loads(line)
        for index, alt in enumerate([match, *match.get("alternate_analyses", [])]):
            for span in alt["spans"]:
                token, core = span["token"], span["core"]
                coord = (match["line"], index, token["start"], token["end"], core["start"], core["end"])
                assert coord not in result
                result[coord] = sorted({"+".join(o["rules"]) for o in span["origins"]})
    return result


def collect(args):
    root = args.corpus
    losses = {key(r) for r in tsv(args.history / "loss.tsv") if r["mode"] == "smart"}
    assert len(losses) == 81346
    sample = {key(r): r for r in rows(args.strict) if r["mode"] == "Smart"}
    assert len(sample) == 6000
    outside = {(r["doc"], r["part"], r["hash"], r["query"], int(r["start"])): r
               for r in rows(args.outside)}
    assert len(outside) == 2261
    direct = {(r["doc"], r["part"], r["hash"], r["query"], int(r["start"])): r
              for r in tsv(root / "aligned-outside.tsv")}
    assert len(direct) == 3782
    sources = {}
    seen = set()
    counts = Counter()
    for row in rows(args.diff):
        source, q = row["source"], row["q"]
        folder = root / source
        if source not in sources:
            sources[source] = (list(tsv(folder / "positions.tsv")), (folder / "hold.txt").read_bytes().split(b"\n"))
        positions, texts = sources[source]
        options = ["--raw", "--threads", "1", "--json", "--data-dir", folder.parent / "pred-data",
                   "v:" + q, folder / "hold.txt"]
        current = subprocess.run([args.candidate, *options], capture_output=True)
        assert current.returncode in (0, 1) and not current.stderr
        digest = sha(current.stdout)
        assert digest == row["C"]["sha"], (source, q, "후보 출력 변경")
        counts["질의"] += 1
        if not row["deleted"] and not row["added"]:
            continue
        counts["변경"] += 1
        prior = subprocess.run([args.stable, *options], capture_output=True)
        assert prior.returncode in (0, 1) and not prior.stderr
        assert sha(prior.stdout) == row["R"]["sha"]
        old, new = paths(prior.stdout), paths(current.stdout)
        occurrences = [Counter((x[0], x[2]) for x in group) for group in (old, new)]
        assert old.keys() - new.keys() == set(map(tuple, row["deleted"]))
        assert new.keys() - old.keys() == set(map(tuple, row["added"]))
        added = defaultdict(list)
        for item in row["added"]:
            added[tuple(item[:3])].append(tuple(item))
        for previous in map(tuple, row["deleted"]):
            line, alt, a, b, c, d = previous
            location, text = positions[line - 1], texts[line - 1]
            assert sha(text) == location["hash"]
            k = (location["doc"], location["part"], location["hash"], q, a, b)
            same = added[previous[:3]]
            after = same.pop(0) if same else None
            kind = "교체" if after else "삭제"
            counts[kind] += 1
            multiplicity = [group[line, a] for group in occurrences]
            assert multiplicity == [1, int(after is not None)]
            ident = sha(json.dumps([source, "Smart", k, previous, after]).encode())
            assert ident not in seen
            seen.add(ident)
            paths_before = old[previous]
            paths_after = new[after] if after else []
            ref = sample.get(k)
            prior_group = outside.get(k[:-1]) or direct.get(k[:-1])
            before = text[a:b].decode()
            replacement = text[a:after[3]].decode() if after else "-"
            group = "표본 밖" if k[:-1] in outside else "기존 위치 검토"
            if not prior_group or (prior_group["before"], prior_group["after"]) != (before, replacement):
                group = None
            method, decision, reason = "미판정", "근거 부족", "대안별 원문 판독 필요"
            if ref and ref["source"] == source and ref["rule"].split("|") == paths_before and (
                int(ref["c"]), int(ref["d"])) == (c, d) and max(multiplicity) == 1:
                if ref["status"] == "제거" and not after and ref["expected"] == "-":
                    method, decision, reason = "기존 판정", "정당한 오탐 제거", ref["reason"]
                elif ref["status"] == "확장" and after and ref["expected"] == f"{a}-{after[3]}" and after[4:] == (c, d):
                    method, decision, reason = "기존 판정", "정당한 범위 교정", ref["reason"]
            assert reason
            yield dict(id=ident, source=source, **location, query="v:"+q, mode="Smart", line=line,
                       before=previous, after=after, oldPaths=paths_before, newPaths=paths_after,
                       surface=before, replacement=replacement, multiplicity=multiplicity, kind=kind,
                       legacy=k in losses, sample=ref["key"] if ref else None, group=group,
                       method=method, decision=decision, reason=reason, text=text.decode(),
                       finalSha=digest)
    assert counts == {"질의": 3363, "변경": 293, "삭제": 7318, "교체": 419}, counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("corpus", "history", "strict", "outside", "diff", "stable", "candidate"):
        parser.add_argument(field, type=Path)
    for item in collect(parser.parse_args()):
        print(json.dumps(item, ensure_ascii=False))
