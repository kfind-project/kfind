import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { setTimeout as delay } from "node:timers/promises";

const [mode = "manual", order] = process.argv.slice(2);
const root = new URL("./node_modules/@kfind/kfind/", import.meta.url);
const text = "길을 걸었다. 매일 걷고 있다.";
let memory, entry;
function sample(stage, extra = {}) {
  console.log(
    JSON.stringify({
      mode,
      order,
      stage,
      ...process.memoryUsage(),
      max: process.resourceUsage().maxRSS * 1024,
      wasm: memory?.buffer.byteLength,
      ...extra,
    }),
  );
}
sample("empty");
if (mode === "manual") {
  const bindings = await import(new URL("generated/kfind_bg.js", root));
  sample("import");
  const { instance } = await WebAssembly.instantiate(
    await readFile(new URL("generated/kfind_bg.wasm", root)),
    { "./kfind_bg.js": bindings },
  );
  const wasm = instance.exports;
  memory = wasm.memory;
  bindings.__wbg_set_wasm({
    ...wasm,
    kfind_installSearchResource(...args) {
      entry = performance.now();
      return wasm.kfind_installSearchResource(...args);
    },
  });
  wasm.__wbindgen_start();
  sample("wasm");
  const raw = new bindings.Kfind();
  sample("engine");
  const files = {
    fullPos: "full-pos.bin",
    enrichedPredicates: "predicates.enriched.tsv",
    component: "morphology-component-compact.kfc",
  };
  const names = Object.keys(files);
  if (order === "reverse") names.reverse();
  for (const name of names) {
    const t = performance.now();
    const bytes = await readFile(new URL("assets/" + files[name], root));
    const read = performance.now() - t;
    sample("read-" + name, { read, size: bytes.length });
    const start = performance.now();
    const sha = createHash("sha256").update(bytes).digest("hex");
    const copied = performance.now();
    raw.installSearchResource(name, bytes);
    sample(name, {
      sha,
      hash: copied - start,
      copy: entry - copied,
      install: performance.now() - entry,
    });
  }
  const prep = new bindings.SearchPreparation("걷다", undefined, false);
  prep.plan(raw);
  const matcher = prep.compile(raw);
  sample("compile");
  let count = 0;
  matcher.visitMatches(text, () => {
    if (++count === 1) sample("first");
  });
  assert.equal(count, 2);
  sample("done");
  matcher.free();
  sample("matcher-free");
  raw.free();
} else {
  const { createKfind, createAsyncKfind } = await import("@kfind/kfind");
  sample("import");
  const workers = Number(order);
  if (mode === "pool") {
    const pool = await createAsyncKfind({
      workers,
      maxPendingRequests: workers,
      maxPendingBytes: 1000,
    });
    try {
      for (let i = 1; i <= 100; i++) {
        await Promise.all(
          Array.from({ length: workers }, () =>
            pool.withMatcher("걷다", {}, async (m) => {
              const r = await m.visitMatchesAsync(text, () => true);
              assert.equal(r.consumed, 2);
            }),
          ),
        );
        if ([1, 10, 50, 100].includes(i)) sample(i);
      }
    } finally {
      await pool.free();
    }
  } else {
    const create = () =>
      createKfind({ resourceProfile: mode === "auto" ? undefined : mode });
    let engine = await create();
    sample("engine");
    for (let i = 1; i <= 100; i++) {
      const m = await engine.compile("걷다");
      if (i === 1)
        sample("compile", { installed: engine.resourceStatus().installed });
      let n = 0;
      m.visitMatches(text, () => {
        if (++n === 1 && i === 1) sample("first");
      });
      assert.equal(n, 2);
      m.free();
      if (order === "cycle") engine.free();
      if ([1, 10, 50, 100].includes(i)) sample(i);
      if (order === "cycle" && i !== 100) engine = await create();
    }
    if (order !== "cycle") engine.free();
  }
}
sample("free");
await delay(100);
sample("idle");
if (global.gc) {
  global.gc();
  sample("gc");
}
