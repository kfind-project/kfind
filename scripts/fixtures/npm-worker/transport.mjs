import { Worker } from "node:worker_threads";
import assert from "node:assert/strict";
import { prepareWorker } from "./node_modules/@kfind/kfind/bin/match-consumer.js";

for (const scope of ["raw", "comments"]) {
  const worker = new Worker(
    new URL("./node_modules/@kfind/kfind/bin/node-matches.js", import.meta.url),
  );
  try {
    let start, first, ack, bytes, received;
    worker.on("message", (message) => {
      if (message.batch) {
        received = performance.now();
        first ??= received - start;
        bytes += message.bytes;
      }
    });
    const post = worker.postMessage.bind(worker);
    worker.postMessage = (request) => {
      if (request.kind === "ack") ack += performance.now() - received;
      post(request);
    };
    const matcher = await prepareWorker(
      worker,
      "걷다",
      {},
      undefined,
      undefined,
      "message",
    );
    const body = "길을 걸었다. 매일 걷고 있다. ".repeat(512);
    const text =
      "x".repeat(1048576) +
      "\n" +
      (scope === "raw" ? body : "/* " + body + " */");
    for (const batchSize of [16, 128]) {
      for (let i = 0; i <= 5; i++) {
        bytes = ack = 0;
        first = undefined;
        start = performance.now();
        const r = await matcher.visitMatchesAsync(
          text,
          () => true,
          { scope, extension: "rs" },
          { batchSize },
        );
        const ms = performance.now() - start;
        assert.equal(r.consumed, 1024);
        assert.equal(r.progress.enumeration, "complete");
        if (i)
          console.log(
            JSON.stringify({
              scope,
              batchSize,
              first,
              ms,
              bytes,
              ack,
              peak: r.maxBatchBytes,
            }),
          );
      }
    }
    await matcher.free();
  } finally {
    await worker.terminate();
  }
}
