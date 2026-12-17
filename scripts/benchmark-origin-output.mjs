import { spawnSync } from "node:child_process";
import { strict as assert } from "node:assert";
import { createHash } from "node:crypto";

const bins = process.argv.slice(2);
assert.equal(bins.length, 2);
const input = "😀 길을 걸었다.\n".repeat(2000);
const digest = (value) => createHash("sha256").update(value).digest("hex");
for (const flags of [[], ["--count"], ["--json"]]) {
  const runs = bins.map(() => []);
  const outputs = [];
  for (let i = 0; i <= 21; i++) {
    for (const j of i % 2 ? [1, 0] : [0, 1]) {
      const start = performance.now();
      const result = spawnSync(bins[j], [
        "--resource-profile", "minimal", "--threads", "1", ...flags, "v:걷다",
      ], { input, maxBuffer: 8 * 1024 * 1024 });
      const ms = performance.now() - start;
      assert.equal(result.status, 0, String(result.stderr));
      if (i) runs[j].push(ms);
      if (!i) outputs[j] = result.stdout;
      else assert.deepEqual(result.stdout, outputs[j]);
    }
  }
  const normalize = (buffer) => buffer.toString().trim().split("\n").map((s) =>
    JSON.parse(s, (key, value) => key === "fine_pos" ? undefined : value));
  if (flags.includes("--json")) assert.deepEqual(...outputs.map(normalize));
  else assert.deepEqual(...outputs);
  const summary = runs.map((run, i) => {
    const sorted = run.toSorted((a, b) => a - b);
    return { median: sorted[10], p95: sorted[19], bytes: outputs[i].length };
  });
  console.log(JSON.stringify({ flags, input: digest(input), summary, runs }));
}
