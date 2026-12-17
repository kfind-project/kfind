import assert from "node:assert/strict";
import { EventEmitter, once } from "node:events";
import { workerPool } from "../packages/kfind/bin/match-consumer.js";
import { Readable } from "node:stream";
import { setTimeout as delay } from "node:timers/promises";
import {
  compileAsync,
  createAsyncKfind,
  createKfind,
  postgresSearchAsync,
} from "../packages/kfind/node.js";

for (const outcome of ["return", "throw", "exit", "shutdown"]) {
  const worker = new EventEmitter();
  let releases = 0;
  worker.postMessage = ({ kind }) => {
    if (kind === "release") {
      releases++;
      worker.emit("returning");
    } else worker.emit("message", { value: true });
  };
  worker.terminate = () => {};
  const pool = workerPool(() => worker, {
    workers: 1,
    maxPendingRequests: 0,
    maxPendingBytes: 0,
  });
  const returning = once(worker, "returning");
  const original = new Error("callback failed");
  let settled = false;
  const task = pool
    .withMatcher("a", {}, (matcher) => {
      if (outcome === "throw") throw original;
      assert.equal(matcher.free(), undefined);
      return 42;
    })
    .finally(() => {
      settled = true;
    });
  const result =
    outcome === "throw"
      ? assert.rejects(task, (error) => error === original)
      : task.then((value) => assert.equal(value, 42));
  await returning;
  await assert.rejects(pool.compile("b"), /queue limit/);
  assert.equal(settled, false);
  if (outcome === "exit") worker.emit("exit", 1);
  else if (outcome === "shutdown") await pool.free();
  else worker.emit("message", { value: true });
  await result;
  assert.equal(releases, 1);
  await pool.free();
}

const ordinary = await createAsyncKfind({
  workers: 1,
  maxPendingRequests: 2,
  maxPendingBytes: 128,
  transport: "message",
});
try {
  assert.equal(ordinary.transport, "message");
  await ordinary.withMatcher("걷다", {}, async (m) => {
    const text = "길을 걸었다. 매일 걷고 있다.";
    for (const [input, source, expected] of [
      [
        text,
        { scope: "raw" },
        [
          [3, 6],
          [11, 13],
        ],
      ],
      [
        '"걷고"; // ' + text + "\r\n/* 걷고 */",
        { scope: "comments", extension: "rs" },
        [
          [12, 15],
          [20, 22],
          [31, 33],
        ],
      ],
    ]) {
      const hits = [];
      const r = await m.visitMatchesAsync(
        input,
        (h) => hits.push([h.start, h.end]),
        source,
        { batchSize: 16, batchBytes: 128 },
      );
      assert.deepEqual(hits, expected);
      assert.equal(r.maxBatchSize, 1);
      assert.equal(r.progress.enumeration, "complete");
    }
    const seen = [];
    const stopped = await m.visitBatchAsync(
      ["", "미적중", text, text],
      async (i, hit) => {
        await delay(2);
        seen.push([i, hit.start]);
        return seen.length < 3;
      },
      { scope: "raw" },
      { inputCount: 4, inputBytes: 512, batchSize: 1 },
    );
    assert.deepEqual(seen, [
      [2, 3],
      [2, 11],
      [3, 3],
    ]);
    assert(stopped.stopped);
    assert.equal(stopped.progress.at(-1).enumeration, "stopped");
    assert.equal((await m.visitMatchesAsync(text, () => true)).consumed, 2);
  });
  await ordinary.withMatcher("n:영화", { fuzzy: true }, async (m) => {
    const r = await m.visitOccurrencesAsync(
      "영화 를 봤다. 영화 를 봤다.",
      (h) => {
        assert.equal(h.alternatives.length, 1);
      },
      { maxPendingMatches: 2, occurrenceLimit: 1, scope: "raw" },
      { batchSize: 1 },
    );
    assert.equal(r.consumed, 1);
    assert.equal(r.progress.enumeration, "limited");
  });
  await ordinary.withMatcher("가", { mode: "literal" }, async (matcher) => {
    const hits = [];
    const stats = await matcher.visitMatchesAsync(
      "🙂가 가 가",
      async (h) => {
        await delay(1);
        hits.push([h.start, h.end]);
      },
      undefined,
      { batchSize: 1 },
    );
    assert.deepEqual(hits, [
      [2, 3],
      [4, 5],
      [6, 7],
    ]);
    assert.equal(stats.maxBatchSize, 1);
    await assert.rejects(
      matcher.visitStreamAsync([], () => true, undefined, {
        workspaceBytes: 1024,
      }),
      /shared transport/,
    );
    const stop = await matcher.visitMatchesAsync(
      "가 가 가",
      () => false,
      undefined,
      { batchSize: 1 },
    );
    assert.equal(stop.stopped, true);
  });
  await assert.rejects(
    ordinary.withMatcher("가", { mode: "literal" }, (m) =>
      m.visitMatchesAsync("가", () => {
        throw new Error("visitor failed");
      }),
    ),
    /visitor failed/,
  );
  const next = await ordinary.withMatcher("가", { mode: "literal" }, (m) =>
    m.visitBatchAsync(["가", "가"], () => true, undefined, {
      inputCount: 2,
      inputBytes: 6,
      batchSize: 1,
    }),
  );
  assert.equal(next.consumed, 2);
} finally {
  await ordinary.free();
}

