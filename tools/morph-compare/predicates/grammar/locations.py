"""고정 원장의 전체 범위, 분석 귀속, 좌표와 5바이트 전송을 대조한다."""
import argparse
from ast import literal_eval
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import subprocess
from unicodedata import normalize

from freeze import read
from mixed_cases import forms

DIGEST = "592ec967a732550d0e562b356370f971e0a8f73ee96f56ff751834448638833c"


def boundaries(source, raw):
    """원문 생성 규칙으로 각 음절에 대응하는 UTF-8 경계를 복원한다."""
    cuts = {0: 0}
    i = n = 0
    for ch in source:
        part = next(p for p in reversed(list(forms(ch))) if raw.startswith(p, i))
        i += len(part)
        n += len(ch.encode())
        cuts[n] = len(raw[:i].encode())
    if i != len(raw):
        raise ValueError(raw)
    return cuts


def project(value, cuts, raw):
    if isinstance(value, list):
        return [project(v, cuts, raw) for v in value]
    if not isinstance(value, dict):
        return value
    out = {k: project(v, cuts, raw) for k, v in value.items()}
    if "start" in value and "end" in value:
        out.update(start=cuts[value["start"]], end=cuts[value["end"]])
    if "surface" in value and "token" in value:
        t = out["token"]
        surface = raw.encode()[t["start"]:t["end"]].decode()
        if normalize("NFC", surface) != value["surface"]:
            raise ValueError((surface, value))
        out["surface"] = surface
        for recovery in out.get("recoveries", []):
            check(raw, recovery["observed"], normalize("NFC", surface))
            recovery["observed"] = surface
    return out


def localize(value, base, absolute=False):
    if isinstance(value, list):
        for v in value:
            localize(v, base, absolute)
    elif isinstance(value, dict):
        for k, v in value.items():
            if absolute and k in ("start", "end"):
                value[k] -= base
            else:
                localize(v, base, absolute or k.startswith("absolute_"))


def index(lines, inputs):
    hits = {}
    offsets = [0]
    for text in inputs:
        offsets.append(offsets[-1]+len(text.encode())+1)
    for row in lines:
        n = row["line"]
        if n in hits or not 1 <= n <= len(inputs) or row["text"] != inputs[n-1] or not row["spans"]:
            raise ValueError(("예상 밖 출력 또는 중복", n, inputs, row))
        check(n, offsets[n-1], row["absolute_byte_offset"])
        hits[n] = [row["spans"], *[a["spans"] for a in row.get("alternate_analyses", [])]]
        localize(hits[n], offsets[n-1])
    return hits


def run(args, texts, chunks=False):
    body = ("\n".join(texts)+"\n").encode()
    result = subprocess.run(args, input=body, capture_output=True)
    if result.returncode != int(not result.stdout) or result.stderr:
        raise RuntimeError((args, result.stderr))
    if chunks:
        with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE) as p:
            for i in range(0, len(body), 5):
                p.stdin.write(body[i:i+5])
                p.stdin.flush()
            out, err = p.communicate()
            if (out, err, p.returncode) != (result.stdout, result.stderr, result.returncode):
                raise ValueError(("5바이트 전송 차이", args))
    try:
        return index(map(json.loads, result.stdout.splitlines()), texts)
    except ValueError as error:
        raise ValueError((args, error)) from error


def tokens(analyses):
    return [(s["token"]["start"], s["token"]["end"]) for s in analyses[0]]


def check(key, expected, actual):
    if expected != actual:
        raise ValueError((key, "예상", expected, "실제", actual))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("data")
    parser.add_argument("fixture", type=Path)
    parser.add_argument("--observe", action="store_true")
    parser.add_argument("--ledger", type=Path)
    options = parser.parse_args()
    check(options.fixture, DIGEST, hashlib.sha256(options.fixture.read_bytes()).hexdigest())
    groups = defaultdict(list)
    for key, item in enumerate(read(options.fixture), 1):
        groups[item["query"]].append((key, item))
    counts = Counter()
    replay = Counter()
    ledger = []
    for lemma, items in groups.items():
        args = [options.binary, "--raw", "--threads", "1", "--data-dir", options.data,
                "--json", "--morphology", "v:"+lemma]
        texts = [r["input"] for _, r in items]
        hits = run(args, texts, True)
        canonical = [normalize("NFC", t) for t in texts]
        reference = run(args, canonical)
        for n, (key, item) in enumerate(items, 1):
            raw = item["input"]
            cuts = boundaries(canonical[n-1], raw)
            wanted = project(reference.get(n, [[]]), cuts, raw)
            actual = hits.get(n, [[]])
            expected = literal_eval(item["expected"])
            label = (key, lemma, raw)
            check(label, expected, tokens(wanted))
            good = expected == tokens(actual)
            if not options.observe:
                check(label, expected, tokens(actual))
                check(label, wanted, actual)
            located = sum(bool(point and point["range"])
                          for analysis in actual for span in analysis for origin in span["origins"]
                          for c in [origin["morphology"]["coordinates"]]
                          for point in [*c["prefinals"], c["ending"]])
            complete = good and actual == wanted and (not expected or located > 0)
            counts[item["norm"], bool(expected), good, complete] += 1
            replay[item["norm"], " " in raw, good] += 1
            ledger.append(dict(key=key, query=lemma, expected=expected, actual=tokens(actual),
                               count=located, complete=complete))
            if not options.observe:
                check(label, True, complete)
    check("전체", 732, len(ledger))
    if options.ledger:
        with options.ledger.open("x") as stream:
            for row in sorted(ledger, key=lambda r: r["key"]):
                print(json.dumps(row, ensure_ascii=False), file=stream)
    print(counts, replay)


if __name__ == "__main__":
    main()
