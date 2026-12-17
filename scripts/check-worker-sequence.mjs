import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";

const { createAsyncKfind } = await import(pathToFileURL(process.argv[2]));
for (const transport of ["shared", "message"]) {
  for (const [maxPendingRequests, maxPendingBytes] of [
    [0, 1024],
    [1, 0],
    [0, 0],
    [1, 1024],
  ]) {
    const engine = await createAsyncKfind({
      workers: 1,
      maxPendingRequests,
      maxPendingBytes,
      transport,
    });
    try {
      for (let i = 0; i < 1000; i++) {
        await engine.withMatcher("a", { mode: "literal" }, async (matcher) => {
          for (const text of ["a", "b"]) {
            const hits = [];
            await matcher.visitMatchesAsync(
              text,
              (hit) => hits.push([hit.start, hit.end]),
              { scope: "raw" },
            );
            assert.deepEqual(hits, text === "a" ? [[0, 1]] : []);
          }
        });
      }
    } finally {
      await engine.free();
    }
    assert.equal(
      process.getActiveResourcesInfo().includes("MessagePort"),
      false,
    );
    console.log(transport, maxPendingRequests, maxPendingBytes, 1000);
  }
}
