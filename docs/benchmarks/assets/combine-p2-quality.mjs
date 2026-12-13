import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const [nativePath, externalPath] = process.argv.slice(2);
assert(nativePath && externalPath, "usage: node combine-p2-quality.mjs NATIVE_REPORT EXTERNAL_REPORT");
const native = JSON.parse(readFileSync(nativePath, "utf8"));
const external = JSON.parse(readFileSync(externalPath, "utf8"));
const workloads = new Set(["canonical", "query-matrix", "robust"]);
const externalRows = external.rows.filter(({ adapter, dataset }) =>
  workloads.has(dataset.name) && !adapter.startsWith("native-") && adapter !== "literal-scan");
const summary = (stats) => {
  if (stats?.median == null) return undefined;
  const { n, min, median, max } = stats;
  return { n, min, median, max };
};
const evidence = (row) => {
  assert.equal(row.observations_failed, 0, row.adapter);
  assert(!row.inconsistent_results, row.adapter);
  const { raw, contract_adjusted, reviewed_cases } = row.quality;
  const metrics = ({ tp, fp, tn, fn, precision, recall, f1 }) => ({ tp, fp, tn, fn, precision, recall, f1 });
  const quality = { raw: metrics(raw), contract_adjusted: metrics(contract_adjusted), reviewed_cases };
  const dataset = { name: row.dataset.name, queries: row.dataset.queries };
  const costs = ["queries_per_second", "process_total_ns", "first_query_ns", "query_median_ns", "query_p95_ns", "query_p99_ns", "peak_rss_bytes"];
  return { adapter: row.adapter, version: row.version, dataset, quality, hit_digest: row.hit_digest,
    observations_failed: row.observations_failed,
    ...Object.fromEntries(costs.map((name) => [name, summary(row[name])])),
    stages_ns: { initialization: summary(row.stages_ns?.initialization) },
    verification_incomplete: row.structural_verification_incomplete_queries };
};

for (const workload of workloads) {
  const current = native.rows.filter(({ dataset }) => dataset.name === workload);
  const reused = externalRows.filter(({ dataset }) => dataset.name === workload);
  assert.equal(current.length, 15, workload);
  assert.equal(reused.length, 7, workload);
  for (const { dataset } of [...current, ...reused]) {
    assert.equal(dataset.input_sha256, current[0].dataset.input_sha256, workload);
    assert.equal(dataset.sources[0].sha256, current[0].dataset.sources[0].sha256, workload);
  }
}

const rows = [...native.rows, ...externalRows].map(evidence);
const datasets = Object.fromEntries([...workloads].map((workload) => {
  const { input_sha256, sources } = native.rows.find(({ dataset }) => dataset.name === workload).dataset;
  return [workload, { input_sha256, fixture_sha256: sources[0].sha256 }];
}));
console.log(`{\n  "product_revision": "${native.environment.revision}",\n  "external_revision": "${external.product_revision}",`);
console.log(`  "datasets": ${JSON.stringify(datasets)},\n  "rows": [`);
console.log(rows.map((row) => `    ${JSON.stringify(row)}`).join(",\n"));
console.log("  ]\n}");