const relationEngine = await createAsyncKfind({
  workers: 1,
  maxPendingRequests: 1,
  maxPendingBytes: 4096,
});
try {
  const text = "보낸 평가는 마감된 평가 목록에서 확인 가능";
  for (const policy of ["confirmed", "possible"]) {
    const m = await relationEngine.compile("n:평가 v:마감되다", {
      relations: { links: [[0, 1, "topic"]], policy },
    });
    try {
      const hits = [];
      const { progress } = await m.visitMatchesAsync(text, (hit) =>
        hits.push(hit),
      );
      assert.equal(progress.verification, "complete");
      assert.deepEqual(
        hits.map((h) => [text.slice(h.start, h.end), h.relationConfirmed]),
        policy === "possible" ? [["평가는 마감된", false]] : [],
      );
    } finally {
      m.free();
    }
  }
} finally {
  await relationEngine.free();
}

const streamText =
  "😀 길을 걸었다.\r\n길을 걸어 갔다.\n".normalize("NFD") +
  "// 길을 걸엇다.\n\n**걸었다**.";
for (const [query, options] of [
  ["v:걷다", { fuzzy: true }],
  ["n:길 v:걷다", { precise: true }],
]) {
  const streamMatcher = await compileAsync(query, options);
  try {
    for (const scope of ["raw", "auto", "text", "comments"]) {
      const source = { scope, details: true };
      const expected = [],
        actual = [];
      const whole = await streamMatcher.visitMatchesAsync(
        streamText,
        (h) => {
          expected.push(h);
        },
        source,
      );
      const report = await streamMatcher.visitStreamAsync(
        Readable.from([...streamText]),
        async (h) => {
          await delay(1);
          actual.push(h);
        },
        source,
        { workspaceBytes: 4096, batchSize: 1 },
      );
      assert.equal(report.inputExhausted, true);
      assert.deepEqual(report.progress, whole.progress);
      assert.deepEqual(actual, expected);
    }
  } finally {
    streamMatcher.free();
  }
}

const streaming = await compileAsync("평가", { mode: "literal" });
try {
  let reads = 0,
    returned = false;
  async function* source() {
    try {
      for (let i = 0; i < 10; i++) {
        reads++;
        yield "평가\n".repeat(100);
      }
    } finally {
      returned = true;
    }
  }
  const stopped = await streaming.visitStreamAsync(
    source(),
    async () => {
      assert.equal(reads, 1);
      await assert.rejects(
        streaming.visitMatchesAsync("평가", assert.fail),
        /busy/,
      );
      return false;
    },
    { scope: "raw" },
    { workspaceBytes: 4096, batchSize: 1 },
  );
  assert.equal(stopped.stopped, true);
  assert.equal(stopped.inputExhausted, false);
  assert.equal(returned, true);
  await assert.rejects(
    streaming.visitStreamAsync(
      Readable.from(["평가"]),
      assert.fail,
      {},
      { workspaceBytes: 5 },
    ),
    /workspaceBytes/,
  );
} finally {
  streaming.free();
}

const scoped = await createAsyncKfind({
  workers: 2,
  maxPendingRequests: 10,
  maxPendingBytes: 4096,
});
try {
  const results = await Promise.all(
    ["평가", "권한", "자료"].map((query) =>
      scoped.withMatcher(
        query,
        {},
        async (matcher) =>
          (await matcher.visitMatchesAsync("평가 권한 자료", () => {}))
            .consumed,
      ),
    ),
  );
  assert.deepEqual(results, [1, 1, 1]);
  await assert.rejects(
    scoped.withMatcher("평가", {}, () => {
      throw new Error("callback failed");
    }),
    /callback failed/,
  );
  assert.equal(await scoped.withMatcher("평가", {}, () => 42), 42);
} finally {
  await scoped.free();
}

const enginePool = await createAsyncKfind({
  workers: 1,
  maxPendingRequests: 1,
  maxPendingBytes: 6,
});
try {
  const first = await enginePool.compile("평가");
  await assert.rejects(enginePool.compile("평가서"), /queue limit/);
  const waiting = new AbortController();
  const queued = enginePool.compile("평가", {}, waiting.signal);
  await assert.rejects(enginePool.compile("a"), /queue limit/);
  waiting.abort();
  await assert.rejects(queued, { name: "AbortError" });
  const next = enginePool.compile("시험", { mode: "literal" });
  first.free();
  const second = await next;
  first.free();
  await assert.rejects(first.visitMatchesAsync("시험", assert.fail), /freed/);
  const spans = [];
  await second.visitMatchesAsync("평가 시험", (hit) => {
    spans.push([hit.start, hit.end]);
  });
  assert.deepEqual(spans, [[3, 5]]);
  const active = new AbortController();
  const replaced = enginePool.compile("시험");
  await assert.rejects(
    second.visitMatchesAsync(
      "시험 시험",
      () => active.abort(),
      {},
      { signal: active.signal, batchSize: 1 },
    ),
    { name: "AbortError" },
  );
  const third = await replaced;
  const rejected = assert.rejects(enginePool.compile("평가"), /freed/);
  await enginePool.free();
  await rejected;
  await assert.rejects(third.visitMatchesAsync("시험", assert.fail), /freed/);
} finally {
  await enginePool.free();
}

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
  assert.deepEqual(page.enumerations, new Set(["complete"]));
  for (const batch of [undefined, flow]) {
    const limited = await search.visitMatchesAsync(rows, 3, () => false, {
      ...batch,
      batchSize: 1,
    });
    assert.equal(limited.reason, "consumer-stop");
    assert.equal(limited.exhausted, false);
    assert.ok(limited.enumerations.has("stopped"));
  }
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
      story: "body",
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
