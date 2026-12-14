import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";
import {
  compileAsync,
  createKfind,
  postgresSearchAsync,
} from "../packages/kfind/node.js";

const batched = await compileAsync("평가", { mode: "literal" });
try {
  const flow = { inputCount: 4, inputBytes: 16, batchSize: 1 };
  const inputs = ["평", "가", "😀평가"];
  const hits = [];
  const report = await batched.visitBatchAsync(
    inputs,
    async (index, hit) => {
      await delay(1);
      hits.push([index, hit.start, hit.end]);
    },
    { scope: "raw" },
    flow,
  );
  assert.deepEqual(hits, [[2, 2, 4]]);
  assert.equal(report.progress.length, 3);
  for (const smaller of [{ inputCount: 2 }, { inputBytes: 15 }]) {
    await assert.rejects(
      batched.visitBatchAsync(inputs, assert.fail, {}, { ...flow, ...smaller }),
      RangeError,
    );
  }
  const search = await postgresSearchAsync(batched, ["a", "b"]);
  const rows = [
    { a: null, b: "평가" },
    { a: "평가", b: "평가" },
    { a: null, b: null },
  ];
  const order = [];
  const page = await search.visitMatchesAsync(
    rows,
    3,
    (row, field) => {
      order.push([rows.indexOf(row), field]);
    },
    flow,
  );
  assert.deepEqual(order, [
    [0, "b"],
    [1, "a"],
    [1, "b"],
  ]);
  assert.equal(page.documents, 2);
  assert.equal(page.exhausted, true);
  await assert.rejects(
    search.visitMatchesAsync(
      [{ a: "평가".repeat(3), b: null }],
      1,
      assert.fail,
      flow,
    ),
    RangeError,
  );
} finally {
  batched.free();
}

const engine = await createKfind();
try {
  const regions = ["평", "가", "😀평가", "평가"].map((text, index) => ({
    text,
    location: {
      kind: "xml",
      part: "word/document.xml",
      paragraph: index + 1,
      cells: [],
    },
  }));
  const doc = { id: "report", format: "docx", pagesWithoutText: [], regions };
  const literal = await engine.compile("평가", { mode: "literal" });
  try {
    const found = [];
    const visited = engine.visitDocument(
      doc,
      literal,
      ({ id, region, location, match }) => {
        found.push([id, region, location.paragraph, match.start, match.end]);
      },
    );
    assert.deepEqual(found, [
      ["report", 2, 3, 2, 4],
      ["report", 3, 4, 0, 2],
    ]);
    assert.equal(visited.complete, true);
    assert.equal(visited.progress.length, 4);
    const stop = engine.visitDocument(doc, literal, () => false);
    assert.equal(stop.complete, false);
    assert.equal(stop.progress.length, 3);
  } finally {
    literal.free();
  }
  for (const [query, options, text, source] of [
    ["API", { mode: "literal" }, "API ".repeat(1000), { scope: "raw" }],
    [
      "영화",
      { fuzzy: true },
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
