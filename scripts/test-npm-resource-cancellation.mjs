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

const independent = await createKfind();
const matcher = await independent.compile("v:걷다", { mode: "exact" });
independent.free();
try {
  assert.equal(matcher.search("길을 걸었다.").matches.length, 1);
} finally {
  matcher.free();
}
