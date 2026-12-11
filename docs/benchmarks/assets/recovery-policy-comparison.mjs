import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [standard, weak, input, resources] = process.argv.slice(2).map(path => resolve(path));
assert(resources, "usage: node recovery-policy-comparison.mjs RUNNER WEAK_RUNNER INPUT RESOURCES");
const variants = [
  ["A", standard, []],
  ["B", weak, []],
  ["C", standard, ["ablate-source"]],
  ["ceiling", standard, ["ablate-both"]],
];
const corpus = new Map();
const rows = readFileSync(input, "utf8").trimEnd().split("\n").map(line => JSON.parse(line));
const env = {
  ...process.env,
  KFIND_FULL_POS_LEXICON: join(resources, "lexicon.bin"),
  KFIND_ENRICHED_PREDICATES: join(resources, "predicates.enriched.tsv"),
  KFIND_COMPONENT_RESOURCE: join(resources, "morphology-component-compact.kfc"),
};
const directory = mkdtempSync(join(tmpdir(), "kfind-recovery-policies-"));
const fixture = join(directory, "cases.jsonl");
const resultPath = join(directory, "result.json");
const key = ({ byte_start, byte_end }) => `${byte_start}:${byte_end}`;
const percentiles = values => {
  const sorted = values.toSorted((a, b) => a - b);
  return Object.fromEntries([50, 95, 99].map(percent => [
    `p${percent}`, sorted[Math.ceil(sorted.length * percent / 100) - 1],
  ]));
};

function scores(cases, results, contract) {
  let tp = 0, fp = 0, tn = 0, fn = 0, exact = 0, returned = 0;
  for (const [index, item] of results.entries()) {
    const test = cases[index];
    assert.equal(item.id, test.id);
    const useCore = contract && test.contract_core;
    const found = new Set((useCore ? item.cores : item.spans).map(key));
    const desired = (test.gold_ranges ??
      (test.expected ? [[test.gold_byte_start, test.gold_byte_end]] : []));
    const gold = useCore && !test.gold_ranges ? [test.contract_core] : desired;
    const hits = gold.filter(span => found.has(span.join(":"))).length;
    if (test.expected) {
      if (hits === gold.length) tp++;
      else fn++;
    } else if (found.size) fp++;
    else tn++;
    exact += hits;
    returned += found.size;
  }
  const precision = tp / (tp + fp) || 0;
  const recall = tp / (tp + fn) || 0;
  return { tp, fp, tn, fn, precision, recall,
    f1: 2 * precision * recall / (precision + recall) || 0, exact, returned };
}

for (const row of rows) {
  const name = row.id.split("/")[0];
  if (!corpus.has(name)) corpus.set(name, []);
  corpus.get(name).push(row);
}

try {
  for (const [name, cases] of corpus) {
    writeFileSync(fixture, cases.map(test => JSON.stringify(test)).join("\n") + "\n");
    const samples = Object.fromEntries(variants.map(([label]) => [label, []]));
    let runs;
    for (let round = 0; round <= 5; round++) {
      runs = {};
      for (const [label, binary, flags] of round % 2 ? variants.toReversed() : variants) {
        const run = spawnSync("/usr/bin/time", ["-lp", binary, "robustness", "full-pos",
          "exploratory", fixture, resultPath, ...flags], { env, encoding: "utf8" });
        assert.ifError(run.error);
        assert.equal(run.status, 0, run.stderr);
        const summary = JSON.parse(readFileSync(resultPath, "utf8"));
        const { results } = summary;
        runs[label] = summary;
        if (!round) continue;
        const rssBytes = Number(run.stderr.match(/(\d+)\s+maximum resident set size/)?.[1]);
        assert(Number.isFinite(rssBytes));
        samples[label].push({
          rssBytes, casesPerSecond: cases.length / summary.evaluation_seconds,
          initializationMs: summary.initialization_seconds * 1000,
          latencyMs: percentiles(results.map(item => item.latency_ms)),
          compilationMs: percentiles(results.map(item => item.compilation_ms)),
          anchors: results.reduce((sum, row) => sum + row.recovery_diagnostics.anchor_hits, 0),
          verifications: results.reduce((sum, row) => sum + row.recovery_diagnostics.verification_attempts, 0),
        });
      }
    }
    const before = new Map(runs.A.results.map(row => [row.id, new Set(row.spans.map(key))]));
    const policies = Object.fromEntries(variants.map(([label]) => {
      const { results } = runs[label];
      const diagnostic = results.flatMap(row => {
        const recoveries = row.recoveries.filter(recovery => !before.get(row.id).has(key(recovery.span)));
        return recoveries.length ? [{ id: row.id, recoveries }] : [];
      });
      const selected = cases.map((test, index) => [test, results[index]])
        .filter(([test]) => !test.id.endsWith("/corrected") && !test.id.endsWith("/after"));
      const [tests, observed] = [selected.map(([test]) => test), selected.map(([, row]) => row)];
      return [label, {
        raw: scores(tests, observed, false),
        contract: scores(tests, observed, true),
        standard: results.reduce((sum, row) => sum + row.spans.length - row.recoveries.length, 0),
        recovered: results.reduce((sum, row) => sum + row.recoveries.length, 0),
        diagnostic,
        samples: samples[label],
      }];
    }));
    console.log(JSON.stringify({ corpus: name, cases: cases.length,
      sha256: runs.A.fixture_sha256, component: runs.A.component_artifact_sha256, policies }));
  }
} finally {
  rmSync(directory, { recursive: true, force: true });
}
