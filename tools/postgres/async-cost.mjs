import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { monitorEventLoopDelay } from "node:perf_hooks";
import { setTimeout as delay } from "node:timers/promises";
import { compileAsync, createKfind } from "../../packages/kfind/node.js";

const mode = process.argv[2];
const count = Number(process.argv[3]);
const text = "API ".repeat(count);
const source = { scope: "raw", details: true };
const digest = createHash("sha256");
const loop = monitorEventLoopDelay({ resolution: 1 });
loop.enable();
await delay(5);
const start = performance.now();
const engine = mode === "sync" ? await createKfind() : undefined;
const matcher = await (engine ? engine.compile : compileAsync)("API", {
  mode: "literal",
});
const ready = performance.now();
let first,
  seen = 0,
  wait = 0,
  stats;
function emit(hit) {
  first ??= performance.now();
  digest.update(JSON.stringify(hit));
  seen++;
  if (mode === "slow" && seen % 256 === 0) {
    const now = performance.now();
    return delay(3).then(() => {
      wait += performance.now() - now;
    });
  }
}
try {
  stats = engine
    ? { progress: matcher.visitMatches(text, emit, source) }
    : await matcher.visitMatchesAsync(text, emit, source);
  const end = performance.now();
  assert.equal(stats.progress.enumeration, "complete");
  assert.equal(seen, count);
  await delay(5);
  console.log(
    JSON.stringify({
      mode,
      count,
      init: ready - start,
      first: first - ready,
      total: end - ready,
      wait,
      loopP99: loop.percentile(99) / 1e6,
      loopMax: loop.max / 1e6,
      rssKiB: process.resourceUsage().maxRSS,
      hash: digest.digest("hex"),
      ...stats,
    }),
  );
} finally {
  loop.disable();
  matcher.free();
  engine?.free();
}
