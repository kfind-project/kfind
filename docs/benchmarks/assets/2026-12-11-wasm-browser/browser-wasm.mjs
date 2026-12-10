import { initSync, Kfind } from "./kfind.js";

const assert = (condition, message) => { if (!condition) throw new Error(message); };
let memory;
const instance = WebAssembly.Instance;
WebAssembly.Instance = new Proxy(instance, {
  construct(target, args, constructor) {
    const wasm = Reflect.construct(target, args, constructor);
    memory = wasm.exports.memory;
    return wasm;
  },
});
const snapshot = () => ({ linear: memory?.buffer.byteLength, heap: performance.memory?.usedJSHeapSize });
const quantiles = (samples) => {
  const sorted = [...samples].sort((a, b) => a - b);
  return [0.5, 0.95, 0.99].map((p) => sorted[Math.ceil(sorted.length * p) - 1]);
};
async function load(frames) {
  const get = async (path) => {
    const response = await fetch(path);
    assert(response.ok, path);
    return new Uint8Array(await response.arrayBuffer());
  };
  const start = performance.now();
  const wasm = await get("./kfind_bg.wasm");
  const fetched = performance.now();
  initSync({ module: wasm });
  const initialized = performance.now();
  const [fullPos, component, predicateFrames] = await Promise.all([
    get("./lexicon.bin"), get("./morphology-component-compact.kfc"),
    frames ? get("./krdict.kfpf") : undefined,
  ]);
  const downloaded = performance.now();
  const engine = Kfind.withResources({ fullPos, component, predicateFrames });
  return { engine, setup: { wasmMs: fetched - start, initMs: initialized - fetched,
    resourcesMs: downloaded - initialized, installMs: performance.now() - downloaded,
    wasmBytes: wasm.byteLength, memory: snapshot() } };
}
const docs = ["한국 사용자가 길을 걸었다.", "작은 문서를 검증했다. 길을 걸었다.",
  "권한을 확인한 뒤 길을 걸었다.", "길을 걸었다.\n".repeat(129)];
const options = { scope: "raw", details: true };

export async function runMain() {
  const { engine, setup } = await load(true);
  const medium = docs[1].repeat(3000);
  const large = docs[1].repeat(70_000);
  const prepared = engine.compileSearch("v:걷다", {});
  const policies = [{}, { fuzzy: true }, { precise: true }, { fuzzy: true, precise: true }];
  const checkpoints = [];
  const repeat = [], prepare = [], execute = [], longTasks = [];
  const observer = new PerformanceObserver((list) => longTasks.push(...list.getEntries().map(({ duration }) => duration)));
  observer.observe({ type: "longtask" });
  let growths = 0;
  let linear = snapshot().linear;
  function iteration(i) {
    const copies = i % 2500 === 0 ? 70_000 : i % 100 === 0 ? 3000 : i % docs.length === 3 ? 129 : 1;
    const text = copies === 70_000 ? large : copies === 3000 ? medium : docs[i % docs.length];
    const start = performance.now();
    const result = prepared.search(text, options);
    repeat.push(performance.now() - start);
    assert(result.matches.length === copies && result.progress.verification === "complete", `prepared ${i}`);
    const before = performance.now();
    const query = engine.compileSearch(["v:걷다", "v:확인하다", "v:검증하다"][i % 3], policies[i % 4]);
    const compiled = performance.now();
    prepare.push(compiled - before);
    try {
      const next = query.search(docs[i % docs.length], options);
      execute.push(performance.now() - compiled);
      assert(next.progress.verification === "complete", `fresh ${i}`);
    } finally { query.free(); }
  }
  try {
    for (let i = 1; i <= 10_000; i++) {
      iteration(i);
      if (linear !== snapshot().linear) { growths++; linear = snapshot().linear; }
      if ([100, 1000, 2500, 5000, 7500, 10000].includes(i)) checkpoints.push({ i, growths, ...snapshot() });
      if (i % 40 === 0) await new Promise((resolve) => setTimeout(resolve, 0));
    }
  } finally {
    prepared.free();
    engine.free();
    observer.disconnect();
  }
  return { setup, checkpoints, afterDispose: snapshot(), times: { repeat: quantiles(repeat),
    prepare: quantiles(prepare), execute: quantiles(execute) },
    longTasks: { count: longTasks.length, maximum: Math.max(0, ...longTasks) } };
}

export async function runWorker() {
  const start = performance.now();
  const worker = new Worker(new URL("?worker=1", import.meta.url), { type: "module" });
  const receive = () => new Promise((resolve, reject) => {
    worker.onmessage = (event) => resolve(event.data);
    worker.onerror = reject;
  });
  try {
    const setup = await receive();
    const initialized = performance.now() - start;
    const timings = { short: { roundTrip: [], search: [] }, large: { roundTrip: [], search: [] } };
    const checkpoints = [];
    for (let i = 1; i <= 10_000; i++) {
      const count = i % 1000 === 0 ? 1000 : 1;
      const before = performance.now();
      const pending = receive();
      worker.postMessage("🙂 길을 걸었다.\n".repeat(count));
      const result = await pending;
      assert(result.matches === count && result.status === "complete", `worker ${i}`);
      const series = count === 1 ? timings.short : timings.large;
      series.roundTrip.push(performance.now() - before);
      series.search.push(result.search);
      if ([100, 1000, 10000].includes(i)) checkpoints.push({ i, memory: result.memory });
    }
    const pending = receive();
    worker.postMessage(null);
    const disposed = await pending;
    return { initialized, setup, checkpoints, disposed,
      timings: Object.fromEntries(Object.entries(timings).map(([name, { roundTrip, search }]) =>
        [name, { n: roundTrip.length, roundTrip: quantiles(roundTrip), search: quantiles(search) }])) };
  } finally { worker.terminate(); }
}

if (new URL(import.meta.url).searchParams.has("worker")) {
  const { engine, setup } = await load(false);
  const query = engine.compileSearch("v:걷다", {});
  self.onmessage = ({ data }) => {
    if (data === null) {
      query.free();
      engine.free();
      self.postMessage(snapshot());
      self.close();
      return;
    }
    const start = performance.now();
    const result = query.search(data, options);
    self.postMessage({ matches: result.matches.length, status: result.progress.verification,
      search: performance.now() - start, memory: snapshot() });
  };
  self.postMessage(setup);
}
