const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const { closeSync, openSync, readSync } = require("node:fs");
const { resolve } = require("node:path");

const [input, baseline, candidate] = process.argv.slice(2);
const captureMemory = process.env.KFIND_WASM_MEMORY === "1";
const instances = [];
if (captureMemory) {
  const Instance = WebAssembly.Instance;
  WebAssembly.Instance = class extends Instance {
    constructor(...args) {
      super(...args);
      instances.push(this.exports.memory);
    }
  };
}
const descriptor = openSync(input, "r");
const buffer = Buffer.alloc(1024 * 1024);
try {
  assert.equal(readSync(descriptor, buffer, 0, buffer.length, 0), buffer.length);
} finally {
  closeSync(descriptor);
}
const text = new TextDecoder().decode(buffer, { stream: true });
const digest = (input) => createHash("sha256").update(input).digest("hex");
const output = {};
for (const profile of ["core", "contextual"]) {
  const builds = [baseline, candidate].map((path) => {
    const { Kfind } = require(resolve(path, profile, "node/kfind.js"));
    const engine = new Kfind();
    const matcher = engine.compileSearch("걷다");
    const memory = captureMemory ? instances.at(-1) : undefined;
    if (captureMemory) assert(memory instanceof WebAssembly.Memory);
    return { engine, matcher, scopes: {}, memory, memoryBytes: {} };
  });
  try {
    for (const scope of ["raw", "auto", "text"]) {
      const options = { scope, extension: "md", details: true };
      for (const build of builds) {
        const observed = build.matcher.search(text, options);
        build.scopes[scope] = {
          sha256: digest(JSON.stringify(observed)), count: observed.matches.length,
          progress: observed.progress, samples: [],
        };
        if (build.memory) build.memoryBytes[scope] = build.memory.buffer.byteLength;
      }
      assert.deepEqual(builds[0].scopes[scope], builds[1].scopes[scope]);
      for (let round = 0; round < 5; round++) {
        for (const build of round % 2 ? builds.toReversed() : builds) {
          const started = performance.now();
          const result = build.matcher.search(text, options);
          build.scopes[scope].samples.push(performance.now() - started);
          assert.equal(digest(JSON.stringify(result)), build.scopes[scope].sha256);
        }
      }
    }
    output[profile] = builds.map(({ scopes, memoryBytes }) =>
      captureMemory ? { ...scopes, memoryBytes } : scopes);
  } finally {
    for (const { engine, matcher } of builds) {
      matcher.free();
      engine.free();
    }
  }
}
console.log(JSON.stringify({ inputBytes: Buffer.byteLength(text), inputSha256: digest(text), output }));
