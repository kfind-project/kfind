import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { resolve } from "node:path";

const [baseline, candidate, resources, input] = process.argv.slice(2).map(value => resolve(value));
assert(input, "usage: node structured-first-record.mjs BASELINE CANDIDATE RESOURCES INPUT");
const builds = [{ binary: baseline, samples: [] }, { binary: candidate, samples: [] }];
const env = { ...process.env, KFIND_DATA_DIR: resources };

async function firstRecord(binary) {
  const start = performance.now();
  const child = spawn(binary, ["--threads", "1", "--json", "--no-pager", "--no-ignore", "--", "걷다", input], { env });
  const closed = new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", (status, signal) => resolve({ status, signal }));
  });
  let buffer = "";
  let diagnostic = "";
  let first;
  child.stderr.setEncoding("utf8").on("data", text => { diagnostic += text; });
  child.stdout.setEncoding("utf8").on("data", text => {
    if (first) return;
    buffer += text;
    const end = buffer.indexOf("\n");
    if (end < 0) return;
    first = { firstMs: performance.now() - start, line: buffer.slice(0, end) };
    child.kill("SIGTERM");
  });
  const { status, signal } = await closed;
  assert(first && (signal === "SIGTERM" || status === 0), diagnostic);
  const { path, ...record } = JSON.parse(first.line);
  return { firstMs: first.firstMs, sha256: createHash("sha256").update(JSON.stringify(record)).digest("hex") };
}

for (let round = 0; round <= 5; round++) {
  for (const build of round % 2 ? builds.toReversed() : builds) {
    const sample = await firstRecord(build.binary);
    if (round) build.samples.push(sample);
  }
}
assert.equal(new Set(builds.flatMap(build => build.samples.map(sample => sample.sha256))).size, 1);
console.log(JSON.stringify({ input, scope: "auto", query: "걷다", builds }, null, 2));
