import { Worker } from "node:worker_threads";
import { workerPool } from "./node_modules/@kfind/kfind/bin/match-consumer.js";
import assert from "node:assert/strict";
const leased = new Set();
let created = 0,
  closed = 0;
const pool = workerPool(
  () => {
    const worker = new Worker(
      new URL(
        "./node_modules/@kfind/kfind/bin/node-matches.js",
        import.meta.url,
      ),
    );
    created++;
    let releasing = false;
    const post = worker.postMessage.bind(worker);
    worker.postMessage = (request) => {
      if (request.kind === "compile") {
        assert(!leased.has(worker));
        leased.add(worker);
      }
      if (request.kind === "release") releasing = true;
      post(request);
    };
    worker.on("message", (m) => {
      if (releasing && m.value === true) {
        assert(leased.delete(worker));
        releasing = false;
      }
    });
    worker.on("exit", () => {
      closed++;
      leased.delete(worker);
    });
    return worker;
  },
  {
    workers: 1,
    maxPendingRequests: 1,
    maxPendingBytes: 50,
  },
  undefined,
  "message",
);
try {
  for (let i = 0; i < 100; i++) {
    const controller = new AbortController();
    await assert.rejects(
      pool.withMatcher("걷다", {}, (m) =>
        m.visitMatchesAsync(
          "// 걸었다. 걷고 있다.",
          () => controller.abort(),
          { scope: i % 2 ? "comments" : "raw", extension: "rs" },
          {
            batchSize: 1,
            signal: controller.signal,
          },
        ),
      ),
      { name: "AbortError" },
    );
    const result = await pool.withMatcher("걷다", {}, (m) =>
      m.visitMatchesAsync("걸었다.", () => true),
    );
    assert.equal(result.consumed, 1);
  }
  await assert.rejects(
    pool.withMatcher("걷다", {}, (m) =>
      m.visitMatchesAsync("걸었다.", () => {
        throw Error("consumer");
      }),
    ),
    /consumer/,
  );
  await assert.rejects(
    pool.withMatcher("걷다", {}, (m) =>
      m.visitMatchesAsync("걸었다.", assert.fail, {}, { batchBytes: 1 }),
    ),
    /batchBytes/,
  );
} finally {
  await pool.free();
}
assert.equal(created, closed);
assert.equal(leased.size, 0);
console.log({ created, closed, leased: leased.size });
