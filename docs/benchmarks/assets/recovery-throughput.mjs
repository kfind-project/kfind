import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [before, after, fixture, resourceDir] = process.argv.slice(2).map((item) => resolve(item));
const directory = mkdtempSync(join(tmpdir(), "kfind-recovery-performance-"));
const resultPath = join(directory, "run.json");
const env = {
  ...process.env,
  KFIND_FULL_POS_LEXICON: join(resourceDir, "lexicon.bin"),
  KFIND_ENRICHED_PREDICATES: join(resourceDir, "predicates.enriched.tsv"),
  KFIND_COMPONENT_RESOURCE: join(resourceDir, "morphology-component-compact.kfc"),
};
const builds = [{ label: "baseline", binary: before, samples: [] },
                { label: "candidate", binary: after, samples: [] }];
try {
  for (let round = 0; round <= 5; round++) {
    for (const build of round % 2 ? builds.toReversed() : builds) {
      const command = spawnSync("/usr/bin/time", ["-lp", build.binary, "robustness", "full-pos",
        "exploratory", fixture, resultPath], { env, encoding: "utf8" });
      assert.ifError(command.error);
      assert.equal(command.status, 0, command.stderr);
      const result = JSON.parse(readFileSync(resultPath, "utf8"));
      const latencies = result.results.map((row) => row.latency_ms).sort((a, b) => a - b);
      assert(latencies.length > 0 && latencies.every(Number.isFinite));
      const rss = Number(command.stderr.match(/(\d+)\s+maximum resident set size/)?.[1]);
      assert(Number.isFinite(rss), command.stderr);
      if (round) build.samples.push({
        initializationSeconds: result.initialization_seconds,
        casesPerSecond: latencies.length / result.evaluation_seconds,
        p95ms: latencies[Math.ceil(latencies.length * 0.95) - 1],
        rss,
        fixture: result.fixture_sha256,
        cases: latencies.length,
      });
    }
  }
  console.log(JSON.stringify(builds));
} finally {
  rmSync(directory, { recursive: true, force: true });
}
