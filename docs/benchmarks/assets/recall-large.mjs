import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, appendFileSync } from "node:fs";
import { createInterface } from "node:readline";

const [base, candidate, resources, corpus, file, baseResources = resources] = process.argv.slice(2);
const blockBytes = 1024 * 1024;
const lines = readFileSync(corpus, "utf8").split("\n")
  .filter(line => line.startsWith("# text = ")).map(line => line.slice(9));
assert(lines.length);
const prefix = "신발을 신팔을\n";
const block = Buffer.alloc(blockBytes, " ");
let end = block.write(prefix);
for (let i = 0; ; i++) {
  const line = lines[i % lines.length] + "\n";
  if (end + Buffer.byteLength(line) >= blockBytes) break;
  end += block.write(line, end);
}
block[blockBytes - 1] = 10;

async function scan(binary, option, size) {
  const start = performance.now();
  const child = spawn("/usr/bin/time", ["-lp", binary, "--threads", "1", "--data-dir",
    binary === base ? baseResources : resources,
    "--raw", "--json", "--no-pager", option, "n:신발", file]);
  let stderr = "";
  child.stderr.setEncoding("utf8").on("data", data => { stderr += data; });
  const done = new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", resolve);
  });
  let first, markers = 0, rows = 0;
  const hash = createHash("sha256");
  for await (const line of createInterface({ input: child.stdout })) {
    first ??= performance.now() - start;
    const row = JSON.parse(line);
    if (row.absolute_byte_offset % blockBytes === 0) {
      assert.equal(row.absolute_byte_offset, markers++ * blockBytes);
      assert.deepEqual(row.spans.map(s => [s.core.start, s.core.end, s.token.start, s.token.end]),
        option === "--fuzzy" ? [[0,6,0,9]] : [[0,6,0,9], [10,16,10,19]]);
    }
    hash.update(line + "\n");
    rows++;
  }
  assert.equal(await done, 0, stderr);
  assert.equal(markers, size);
  assert(!stderr.includes("kfind:"), stderr);
  return { first, ms: performance.now() - start, rows, hash: hash.digest("hex"),
    rss: Number(stderr.match(/(\d+)\s+maximum resident set size/)[1]) };
}

for (const size of [100, 1024]) {
  writeFileSync(file, block);
  for (let i = 1; i < size; i++) appendFileSync(file, block);
  const builds = [[base, "--fuzzy"], [candidate, "--fuzzy"], [candidate, "--fuzzy-recall"]];
  const hashes = new Map();
  for (let round = 0; round <= 5; round++) {
    for (const [binary, option] of round % 2 ? builds.toReversed() : builds) {
      const result = await scan(binary, option, size);
      if (hashes.has(option)) assert.equal(result.hash, hashes.get(option));
      hashes.set(option, result.hash);
      console.log(JSON.stringify({ size, binary, option, round, ...result }));
    }
  }
}
