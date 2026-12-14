import assert from "node:assert/strict";
import { monitorEventLoopDelay } from "node:perf_hooks";
import { pathToFileURL } from "node:url";

const [, , entry, size, concurrency, pattern, lease] = process.argv;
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
    const queries = [
      "n:평가 v:마감되다",
      "n:보고서 v:작성하다",
      "n:권한 v:부여하다",
    ];
    const texts = [
      "평가가 마감되었다.",
      "보고서를 작성했다.",
      "권한을 부여했다.",
    ];
    const morphology = ["smart", "fuzzy", "precise"].includes(pattern);
    const query = morphology
      ? queries[i % 3]
      : pattern === "same"
        ? "평가"
        : "평가" + i;
    const text = morphology ? texts[i % 3] : query;
    const options = morphology
      ? { fuzzy: pattern === "fuzzy", precise: pattern === "precise" }
      : { mode: "literal" };
    const start = performance.now();
    async function search(matcher) {
      const spans = [];
      await matcher.visitMatchesAsync(text, (hit) => {
        spans.push([hit.start, hit.end]);
      });
      assert.deepEqual(spans, [
        [0, morphology ? text.length - 1 : text.length],
      ]);
    }
    if (lease === "scoped") {
      await pool.withMatcher(query, options, search);
    } else {
      const matcher = pool
        ? await pool.compile(query, options)
        : await sdk.compileAsync(query, options);
      try {
        await search(matcher);
      } finally {
        matcher.free();
      }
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
