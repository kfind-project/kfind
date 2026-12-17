import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";

const entries = process.argv.slice(2);
assert.equal(entries.length, 2);
const body = "a".repeat(64 * 1024 * 1024);
const cases = [];
for (const entry of entries) {
  const k = await import(pathToFileURL(entry));
  const engine = await k.createKfind();
  const matcher = await engine.compile("a", { mode: "literal" });
  const adapter = k.postgresSearch(matcher, ["body"]);
  const pool = await k.createAsyncKfind({
    workers: 1,
    maxPendingRequests: 1,
    maxPendingBytes: 1024,
  });
  const key = () => 1;
  const emit = () => true;
  const rows = [{ body: "a".repeat(256) }];
  const large = [{ body }];
  cases.push({
    async reject() {
      assert.equal(
        (
          await adapter.withPolicy({ maxCandidateBytes: 1024 })(
            large,
            2,
            key,
            emit,
          )
        ).reason,
        "candidate-bytes",
      );
    },
    async accepted() {
      assert.equal(
        (
          await adapter.withPolicy({ maxCandidateBytes: 256 })(
            rows,
            2,
            key,
            emit,
          )
        ).bytes,
        256,
      );
    },
    async visit() {
      assert.equal((await adapter.visitMatches(rows, 2, emit)).documents, 1);
    },
    async worker() {
      await pool.withMatcher("a", { mode: "literal" }, async (m) => {
        assert.equal(
          (await m.visitMatchesAsync("a", emit, { scope: "raw" })).consumed,
          1,
        );
      });
    },
    async close() {
      await pool.free();
      matcher.free();
      engine.free();
    },
  });
}
try {
  for (const name of ["reject", "accepted", "visit", "worker"]) {
    const results = [[], []];
    const n = name === "reject" ? 1 : 20;
    for (let round = 0; round <= 21; round++) {
      for (const index of round % 2 ? [0, 1] : [1, 0]) {
        const start = performance.now();
        for (let i = 0; i < n; i++) await cases[index][name]();
        if (round)
          results[index].push(
            Math.round(((performance.now() - start) * 1000) / n),
          );
      }
    }
    console.log(name, JSON.stringify(results));
  }
} finally {
  for (const c of cases) await c.close();
}
