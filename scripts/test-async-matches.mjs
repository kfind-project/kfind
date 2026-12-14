import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";
import { compileAsync, createKfind } from "../packages/kfind/node.js";

const engine = await createKfind();
try {
  for (const [query, options, text, source] of [
    ["API", { mode: "literal" }, "API ".repeat(1000), { scope: "raw" }],
    [
      "영화",
      { fuzzyRecall: true },
      "😀 영화 를 봤다. 영화".normalize("NFD"),
      { scope: "raw" },
    ],
    [
      "v:걷다",
      { precise: true },
      "길을 **걸었다**.",
      { scope: "text", extension: "md" },
    ],
    [
      "v:만들다",
      { fuzzy: true },
      "// 만들었다",
      { scope: "comments", extension: "js" },
    ],
  ]) {
    const sync = await engine.compile(query, options);
    const matcher = await compileAsync(query, options);
    try {
      const expected = [],
        observed = [];
      source.details = true;
      const progress = sync.visitMatches(
        text,
        (hit) => {
          expected.push(hit);
        },
        source,
      );
      assert.ok(expected.length);
      const report = await matcher.visitMatchesAsync(
        text,
        async (hit) => {
          if (!observed.length) await delay(5);
          observed.push(hit);
        },
        source,
        { batchSize: 17, batchBytes: 4096 },
      );
      assert.deepEqual(observed, expected);
      assert.deepEqual(report.progress, progress);
      assert.equal(report.consumed, expected.length);
      assert.ok(report.maxBatchBytes <= 4096 && report.maxBatchSize <= 17);
      const stopped = await matcher.visitMatchesAsync(
        text,
        async () => false,
        source,
        { batchSize: 1 },
      );
      assert.equal(stopped.consumed, 1);
      assert.equal(stopped.stopped, true);
      assert.equal(stopped.progress.enumeration, "stopped");
      await assert.rejects(
        matcher.visitMatchesAsync(text, () => {}, source, { batchBytes: 1 }),
        RangeError,
      );
    } finally {
      matcher.free();
      sync.free();
    }
  }
} finally {
  engine.free();
}

for (const reason of ["abort", "reject", "free"]) {
  const matcher = await compileAsync("API", { mode: "literal" });
  const controller = new AbortController();
  let calls = 0;
  try {
    await assert.rejects(
      matcher.visitMatchesAsync(
        "API ".repeat(10000),
        async () => {
          calls++;
          if (reason === "abort") controller.abort(new Error("abort"));
          if (reason === "free") matcher.free();
          if (reason === "reject") throw new Error("reject");
        },
        { scope: "raw" },
        { signal: controller.signal },
      ),
      new RegExp(reason),
    );
    assert.equal(calls, 1);
  } finally {
    matcher.free();
  }
}
