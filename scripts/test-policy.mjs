import assert from "node:assert/strict";
import * as k from "@kfind/kfind";

const key = (row) => row.id;
{
  let calls = 0;
  const encode = TextEncoder.prototype.encodeInto;
  const adapter = k.postgresSearch(
    {
      postgresPredicate: () => ({ candidates: {} }),
      visitMatches: () => assert.fail("over-budget field reached matcher"),
    },
    ["body"],
  );
  try {
    TextEncoder.prototype.encodeInto = function (...args) {
      calls++;
      return encode.apply(this, args);
    };
    for (const [body, maxCandidateBytes, expected] of [
      ["a".repeat(64 * 1024 * 1024), 1024, 0],
      ["가".repeat(8192), 8192, 1],
    ]) {
      calls = 0;
      const page = await adapter.withPolicy({ maxCandidateBytes })(
        [{ body }],
        2,
        key,
        assert.fail,
      );
      assert.equal(page.reason, "candidate-bytes");
      assert.equal(calls, expected);
    }
  } finally {
    TextEncoder.prototype.encodeInto = encode;
  }
}
const engine = await k.createKfind();
for (const transport of ["sync", "shared", "message"]) {
  const sync = transport === "sync";
  const matcher = sync
    ? await engine.compile("a", { mode: "literal" })
    : await k.compileAsync("a", { mode: "literal" }, undefined, transport);
  try {
    if (!sync) {
      const byteBound = await matcher.visitMatchesAsync(
        "a".repeat(64),
        () => false,
        { scope: "raw" },
        { batchBytes: 4096 },
      );
      assert.equal(byteBound.stopped, true);
      assert.equal(byteBound.consumed, 1);
      assert.ok(byteBound.maxBatchSize < 64);
    }
    for (const db of ["postgres", "mysql", "mongo"]) {
      const search = k[db + "Search" + (sync ? "" : "Async")];
      if (sync) {
        const array = db === "mongo";
        const adapter = search(matcher, [
          "title",
          array ? "parts.body" : "body",
        ]);
        const row = (id, body) =>
          array
            ? { id, title: "가", parts: [{ body: null }, { body }] }
            : { id, title: "가", body };
        for (const text of [
          "",
          "abc",
          "한글",
          "한".normalize("NFD"),
          "😀",
          "x".repeat(4095) + "😀가",
        ]) {
          const bytes = 6 + Buffer.byteLength(text);
          for (const delta of [-1, 0, 1, Infinity]) {
            const visit = adapter.withPolicy(
              delta === Infinity ? {} : { maxCandidateBytes: bytes + delta },
            );
            const result = await visit(
              [row(1, null), row(2, text)],
              3,
              key,
              () => true,
            );
            const accepted = delta >= 0;
            assert.deepEqual(
              [
                result.reason,
                result.bytes,
                result.candidates,
                result.lastVerified,
              ],
              accepted
                ? ["exhausted", bytes, 2, 2]
                : ["candidate-bytes", 3, 1, 1],
            );
            if (delta === 0)
              assert.equal(
                (await visit([row(3, "")], 3, key, assert.fail)).reason,
                "candidate-bytes",
              );
          }
        }
      }
      const visit = (await search(matcher, ["title", "body"])).withPolicy({});
      const rows = [1, 2, 3].map((id) => ({ id, title: "a", body: "aa" }));
      const seen = [];
      const page = await visit(rows, 10, key, (r, field) => {
        seen.push([r.id, field]);
        return r.id !== 2;
      });
      assert.deepEqual(seen, [
        [1, "title"],
        [1, "body"],
        [1, "body"],
        [2, "title"],
      ]);
      assert.deepEqual(
        [
          page.reason,
          page.exhausted,
          page.lastVerified,
          page.documents,
          page.candidates,
          page.bytes,
        ],
        ["consumer-stop", false, 1, 1, 2, 6],
      );
      for (const size of [1, 2, 255, 256, 257]) {
        const array = db === "mongo";
        const fields = array ? ["sections.body"] : ["body"];
        const data = [1, 2, 3].map((id) => {
          const body = "a".repeat(size);
          return array
            ? { id, sections: [{ body: null }, { body: "x" }, { body }] }
            : { id, body };
        });
        const adapter = await search(matcher, fields);
        const capture = (out, stop) => (r, field, hit) => {
          out.push([r.id, field, hit]);
          return r.id !== stop;
        };
        const all = [];
        await adapter.withPolicy({})(data, 10, key, capture(all));
        assert.equal(all.length, 3 * size);
        for (const stop of [1, 2, 3]) {
          const run = adapter.withPolicy({});
          const partial = [];
          const state = await run(data, 10, key, capture(partial, stop));
          assert.equal(state.reason, "consumer-stop");
          assert.equal(state.lastVerified ?? 0, stop - 1);
          assert.equal(partial.length, (stop - 1) * size + 1);
          partial.pop();
          const rest = data.filter((r) => r.id > (state.lastVerified ?? 0));
          assert.equal(
            (await run(rest, 10, key, capture(partial))).exhausted,
            true,
          );
          assert.deepEqual(partial, all);
          assert.equal(state.candidates, stop);
        }
      }
    }
  } finally {
    matcher.free();
  }
}
engine.free();
