import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import { join, resolve } from "node:path";
import { performance } from "node:perf_hooks";
import { snapshot } from "./wasm-memory-probe.mjs";

const [wasmDir, dataDir] = process.argv.slice(2);
assert(wasmDir && dataDir, "usage: node --expose-gc wasm-lifetime.mjs WASM_DIR DATA_DIR");
const artifact = join(wasmDir, "kfind_bg.wasm");
const { initSync, Kfind } = await import(pathToFileURL(resolve(wasmDir, "kfind.js")));
const started = performance.now();
const wasm = await readFile(artifact);
const downloaded = performance.now();
initSync({ module: wasm });
const initialized = performance.now();
const resources = {
  fullPos: await readFile(join(dataDir, "lexicon.bin")),
  component: await readFile(join(dataDir, "morphology-component-compact.kfc")),
  predicateFrames: await readFile(join(dataDir, "krdict.kfpf")),
};
const loaded = performance.now();
const engine = Kfind.withResources(resources);
console.log(JSON.stringify({
  setup: {
    readWasm: downloaded - started,
    initialize: initialized - downloaded,
    readResources: loaded - initialized,
    install: performance.now() - loaded,
  },
  memory: snapshot(),
}));
const docs = [
  "한국 사용자가 길을 걸었다.",
  "작은 문서를 검증했다. 길을 걸었다.",
  "권한을 확인한 뒤 길을 걸었다.",
  "길을 걸었다.\n".repeat(129),
];
const medium = docs[1].repeat(3000);
const large = docs[1].repeat(70_000);
const options = { scope: "raw", details: true };
const prepared = engine.compileSearch("v:걷다", {});
const configs = [{}, { fuzzy: true }, { precise: true }, { fuzzy: true, precise: true }];
const measurements = { prepare: [], execute: [], repeat: [] };
const phases = [];
let memory = snapshot().linear;
let growths = 0;

function executeIteration(index) {
  const text = index % 2500 === 0 ? large : index % 100 === 0 ? medium : docs[index % docs.length];
  const before = performance.now();
  const held = prepared.search(text, options);
  measurements.repeat.push(performance.now() - before);
  assert.equal(held.matches.length, index % 2500 === 0 ? 70_000 : index % 100 === 0 ? 3000 : index % docs.length === 3 ? 129 : 1);
  assert.equal(held.progress.verification, "complete");
  const config = configs[index % configs.length];
  const query = ["v:걷다", "v:확인하다", "v:검증하다"][index % 3];
  const beforeCompile = performance.now();
  const compiled = engine.compileSearch(query, config);
  const afterCompile = performance.now();
  measurements.prepare.push(afterCompile - beforeCompile);
  try {
    const result = compiled.search(docs[index % docs.length], options);
    measurements.execute.push(performance.now() - afterCompile);
    assert.equal(result.progress.verification, "complete");
  } finally {
    compiled.free();
  }
}

try {
  for (let index = 1; index <= 10_000; index++) {
    executeIteration(index);
    const current = snapshot().linear;
    if (current !== memory) {
      growths++;
      memory = current;
    }
    if ([100, 1000, 2500, 5000, 7500, 10_000].includes(index)) {
      global.gc?.();
      phases.push({ index, growths, afterGc: snapshot() });
    }
  }
} finally {
  prepared.free();
  engine.free();
}
global.gc?.();
function quantiles(values) {
  values.sort((a, b) => a - b);
  return [0.5, 0.95, 0.99].map((fraction) => values[Math.ceil(values.length * fraction) - 1]);
}
console.log(JSON.stringify({
  phases,
  disposal: snapshot(),
  times: Object.fromEntries(Object.entries(measurements).map(([name, values]) => [name, quantiles(values)])),
}));
