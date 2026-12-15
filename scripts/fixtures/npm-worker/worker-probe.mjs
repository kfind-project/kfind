import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { resolve, extname } from "node:path";
import { chromium, firefox, webkit } from "playwright";
import assert from "node:assert/strict";
let isolated = false;
const server = createServer(async (req, res) => {
  if (isolated) {
    res.setHeader("Cross-Origin-Opener-Policy", "same-origin");
    res.setHeader("Cross-Origin-Embedder-Policy", "require-corp");
  }
  const path = ["/isolated", "/plain"].includes(req.url)
    ? "/index.html"
    : req.url;
  if (!/^\/(index.html|assets\/[\w.-]+)$/.test(path)) {
    res.writeHead(404).end();
    return;
  }
  res.setHeader(
    "Content-Type",
    {
      ".js": "text/javascript",
      ".wasm": "application/wasm",
      ".html": "text/html",
    }[extname(path)] ?? "application/octet-stream",
  );
  res.end(await readFile(resolve("dist" + path)));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
try {
  for (const browser of [chromium, firefox, webkit]) {
    const b = await browser.launch();
    try {
      for (const path of ["plain", "isolated"]) {
        isolated = path === "isolated";
        const p = await b.newPage();
        p.on("pageerror", (e) => console.error(e.message));
        p.on("console", (e) =>
          console.log(browser.name(), e.text().slice(0, 240)),
        );
        p.on("requestfailed", (r) => console.warn(r.url(), r.failure()));
        await p.goto("http://127.0.0.1:" + server.address().port + "/" + path);
        await p.waitForFunction(() => !!window.kfind, null, { timeout: 6000 });
        const results = await p.evaluate(async () => {
          const { createAsyncKfind, createKfind, compileAsync } = window.kfind;
          const options = { mode: "literal" };
          const text = "🙂가 가 가";
          const sync = await createKfind();
          const expected = (await sync.search(text, "가", options)).matches.map(
            (h) => [h.start, h.end],
          );
          sync.free();
          let workers = 0;
          window.Worker = class extends Worker {
            constructor(...args) {
              super(...args);
              workers++;
            }
          };
          const pool = await createAsyncKfind({
            workers: 1,
            maxPendingRequests: 2,
            maxPendingBytes: 256,
          });
          const t = performance.now();
          try {
            let first;
            const spans = [],
              batch = [];
            const stats = await pool.withMatcher("가", options, async (m) => {
              const single = await m.visitMatchesAsync(
                text,
                async (h) => {
                  first ??= performance.now() - t;
                  spans.push([h.start, h.end]);
                  await new Promise((resolve) => setTimeout(resolve, 2));
                },
                undefined,
                { batchSize: 1 },
              );
              await m.visitBatchAsync(
                [text, "가"],
                (i, h) => {
                  batch.push([i, h.start, h.end]);
                },
                undefined,
                { inputCount: 2, inputBytes: 100, batchSize: 2 },
              );
              return single;
            });
            const controller = new AbortController();
            const cancelled = await pool
              .withMatcher("가", options, (m) =>
                m.visitMatchesAsync(
                  "가 ".repeat(5000),
                  () => controller.abort(),
                  undefined,
                  { signal: controller.signal, batchSize: 1 },
                ),
              )
              .then(
                () => false,
                (e) => e.name === "AbortError",
              );
            const after = await pool.withMatcher("가", options, (m) =>
              m.visitMatchesAsync(text, () => true),
            );
            const nfd = await pool.withMatcher(
              "가".normalize("NFD"),
              options,
              (m) =>
                m.visitMatchesAsync("🙂가".normalize("NFD"), (h) => {
                  if (h.start !== 2 || h.end !== 4)
                    throw new Error("NFD offsets");
                }),
            );
            if (nfd.consumed !== 1) throw new Error("NFD");
            const standalone = await compileAsync("가", options);
            const stop = await standalone.visitMatchesAsync(text, () => false);
            standalone.free();
            standalone.free();
            const total = performance.now() - t;
            const reference = await createKfind();
            let comparisons = 0;
            try {
              for (const q of [
                "aa",
                "가",
                "가 가",
                "a_b",
                "🙂",
                "a",
                "aa aa",
                "가".normalize("NFD"),
              ]) {
                const m = await reference.compile(q, options);
                try {
                  await pool.withMatcher(q, options, async (worker) => {
                    for (const input of [
                      "",
                      "aaaaa",
                      "🙂" + q.repeat(3),
                      "// " + q + "\n" + q,
                      "[" + q + "](url) **" + q + "**",
                    ]) {
                      for (const scope of ["raw", "text", "auto", "comments"]) {
                        for (const limit of [undefined, 1, 2, 4]) {
                          const source = {
                            scope,
                            extension: scope === "comments" ? "rs" : "md",
                            limit,
                          };
                          const expected = [],
                            actual = [];
                          const progress = m.visitMatches(
                            input,
                            (h) => expected.push(h),
                            source,
                          );
                          const r = await worker.visitMatchesAsync(
                            input,
                            (h) => actual.push(h),
                            source,
                            { batchSize: 1 },
                          );
                          if (
                            JSON.stringify([expected, progress]) !==
                            JSON.stringify([actual, r.progress])
                          )
                            throw new Error(
                              "batch mismatch " +
                                JSON.stringify([q, input, source]),
                            );
                          comparisons++;
                        }
                      }
                    }
                  });
                } finally {
                  m.free();
                }
              }
              for (const [query, input, opts, scope = "raw"] of [
                ["aa", "🙂aaaaa", options],
                ["걷다", "걸었다. 걷고 있다.", {}],
                [
                  "걷다",
                  "🙂길을 걸었다. 매일 걷고 있다.\r\n".normalize("NFD"),
                  {},
                ],
                [
                  "걷다",
                  'let s = "걷고"; // 길을 걸었다.\r\n/* 매일 걷고 있다. */',
                  {},
                  "comments",
                ],
                [
                  "걷다",
                  "/* 길을 **걸었다**. 매일 걷고 있다. */",
                  {},
                  "comments",
                ],
                [
                  "걷다",
                  "[걸었다][id] 매일 **걷고** 있다.\n\n[id]: /url",
                  {},
                  "auto",
                ],
                ["(길 | 매일) 걷다", "길을 걸었다. 매일 걷고 있다.", {}],
              ]) {
                const source = {
                  details: true,
                  scope,
                  extension: scope === "comments" ? "rs" : "md",
                };
                const expected = await reference.search(input, query, {
                  ...opts,
                  ...source,
                });
                const hits = [];
                if (!expected.matches.length)
                  throw new Error("empty control " + query + input);
                const actual = await pool.withMatcher(query, opts, (m) =>
                  m.visitMatchesAsync(input, (hit) => hits.push(hit), source, {
                    batchSize: 1,
                  }),
                );
                if (
                  JSON.stringify({
                    matches: hits,
                    progress: actual.progress,
                  }) !== JSON.stringify(expected)
                )
                  throw new Error("visitor mismatch: " + query);
              }
              for (const form of ["NFC", "NFD"]) {
                const input = "😀영화 를 봤다. 영화 를 봤다.".normalize(form);
                const opts = { fuzzy: true };
                const source = { scope: "raw", maxPendingMatches: 2 };
                const sync = await reference.compile("n:영화", opts);
                const expected = [],
                  actual = [];
                try {
                  const progress = window.kfind.visitOccurrences(
                    sync,
                    input,
                    (h) => expected.push(h),
                    source,
                  );
                  const r = await pool.withMatcher("n:영화", opts, (m) =>
                    m.visitOccurrencesAsync(
                      input,
                      (h) => actual.push(h),
                      source,
                      { batchSize: 1 },
                    ),
                  );
                  if (
                    actual.length !== 2 ||
                    actual.some((h) => h.alternatives.length !== 1) ||
                    JSON.stringify([actual, r.progress]) !==
                      JSON.stringify([expected, progress])
                  )
                    throw new Error("occurrence mismatch");
                } finally {
                  sync.free();
                }
              }
            } finally {
              reference.free();
            }
            const times = [];
            await pool.withMatcher("가", options, async (m) => {
              const input = "x".repeat(1048576) + "가 ".repeat(1024);
              for (let i = 0; i < 6; i++) {
                const start = performance.now();
                const stat = await m.visitMatchesAsync(input, () => true);
                if (stat.consumed !== 1024) throw new Error("dense count");
                if (i) times.push(performance.now() - start);
              }
            });
            return {
              comparisons,
              isolated: crossOriginIsolated,
              transport: pool.transport,
              expected,
              spans,
              batch,
              cancelled,
              after: after.consumed,
              stopped: stop.stopped,
              first,
              total,
              stats,
              times,
              workers,
            };
          } finally {
            await pool.free();
          }
        });
        console.log(browser.name(), path, JSON.stringify(results));
        assert.equal(results.isolated, path === "isolated");
        assert.equal(results.comparisons, 640);
        assert.equal(results.transport, isolated ? "shared" : "message");
        assert.deepEqual(results.expected, [
          [2, 3],
          [4, 5],
          [6, 7],
        ]);
        assert.deepEqual(results.spans, results.expected);
        assert.equal(results.batch.length, 4);
        assert.equal(results.after, 3);
        assert(results.cancelled && results.stopped);
        assert.equal(results.stats.maxBatchSize, 1);
        await p.close();
      }
    } finally {
      await b.close();
    }
  }
} finally {
  server.close();
}
