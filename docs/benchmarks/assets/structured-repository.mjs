import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { resolve } from "node:path";

const [baseline, candidate, resources, checkout] = process.argv.slice(2).map(value => resolve(value));
assert(checkout, "usage: node structured-repository.mjs BASELINE CANDIDATE RESOURCES CHECKOUT");
const roots = ["crates", "site/src/documents"];
const glob = "*.{rs,md,mdx}";
const env = { ...process.env, KFIND_DATA_DIR: resources };
const revision = spawnSync("git", ["rev-parse", "HEAD"], { cwd: checkout, encoding: "utf8" });
assert.equal(revision.status, 0, revision.stderr);
const modes = ["raw", "auto", "text"];

function search(binary, query, threads, mode, output) {
  const opts = ["--no-pager", "--no-ignore", "--glob", glob, "--threads", String(threads), output];
  if (mode !== "auto") opts.push(`--${mode}`);
  const started = performance.now();
  const result = spawnSync("/usr/bin/time", ["-lp", binary, ...opts, "--", query, ...roots], {
    cwd: checkout, env, encoding: "utf8", maxBuffer: 64 * 1024 * 1024,
  });
  const ms = performance.now() - started;
  assert.ifError(result.error);
  assert([0, 1].includes(result.status), result.stderr);
  assert(!result.stderr.includes("kfind:"), result.stderr);
  const lines = result.stdout.trim().split("\n").filter(Boolean);
  const rss = Number(result.stderr.match(/(\d+)\s+maximum resident set size/)?.[1]);
  assert(Number.isFinite(rss), result.stderr);
  return {
    ms, rss, status: result.status, lines: lines.length,
    sha256: createHash("sha256").update(lines.sort().join("\n")).digest("hex"),
  };
}

for (const query of ["v:걷다", "n:파일"]) {
  for (const threads of [1, 4]) {
    for (const mode of modes) {
      const samples = [[], []];
      const binaries = [baseline, candidate];
      for (let round = 0; round <= 5; round++) {
        for (const index of round % 2 ? [1, 0] : [0, 1]) {
          const result = search(binaries[index], query, threads, mode, "--count");
          if (round) samples[index].push(result);
        }
      }
      const hashes = new Set(samples.flat().map(row => row.sha256));
      assert.equal(hashes.size, 1, `unstable count for ${mode}: ${query}`);
      const details = binaries.map(binary => search(binary, query, threads, mode, "--json"));
      assert.equal(details[0].sha256, details[1].sha256, `changed details for ${mode}: ${query}`);
      console.log(JSON.stringify({ revision: revision.stdout.trim(), roots, glob, query, threads, mode, samples, details }));
    }
  }
}
