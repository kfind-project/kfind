import { readFileSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";
const output = [];
const integration = process.argv[2] === "--integration";
const root = integration ? "target/integration/target/pg/" : "target/pg/";
const metrics = [
  "candidates",
  "bytes",
  "documents",
  "matches",
  "ready",
  "verify",
  "first",
  "rss",
  "app",
];
const plans = ["planning", "execution", "hit", "read", "gin"];
const header = [
  "size",
  "case",
  "method",
  "n",
  "min",
  "p50",
  "p95",
  "p99",
  "qps",
  ...metrics,
  ...plans,
  "sha256",
];
output.push(header.join("\t"));
const format = (value) =>
  typeof value === "number" ? Number(value.toFixed(3)) : value;
for (const size of ["10000", "100000", "1000000", "natural"]) {
  const read = (suffix) =>
    JSON.parse(readFileSync(root + size + "-" + suffix + ".json", "utf8"));
  function summarize(rows, plan, qps) {
    const first = rows[0];
    assert.ok(
      rows.every(
        (r) => r.digest === first.digest && r.exhausted === first.exhausted,
      ),
    );
    const p = (key, percent = 50) => {
      const values = rows.map((r) => r[key]).sort((a, b) => a - b);
      return values[Math.ceil((percent * values.length) / 100) - 1];
    };
    output.push(
      [
        size,
        first.name,
        first.method,
        rows.length,
        Math.min(...rows.map((r) => r.total)),
        p("total"),
        p("total", 95),
        p("total", 99),
        qps ?? 1000 / p("total"),
        ...metrics.map((k) => p(k)),
        ...plans.map((k) => plan?.[k]),
        first.digest,
      ]
        .map(format)
        .join("\t"),
    );
  }
  for (const prefix of integration ? ["compare-"] : ["compare-", ""]) {
    const warm = read(prefix + "0");
    const rounds = [1, 2, 3, 4, 5].flatMap((i) => read(prefix + i));
    for (const item of warm) {
      const { name, method, explain } = item;
      if (!prefix && method !== "anchor" && name !== "updates") continue;
      const rows = rounds.filter((r) => r.name === name && r.method === method);
      assert.equal(rows.length, 5);
      summarize(rows, explain);
    }
  }
  if (!integration && size !== "natural") {
    const repeated = read("repeat");
    for (const name of ["single", "pair"]) {
      summarize(
        repeated.filter((r) => r.name === name),
        null,
        repeated.find((r) => r.name === name + "Throughput").perSecond,
      );
    }
  }
}
writeFileSync(
  integration
    ? "docs/benchmarks/2026-12-13-postgres-integration.tsv"
    : "docs/benchmarks/2026-12-13-postgres.tsv",
  output.join("\n") + "\n",
);
