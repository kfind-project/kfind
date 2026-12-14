"""Publish only aggregate measurements; leave documents and raw outputs local."""
import json

from gold import DIGEST, WORK

MATRIX = ["tp", "fp", "tn", "fn", "precision", "recall", "f1"]
COSTS = ["process_total_ns", "first_query_ns", "prepared_median_ns", "query_median_ns",
         "query_p95_ns", "query_p99_ns", "queries_per_second", "peak_rss_bytes"]


def rounded(x):
    return round(x, 6) if isinstance(x, float) else x


def quality(data):
    result = {}
    for name, report in data["reports"].items():
        panels = report["panels"]
        if report["reviews"] or panels["all"] != panels["adjusted/all"]:
            raise ValueError("publish separate adjusted panels for reviewed data")
        rows = {}
        for key in ["all", "common/holdout", "untagged/holdout", "split/holdout",
                    "split/validation", "spacing/original", "spelling/original",
                    "version/corrected", *sorted(k for k in panels if k.startswith("genre/"))]:
            p = panels[key]
            row = {unit: [rounded(values[k]) for k in MATRIX]
                   for unit, values in p["micro"].items()
                   if key == "all" or unit in ("span", "document")}
            row.update({field: rounded(p[field]) for field in
                        ("overlap", "exact", "success", "analysis", "error_retrieval")})
            row["macro_f1"] = rounded(p["macro"]["f1"]["mean"])
            row["unsupported"] = p["counts"].get("unsupported", 0)
            row["incomplete"] = p["counts"].get("incomplete")
            rows[key] = row
        result[name] = dict(panels=rows, delta=list(map(rounded, report["success_delta_vs_smart"])))
    return result


def costs(rows):
    result = {}
    for row in rows:
        if row["observations_failed"] or row.get("inconsistent_results"):
            raise ValueError(row["adapter"])
        size = row["dataset"]["bytes"]
        item = result.setdefault(size, dict(sha256=row["dataset"]["input_sha256"], adapters={}))
        values = {k: row[k] for k in COSTS}
        for stage in ("stages_ns", "query_stage_ns", "analyzer_stages_ns", "updates_ns"):
            values.update({stage + "/" + k: v for k, v in row[stage].items()})
        if row["analyzer_peak_rss_bytes"]:
            values["analyzer_peak_rss_bytes"] = row["analyzer_peak_rss_bytes"]
        item["adapters"][row["adapter"]] = {
            **{k: row[k] for k in ("index_bytes", "index_with_source_bytes")},
            **{k: [rounded(v[f]) for f in ("median", "min", "max")] for k, v in values.items()},
        }
    return result


def chart(data):
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="960" height="510" viewBox="0 0 960 510">',
             '<title>공통 질의 4,064쌍의 문서 검색과 전체 범위 성공률</title>',
             '<rect width="960" height="510" fill="#fff"/>',
             '<g fill="#172843" font-family="sans-serif" font-size="15">',
             '<text x="24" y="32" font-size="21">공통 질의 4,064쌍 · 자동 정답</text>',
             '<text x="24" y="61">Raw = 계약 보정 · 검토 0건</text>',
             '<text x="174" y="95">TP / FP / TN / FN</text>',
             '<text x="393" y="95">문서 P / R / F1 (%)</text>',
             '<text x="665" y="95">전체 범위 성공률 (0–100%)</text>']
    for i, (name, item) in enumerate(data.items()):
        row = item["panels"]["common/holdout"]
        doc = row["document"]
        success = row["success"] * 100
        y = 127 + 34*i
        for x, label in [(24, name), (174, " / ".join(map(str, doc[:4]))),
                         (393, " / ".join(f"{v*100:.2f}" for v in doc[4:])),
                         (878, f"{success:.2f}")]:
            lines.append(f'<text x="{x}" y="{y}">{label}</text>')
        lines.append(f'<rect x="665" y="{y-13}" width="200" height="14" fill="#e8edf2"/>')
        lines.append(f'<rect x="665" y="{y-13}" width="{success*2:.2f}" height="14" fill="#047766"/>')
    lines.append('<text x="24" y="487">형태소 좌표와 조사 포함 어절 좌표의 차이가 범위 성공률에 반영됩니다.</text></g></svg>')
    return "\n".join(lines)


if __name__ == "__main__":
    report = json.loads((WORK / "natural-report.json").read_text())
    perf = json.loads((WORK / "natural-cost/report.json").read_text())
    data = dict(gold_sha256=DIGEST, totals=report["totals"], matrix=MATRIX, reviews=0,
                contract_adjusted="raw", raw=quality(report),
                cost_order=["median", "min", "max"], cost=costs(perf["rows"]))
    (WORK / "natural.json").write_text(json.dumps(data, separators=(",", ":")))
    (WORK / "natural.svg").write_text(chart(data["raw"]))
