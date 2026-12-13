import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [binary, resources, policy = "exploratory"] = process.argv.slice(2);
assert(binary && resources, "usage: node recovery-density.mjs RUNNER RESOURCES");
const env = {
  ...process.env,
  KFIND_FULL_POS_LEXICON: join(resources, "lexicon.bin"),
  KFIND_COMPONENT_RESOURCE: join(resources, "morphology-component-compact.kfc"),
  KFIND_ENRICHED_PREDICATES: join(resources, "predicates.enriched.tsv"),
};
const dir = mkdtempSync(join(tmpdir(), "recovery-density-"));
const fixture = join(dir, "fixture.jsonl");
const output = join(dir, "result.json");
try {
  for (const count of [1, 8, 64, 512]) {
    const text = "쇼핑배를 ".repeat(count);
    writeFileSync(fixture, JSON.stringify({ id: String(count), query: "쇼핑백", pos: "noun",
      text, expected: true, gold_byte_start: 0, gold_byte_end: 12 }) + "\n");
    const expected = Array.from({ length: count }, (_, i) => ({ byte_start: 13 * i, byte_end: 13 * i + 12 }));
    for (const mode of ["trace", "morphology", "syntax"]) {
      for (let round = 0; round <= (mode === "trace" ? 0 : 5); round++) {
        const flags = mode === "morphology" ? [] : [mode];
        const run = spawnSync("/usr/bin/time", ["-lp", binary, "robustness", "full-pos",
          policy, fixture, output, ...flags], { env, encoding: "utf8" });
        assert.ifError(run.error);
        assert.equal(run.status, 0, run.stderr);
        const { fixture_sha256: sha256, initialization_seconds, results: [result] } =
          JSON.parse(readFileSync(output, "utf8"));
        assert.deepEqual(result.spans, expected);
        assert.deepEqual(result.cores, expected.map(({ byte_start }) => ({ byte_start, byte_end: byte_start + 9 })));
        const { verification_attempts: attempts, anchor_hits: anchors } = result.recovery_diagnostics;
        if (mode === "trace") {
          const reused = result.recovery_trace.filter(row => row.stage === "ReusedVerification").length;
          console.log(JSON.stringify({ count, mode, sha256, anchors, attempts, reused }));
        } else if (round) {
          const rss = Number(run.stderr.match(/(\d+)\s+maximum resident set size/)[1]);
          const search = result.latency_ms - result.compilation_ms;
          console.log(JSON.stringify({ count, mode, round, initialization_seconds, search, rss, attempts }));
        }
      }
    }
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
