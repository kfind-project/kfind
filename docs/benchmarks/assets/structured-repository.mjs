import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";

const [baseline, candidate, resources, checkout] = process.argv.slice(2).map(value => resolve(value));
assert(checkout, "usage: node structured-repository.mjs BASELINE CANDIDATE RESOURCES CHECKOUT");
const roots = process.env.KFIND_BENCH_ROOTS?.split(",") ?? ["crates", "site/src/documents"];
const extensions = process.env.KFIND_BENCH_EXTENSIONS?.split(",") ?? ["rs", "md", "mdx"];
const queries = process.env.KFIND_BENCH_QUERIES?.split(",") ?? ["v:걷다", "n:파일"];
const glob = extensions.length === 1 ? `*.${extensions[0]}` : `*.{${extensions.join(",")}}`;
const env = { ...process.env, KFIND_DATA_DIR: resources };
const revision = spawnSync("git", ["rev-parse", "HEAD"], { cwd: checkout, encoding: "utf8" });
assert.equal(revision.status, 0, revision.stderr);
const modes = ["raw", "auto", "text"];
const snapshot = mkdtempSync(join(tmpdir(), "kfind-structured-repository-"));

function search(binary, query, threads, mode, output) {
  const opts = ["--no-pager", "--no-ignore", "--glob", glob, "--threads", String(threads), output];
  if (mode !== "auto") opts.push(`--${mode}`);
  const started = performance.now();
  const result = spawnSync("/usr/bin/time", ["-lp", binary, ...opts, "--", query, ...roots], {
    cwd: snapshot, env, encoding: "utf8", maxBuffer: 64 * 1024 * 1024,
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

try {
  const archive = spawnSync("git", ["archive", "HEAD", ...roots], {
    cwd: checkout, maxBuffer: 64 * 1024 * 1024,
  });
  assert.ifError(archive.error);
  assert.equal(archive.status, 0, archive.stderr.toString());
  const unpack = spawnSync("tar", ["-xf", "-", "-C", snapshot], { input: archive.stdout });
  assert.ifError(unpack.error);
  assert.equal(unpack.status, 0, unpack.stderr.toString());
  const files = roots.flatMap(root => readdirSync(join(snapshot, root), {
    recursive: true, withFileTypes: true,
  })).filter(file => file.isFile() && extensions.includes(extname(file.name).slice(1)));
  const formats = Object.fromEntries(extensions.map(extension => [extension, { files: 0, bytes: 0 }]));
  let bytes = 0;
  for (const file of files) {
    const size = statSync(join(file.parentPath, file.name)).size;
    const format = formats[extname(file.name).slice(1)];
    format.files += 1;
    format.bytes += size;
    bytes += size;
  }
  const archiveSha256 = createHash("sha256").update(archive.stdout).digest("hex");
  for (const query of queries) {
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
        console.log(JSON.stringify({ revision: revision.stdout.trim(), archiveSha256, roots, glob,
          files: files.length, bytes, formats, query, threads, mode, samples, details }));
      }
    }
  }
} finally {
  rmSync(snapshot, { recursive: true, force: true });
}
