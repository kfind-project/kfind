import assert from "node:assert/strict";
import { createKfind } from "@kfind/kfind";
import { serve } from "./node_modules/@kfind/kfind/bin/match-producer.js";
import { readFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { createSearchEngine } from "./node_modules/@kfind/kfind/search.js";
import * as bindings from "./node_modules/@kfind/kfind/generated/kfind_bg.js";

if (process.argv.includes("--dense")) {
  await dense();
  process.exit(0);
}

async function dense() {
  const root = new URL("./node_modules/@kfind/kfind/", import.meta.url);
  const module = new URL("bin/worker-wasm.js", root);
  const candidate = existsSync(module);
  const wasm = await readFile(new URL("generated/kfind_bg.wasm", root));
  let memory;
  if (candidate) {
    const { workerBindings } = await import(module);
    memory = (await workerBindings(wasm, "message")).memory;
  } else {
    const { instance } = await WebAssembly.instantiate(wasm, {
      "./kfind_bg.js": bindings,
    });
    bindings.__wbg_set_wasm(instance.exports);
    instance.exports.__wbindgen_start();
    memory = instance.exports.memory;
  }
  const files = {
    fullPos: "full-pos.bin",
    enrichedPredicates: "predicates.enriched.tsv",
    component: "morphology-component-compact.kfc",
  };
  const engine = createSearchEngine(
    new bindings.Kfind(),
    bindings.SearchPreparation,
    (name) => readFile(new URL("assets/" + files[name], root)),
  );
  const reference = await createKfind();
  const sync = await reference.compile("걷다");
  let requestId = 0;
  for (const scope of ["raw", "comments"]) {
    const m = await engine.compile("걷다");
    const source = { scope, extension: "rs" };
    const key = candidate ? "workerVisit" : "visitMatches";
    const visit = m[key].bind(m);
    let opened,
      visits,
      receive,
      reply,
      live = 0,
      notify;
    m[key] = (text, emit, opts) => {
      opened++;
      live++;
      const result = visit(
        text,
        (h) => {
          visits++;
          return emit(h);
        },
        opts,
      );
      if (candidate) return result.finally(() => live--);
      live--;
      return result;
    };
    serve(
      async () => ({ compile: () => m, free() {} }),
      (fn) => (receive = fn),
      (msg) => {
        reply = msg;
        notify();
      },
    );
    async function step(message) {
      await new Promise((resolve) => {
        notify = resolve;
        receive(message);
      });
      if (reply.error) throw Error(reply.error);
    }
    await step({ kind: "compile", transport: "message" });
    for (const count of [1024, 4096, 16384]) {
      const body = "길을 걸었다. 매일 걷고 있다. ".repeat(count / 2);
      const text =
        "x".repeat(1048576) +
        "\n" +
        (scope === "raw" ? body : "/* " + body + " */");
      const expected = [];
      sync.visitMatches(text, (h) => expected.push(h), source);
      assert.equal(expected.length, count);
      for (const [batchSize, batchBytes] of [
        [1, 262144],
        [16, 262144],
        [128, 262144],
        [128, 256],
      ]) {
        opened = visits = 0;
        const start = performance.now();
        await step({
          kind: "visit",
          text,
          source,
          batchSize,
          batchBytes,
          requestId: ++requestId,
        });
        const first = performance.now() - start;
        let n = 0,
          bytes = 0,
          peak = 0,
          batches = 0,
          ack = 0,
          cut = false;
        while (reply.batch) {
          const at = performance.now();
          batches++;
          bytes += reply.bytes;
          peak = Math.max(peak, reply.bytes);
          assert(reply.bytes <= batchBytes && reply.batch.length <= batchSize);
          for (const h of reply.batch) assert.deepEqual(h, expected[n++]);
          cut = !candidate && performance.now() - start > 2000;
          ack += performance.now() - at;
          await step({
            kind: "ack",
            requestId,
            batchId: reply.batchId,
            stopped: cut,
          });
        }
        const ms = performance.now() - start;
        assert.equal(live, 0);
        if (!cut) {
          assert.equal(n, count);
          assert.equal(reply.value.enumeration, "complete");
        }
        if (candidate) {
          assert.equal(opened, 1);
          assert.equal(visits, count);
        }
        console.log(
          JSON.stringify({
            scope,
            count,
            batchSize,
            batchBytes,
            opened,
            visits,
            input: Buffer.byteLength(text) * opened,
            n,
            batches,
            bytes,
            peak,
            first,
            ms,
            ack,
            cut,
            live,
            memory: memory.buffer.byteLength,
          }),
        );
      }
    }
    m.free();
  }
  sync.free();
  reference.free();
  engine.free();
}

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
