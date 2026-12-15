import { createAsyncKfind } from "@kfind/kfind";
import assert from "node:assert/strict";
const pool = await createAsyncKfind({
  workers: 1,
  maxPendingRequests: 1,
  maxPendingBytes: 50,
  transport: "message",
});
try {
  for (let i = 0; i < 100; i++) {
    const controller = new AbortController();
    await assert.rejects(
      pool.withMatcher("가", { mode: "literal" }, (m) =>
        m.visitMatchesAsync("가가", () => controller.abort(), undefined, {
          batchSize: 1,
          signal: controller.signal,
        }),
      ),
      { name: "AbortError" },
    );
    const result = await pool.withMatcher("가", { mode: "literal" }, (m) =>
      m.visitMatchesAsync("가", () => true),
    );
    assert.equal(result.consumed, 1);
  }
} finally {
  await pool.free();
}
