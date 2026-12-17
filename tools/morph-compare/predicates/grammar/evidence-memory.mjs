import { Worker, isMainThread, parentPort } from "node:worker_threads";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
const [pkg, data] = process.argv.slice(2);
const rows = [];
let memory;
function sample(stage) {
  global.gc();
  const { rss, heapUsed, external, arrayBuffers } = process.memoryUsage();
  rows.push({
    stage,
    rss,
    heapUsed,
    external,
    arrayBuffers,
    linear: memory?.buffer.byteLength,
  });
}
sample("start");
const original = WebAssembly.Instance;
WebAssembly.Instance = class extends original {
  constructor(...args) {
    super(...args);
    memory = this.exports.memory;
  }
};
const { Kfind } = await import(resolve(pkg, "node/kfind.js"));
WebAssembly.Instance = original;
sample("wasm");
const bytes = (name) => readFileSync(resolve(data, name));
const engine = Kfind.withResources({
  fullPos: bytes("lexicon.bin"),
  enrichedPredicates: bytes("predicates.enriched.tsv").toString(),
  component: bytes("morphology-component-compact.kfc"),
});
sample("resources");
const matcher = engine.compileSearch("v:걷다", {});
sample("compile");
if (isMainThread) {
  for (const options of [
    {},
    { details: true },
    ...(process.argv.includes("--extra") ? [{ morphology: true }] : []),
  ]) {
    const times = [];
    let count = 0;
    for (let i = 0; i <= 21; i++) {
      const start = performance.now();
      for (let j = 0; j < 100; j++)
        count += matcher.search(
          "걸었다 걷고 있었다 걷지 않았다 걷어붙였다 걸으셨다",
          options,
        ).matches.length;
      if (i) times.push(performance.now() - start);
    }
    rows.push({ options, count, times });
    sample("repeat");
  }
  for (let i = 0; i < 2; i++) {
    for (const q of bytes("predicates.enriched.tsv")
      .toString()
      .split("\n")
      .filter((l) => !l.startsWith("#"))
      .map((l) => l.split("\t")[0])
      .filter((q) => q.endsWith("다"))
      .slice(0, 200)) {
      const m = engine.compileSearch("v:" + q, {});
      m.search(q, { details: true });
      m.free();
    }
    sample("different");
  }
  const workers = [];
  for (let i = 0; i < 2; i++) {
    const w = new Worker(new URL(import.meta.url), { argv: [pkg, data] });
    workers.push(w);
    const [snap] = await once(w, "message");
    rows.push({ worker: i, snap });
    sample("worker-ready");
  }
  await Promise.all(workers.map((w) => w.terminate()));
  sample("terminated");
} else {
  parentPort.postMessage(rows);
  await once(parentPort, "message");
}
matcher.free();
engine.free();
sample("free");
console.log(JSON.stringify(rows));
