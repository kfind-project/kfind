import assert from "node:assert/strict";
import { monitorEventLoopDelay } from "node:perf_hooks";
import { pathToFileURL } from "node:url";

const [, , entry, size, concurrency, pattern] = process.argv;
const sdk = await import(pathToFileURL(entry));
const workers = Number(size);
const pool = workers
  ? await sdk.createAsyncKfind({
      workers,
      maxPendingRequests: 100,
      maxPendingBytes: 4096,
    })
  : undefined;
const delay = monitorEventLoopDelay({ resolution: 1 });
const latency = [];
let next = 0;
async function user() {
  while (next < 100) {
    const i = next++;
    const query = pattern === "same" ? "평가" : "평가" + i;
    const start = performance.now();
    const matcher = pool
      ? await pool.compile(query, { mode: "literal" })
      : await sdk.compileAsync(query, { mode: "literal" });
    try {
      const spans = [];
      await matcher.visitMatchesAsync(query, (hit) => {
        spans.push([hit.start, hit.end]);
      });
      assert.deepEqual(spans, [[0, query.length]]);
    } finally {
      matcher.free();
    }
    latency.push(performance.now() - start);
  }
}
delay.enable();
const start = performance.now();
try {
  await Promise.all(Array.from({ length: Number(concurrency) }, user));
} finally {
  await pool?.free();
}
const total = performance.now() - start;
delay.disable();
latency.sort((a, b) => a - b);
assert.equal(latency.length, 100);
console.log(
  size,
  concurrency,
  pattern,
  ...[total, latency[49], latency[94], latency[98], delay.max / 1e6].map((n) =>
    n.toFixed(2),
  ),
  process.resourceUsage().maxRSS,
);
