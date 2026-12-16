"""정답과 독립적으로 질의 계획의 앵커가 평가 위치에 실제로 존재하는지 대조한다."""
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
from unicodedata import normalize

from freeze import read, write, sha
from restore import OUT, ROOT

HERE = Path(__file__).resolve().parent.parent
GRAMMAR = Path("target/grammar")


def anchors(query):
    result = subprocess.run([sys.argv[1], "--data-dir", sys.argv[2], "--explain", "query",
                             query if query.startswith("n:") else "v:" + query],
                            capture_output=True, text=True)
    # 입력 없이 질의 계획만 요청하면 검색 일치 수는 0이다.
    if result.returncode not in (0, 1) or "  anchors:\n" not in result.stdout:
        raise ValueError(query, result.stderr)
    section = result.stdout.split("  anchors:\n", 1)[1].split("  consumption_states:", 1)[0]
    values = {normalize("NFC", s.removeprefix("    - ")) for s in section.splitlines()
              if s.startswith("    - ")}
    assert values or "  programs: 0\n" in result.stdout, query
    return values


def keyed(path, fields):
    rows = {}
    for r in read(path):
        key = tuple(r[f] for f in fields)
        assert key not in rows, (path, key)
        rows[key] = r
    return rows


def natural():
    fields = ("line", "query", "start", "end")
    for name, folder, build in (
        ("main", GRAMMAR, "merged"), ("fresh", GRAMMAR / "fresh", "merged"),
        ("sealed", ROOT / "sealed", "final"), ("reserve", ROOT / "reserve", "merged"),
    ):
        actual = keyed(folder / f"{build}-gold.tsv", fields)
        for k, r in keyed(folder / "gold.tsv", fields).items():
            result = actual.pop(k)
            assert result["expected"] == r["expected"]
            yield name, "/".join(k), r["surface"], r["query"], r["expected"], result["got"]
        assert not actual
    gold = list(read(HERE / "precision/gold.tsv"))
    targets = {r["card"]: r["expected"] for r in gold if r["role"] in ("W", "U")}
    actual = keyed(ROOT / "gold-merged.tsv", ("card", "query"))
    texts = (Path("target/precision") / "gold.txt").read_text().splitlines()
    for r in gold:
        card, q = r["card"], r["query"]
        line = texts[int(r["line"]) - 1]
        assert sha(line) == r["hash"]
        a, b = map(int, targets[card].split("-"))
        result = actual.pop((card, q))
        assert result["expected"] == r["expected"]
        yield "compound", card, line.encode()[a:b].decode(), q, r["expected"], result["actual"]
    assert not actual
    manual = {(r["doc"], r["part"], r["query"]): r for r in read(OUT / "gold.tsv")}
    for r in read(OUT / "manual.tsv"):
        for q in (r["yes"], r["no"]):
            k = r["doc"], r["part"], q
            yield "manual", "/".join(k), r["surface"], q, manual.pop(k)["expected"], "?"
    assert not manual


def dictionary():
    folder = ROOT / "merged-audit"
    for i, (r, original) in enumerate(zip(read(folder / "returns.tsv"),
                                          read(folder / "candidates.tsv"), strict=True), 1):
        assert original.items() <= r.items()
        whole = r["whole"]
        assert whole == r["link"] + r["head"]
        forms = [whole, whole[:-1] + "고", *filter(None, r["past"].split(","))]
        for j, (surface, got) in enumerate(zip(forms, r["after"].split("/"), strict=True)):
            yield "candidate", f"{i}/{j}", surface, r["first"], "?", got
    for i, r in enumerate(read(folder / "evaluation.tsv"), 1):
        yield "dictionary", str(i), r["input"], r["first"], r["expected"], r["after"]
    for i, r in enumerate(read(ROOT / "merged-variants.tsv"), 1):
        yield "variants", str(i), r["input"], r["query"], (
            "-" if r["expected"] == "[]" else r["expected"]), r["actual"]
    for file, name, field in ((ROOT / "merged-reg.tsv", "relations", "actual"),
                              (ROOT / "merged-probes.tsv", "probes", "after"),
                              (HERE / "audit1335/independent-results.tsv", "independent", "after")):
        for i, r in enumerate(read(file), 1):
            yield name, str(i), r["input"], r["query"].removeprefix("v:"), r["expected"], r[field]


def audit(rows, plans):
    for name, key, text, query, expected, got in rows:
        surface = normalize("NFC", text)
        hits = sorted(a for a in plans[query] if a in surface)
        category = "시작" if any(surface.startswith(a) for a in hits) else "내부" if hits else "없음"
        if not plans[query]:
            category = "계획없음"
        kind = {"-": "음성", "?": "미지정"}.get(expected, "양성")
        yield name, key, query, kind, category, ",".join(hits) or "-", expected, got


if __name__ == "__main__":
    rows = [*natural(), *dictionary()]
    queries = sorted({r[3] for r in rows})
    with ThreadPoolExecutor(5) as pool:
        plans = dict(zip(queries, pool.map(anchors, queries), strict=True))
    result = list(audit(rows, plans))
    write(OUT / "competition.tsv", "set key query kind category anchors expected got", result)
    counts = defaultdict(Counter)
    for name, key, q, kind, category, hits, expected, got in result:
        counts[name, kind][category] += 1
    for k, count in counts.items():
        print(*k, sum(count.values()), dict(count))
