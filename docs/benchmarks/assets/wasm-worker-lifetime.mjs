import assert from "node:assert/strict";
import { once } from "node:events";
import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import { join, resolve } from "node:path";
import { performance } from "node:perf_hooks";
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads";
import { snapshot } from "./wasm-memory-probe.mjs";

if (!isMainThread) {
  const { wasmDir, dataDir } = workerData;
  const { initSync, Kfind } = await import(pathToFileURL(resolve(wasmDir, "kfind.js")));
  initSync({ module: await readFile(join(wasmDir, "kfind_bg.wasm")) });
  const engine = Kfind.withResources({
    fullPos: await readFile(join(dataDir, "lexicon.bin")),
    component: await readFile(join(dataDir, "morphology-component-compact.kfc")),
  });
  const query = engine.compileSearch("v:걷다", {});
  parentPort.postMessage({ setup: snapshot() });
  parentPort.on("message", (text) => {
    if (text === null) {
      query.free();
      engine.free();
      global.gc?.();
      parentPort.postMessage({ final: snapshot() });
      parentPort.close();
      return;
    }
    const start = performance.now();
    const result = query.search(text, { scope: "raw", details: true });
    const search = performance.now() - start;
    parentPort.postMessage({ search, matches: result.matches.length, linear: snapshot().linear });
  });
} else {
  const [wasmDir, dataDir] = process.argv.slice(2);
  assert(wasmDir && dataDir, "usage: node --expose-gc wasm-worker-lifetime.mjs WASM_DIR DATA_DIR");
  const started = performance.now();
  const worker = new Worker(new URL(import.meta.url), { workerData: { wasmDir, dataDir } });
  try {
    const [setup] = await once(worker, "message");
    const initialized = performance.now() - started;
    const observations = [];
    const checkpoints = [];
    for (let index = 1; index <= 10_000; index++) {
      const copies = index % 1000 === 0 ? 1000 : 1;
      const text = "🙂 길을 걸었다.\n".repeat(copies);
      const before = performance.now();
      const result = once(worker, "message");
      worker.postMessage(text);
      const [response] = await result;
      assert.equal(response.matches, copies);
      observations.push({ roundTrip: performance.now() - before, bytes: Buffer.byteLength(text), ...response });
      if ([100, 1000, 10_000].includes(index)) checkpoints.push({ index, linear: response.linear });
    }
    const finished = once(worker, "message");
    worker.postMessage(null);
    const [final] = await finished;
    console.log(JSON.stringify({ initialized, setup, final, checkpoints, observations }));
  } finally {
    await worker.terminate();
  }
}
