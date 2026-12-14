import assert from "node:assert/strict";
import { createAsyncKfind } from "../packages/kfind/node.js";

const pool = await createAsyncKfind({
  workers: 1,
  maxPendingRequests: 1,
  maxPendingBytes: 1024,
});
const abort = new AbortController();
let issued, active;
const before = process.memoryUsage.rss();
try {
  const matcher = await pool.compile("평가");
  async function* input() {
    yield "평가\n".repeat(1024);
    assert.fail("취소 이후 입력을 요청했습니다");
  }
  await assert.rejects(
    matcher.visitStreamAsync(
      input(),
      () => {
        active = process.memoryUsage.rss();
        issued = performance.now();
        abort.abort();
      },
      { scope: "raw" },
      { workspaceBytes: 1 << 20, batchSize: 1, signal: abort.signal },
    ),
    { name: "AbortError" },
  );
  const observed = performance.now();
  await pool.free();
  const closed = performance.now();
  assert.ok(issued <= observed && observed <= closed);
  console.log(
    (observed - issued).toFixed(3),
    (closed - issued).toFixed(3),
    before,
    active,
    process.memoryUsage.rss(),
  );
} finally {
  await pool.free();
}
