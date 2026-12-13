import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [baseline, candidate, fixture, resources] = process.argv.slice(2).map(value => resolve(value));
assert(resources, "usage: node recovery-throughput.mjs BASELINE CANDIDATE FIXTURE RESOURCES [POLICY [CANDIDATE_RESOURCES]]");
const environment = directory => ({
  ...process.env,
  KFIND_FULL_POS_LEXICON: join(directory, "lexicon.bin"),
  KFIND_ENRICHED_PREDICATES: join(directory, "predicates.enriched.tsv"),
  KFIND_COMPONENT_RESOURCE: join(directory, "morphology-component-compact.kfc"),
});
const baselineEnv = environment(resources);
const candidateEnv = process.argv[7] ? environment(resolve(process.argv[7])) : baselineEnv;
const directory = mkdtempSync(join(tmpdir(), "kfind-recovery-third-"));
const reportPath = join(directory, "report.json");
const builds = [{ label: "baseline", binary: baseline, samples: [] },
  { label: "candidate", binary: candidate, samples: [] }];

function percentiles(unsorted) {
  assert(unsorted.length && unsorted.every(Number.isFinite));
  const values = unsorted.toSorted((a, b) => a - b);
  return Object.fromEntries([50, 95, 99].map(p => [`p${p}`, values[Math.ceil(values.length * p / 100) - 1]]));
}

try {
  for (let round = 0; round <= 5; round++) {
    for (const build of round % 2 ? builds.toReversed() : builds) {
      const run = spawnSync("/usr/bin/time", ["-lp", build.binary, "robustness", "full-pos",
        build.label === "candidate" ? process.argv[6] ?? "exploratory" : "exploratory",
        fixture, reportPath], { env: build.label === "candidate" ? candidateEnv : baselineEnv, encoding: "utf8" });
      assert.ifError(run.error);
      assert.equal(run.status, 0, run.stderr);
      const { fixture_sha256, initialization_seconds, evaluation_seconds, results } =
        JSON.parse(readFileSync(reportPath, "utf8"));
      const rssBytes = Number(run.stderr.match(/(\d+)\s+maximum resident set size/)?.[1]);
      assert(Number.isFinite(rssBytes));
      if (!round) continue;
      const latencyMs = percentiles(results.map(row => row.latency_ms));
      const compilation = results.map(row => row.compilation_ms);
      build.samples.push({
        fixture: fixture_sha256,
        cases: results.length,
        initializationSeconds: initialization_seconds,
        casesPerSecond: results.length / evaluation_seconds,
        p95ms: latencyMs.p95,
        latencyMs,
        ...(compilation.every(Number.isFinite) ? { compilationMs: percentiles(compilation) } : {}),
        anchorHits: results.reduce((count, row) => count + row.recovery_diagnostics.anchor_hits, 0),
        verificationAttempts: results.reduce((count, row) => count + row.recovery_diagnostics.verification_attempts, 0),
        rss: rssBytes,
      });
    }
  }
  assert.equal(new Set(builds.flatMap(build => build.samples.map(sample => sample.fixture))).size, 1);
  console.log(JSON.stringify(builds, null, 2));
} finally {
  rmSync(directory, { recursive: true, force: true });
}
