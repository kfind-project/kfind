import assert from "node:assert/strict";
import fs from "node:fs/promises";
import { syncBuiltinESMExports } from "node:module";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [modulePath] = process.argv.slice(2);
assert(modulePath, "usage: test-npm-resource-cancellation.mjs NODE_ENTRY");
const { createKfind } = await import(pathToFileURL(resolve(modulePath)));
const readFile = fs.readFile;
const loads = [];
fs.readFile = (url, options) => {
  // Hold the public SDK's resource reads until the engine aborts them.
  const signal = options?.signal;
  loads.push(signal);
  return new Promise((_, reject) => {
    signal?.addEventListener("abort", () => reject(signal.reason), { once: true });
  });
};
syncBuiltinESMExports();
try {
  const early = await createKfind();
  const unstarted = assert.rejects(early.compile("v:걷다"), /freed/u);
  early.free();
  await Promise.resolve();
  assert.equal(loads.length, 0, "freed before the first resource read");
  await unstarted;

  const engine = await createKfind();
  const pendingCompile = assert.rejects(engine.compile("v:걷다"), /freed/u);
  const pendingSearch = assert.rejects(
    engine.search("길을 걸었다.", "v:걷다"),
    /freed/u,
  );
  await Promise.resolve();
  assert.equal(loads.length, 2, "concurrent calls share the two lexicon reads");
  engine.free();
  assert.ok(loads.every((signal) => signal?.aborted), "free aborts resource IO");
  await Promise.all([pendingCompile, pendingSearch]);
} finally {
  fs.readFile = readFile;
  syncBuiltinESMExports();
}

// Simulate replacing the same resource between failed and successful reads.
const standard = await createKfind({ resourceProfile: "standard" });
const counts = new Map();
let damage;
fs.readFile = async (url, options) => {
  const bytes = await readFile(url, options);
  counts.set(url.pathname, (counts.get(url.pathname) ?? 0) + 1);
  if (url.pathname.endsWith("full-pos.bin")) {
    if (damage === "truncate") return bytes.subarray(0, bytes.length - 1);
    if (damage === "version") bytes[4] ^= 1;
    if (damage === "body") bytes[bytes.length - 1] ^= 1;
  }
  return bytes;
};
syncBuiltinESMExports();
try {
  const run = () => standard.search("길을 걸었다.", "걷다");
  for (damage of ["truncate", "version", "body"]) {
    await assert.rejects(run(), /fullPos: SHA-256 mismatch/);
    assert(!standard.resourceStatus().installed.includes("fullPos"));
  }
  damage = undefined;
  for (const result of await Promise.all([run(), run()]))
    assert.equal(result.matches.length, 1);
  assert.deepEqual([...counts.values()].sort(), [1, 1, 4]);
} finally {
  fs.readFile = readFile;
  syncBuiltinESMExports();
  standard.free();
}

const independent = await createKfind();
const matcher = await independent.compile("v:걷다", { mode: "exact" });
independent.free();
try {
  assert.equal(matcher.search("길을 걸었다.").matches.length, 1);
} finally {
  matcher.free();
}
