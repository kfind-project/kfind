import assert from "node:assert/strict";
import { createKfind } from "@kfind/kfind";
import { serve } from "./node_modules/@kfind/kfind/bin/match-producer.js";

// Observe the actual visitor and cursor boundaries without transport overhead.
const engine = await createKfind();
const options = { mode: "literal" };
const matcher = await engine.compile("가", options);
let opened,
  visits,
  live = 0,
  receive,
  reply;
const visit = matcher.visitMatches.bind(matcher);
matcher.visitMatches = (text, emit, source) => {
  opened++;
  return visit(
    text,
    (h) => {
      visits++;
      return emit(h);
    },
    source,
  );
};
if (matcher.literalCursor) {
  const open = matcher.literalCursor.bind(matcher);
  matcher.literalCursor = (...args) => {
    const cursor = open(...args);
    opened++;
    live++;
    return {
      advance() {
        const hit = cursor.advance();
        if (hit) visits++;
        return hit;
      },
      progress: () => cursor.progress(),
      free() {
        cursor.free();
        live--;
      },
    };
  };
}
serve(
  async () => ({ compile: () => matcher, free() {} }),
  (fn) => (receive = fn),
  (msg) => (reply = msg),
);
await receive({ kind: "compile", query: "가", options });
let requestId = 0;
for (const count of [0, 1, 16, 17, 128, 129, 1024, 2048, 4096, 16384]) {
  for (const batchSize of [1, 16, 128]) {
    opened = visits = 0;
    const text = (count ? "🙂" : "") + "가 ".repeat(count);
    const batchBytes = count === 17 ? 110 : 262144;
    const start = performance.now();
    await receive({
      kind: "visit",
      text,
      batchSize,
      batchBytes,
      requestId: ++requestId,
    });
    const first = performance.now() - start;
    let n = 0,
      batches = 0,
      bytes = 0,
      peak = 0;
    while (reply.batch) {
      batches++;
      bytes += reply.bytes;
      peak = Math.max(peak, reply.bytes);
      assert(reply.bytes <= batchBytes && reply.batch.length <= batchSize);
      for (const h of reply.batch) assert.equal(h.start, 2 + 2 * n++);
      await receive({ kind: "ack", requestId, batchId: reply.batchId });
      if (!matcher.literalCursor && performance.now() - start > 2000) break;
    }
    const ms = performance.now() - start;
    if (!reply.batch) {
      assert.equal(reply.value.enumeration, "complete");
      assert.equal(n, count);
    }
    if (matcher.literalCursor) {
      assert.equal(opened, 1);
      assert.equal(visits, count);
      assert.equal(live, 0);
    }
    console.log(
      JSON.stringify({
        count,
        batchSize,
        opened,
        visits,
        batches,
        bytes,
        peak,
        first,
        ms,
        n,
        live,
      }),
    );
    if (reply.batch)
      await receive({
        kind: "ack",
        requestId,
        batchId: reply.batchId,
        stopped: true,
      });
  }
}
matcher.free();
engine.free();
