import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import assert from "node:assert/strict";
const [pkg, bin, data, file] = process.argv.slice(2);
const { createKfind } = await import(resolve(pkg, "node.js"));
const rows = (path) =>
  readFileSync(path, "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((line) => line.split("\t"));
const ids = new Set(
  rows("data/rules/compound-reclassified.tsv").map((r) => r[0]),
);
const groups = new Map();
const observed = new Map();
for (const [id, role, q, input, , gold] of rows(file)) {
  if (!ids.has(id) || !role.startsWith("first-")) continue;
  if (!groups.has(q)) groups.set(q, []);
  observed.set(id, (observed.get(id) ?? 0) + 1);
  const surface = Buffer.from(input)
    .subarray(0, Number(gold.split("-")[1]))
    .toString();
  for (const norm of ["NFC", "NFD"])
    groups.get(q).push([input.normalize(norm), surface.normalize(norm)]);
}
assert.equal(observed.size, ids.size);
for (const count of observed.values()) assert.equal(count, 8);
for (const resourceProfile of ["standard", "full", "minimal"]) {
  const k = await createKfind({ resourceProfile });
  let n = 0;
  try {
    for (const [q, samples] of groups) {
      const words = samples.map(([s]) => s + "\n").join("");
      const result = await k.search(words, q, { scope: "raw", details: true });
      assert.equal(result.progress.verification, "complete", q);
      const b = (i) => Buffer.byteLength(words.slice(0, i));
      const ranges = result.matches.map((m) => [b(m.start), b(m.end)]);
      const run = spawnSync(
        bin,
        [
          "--threads",
          "1",
          "--data-dir",
          data,
          "--resource-profile",
          resourceProfile,
          "--raw",
          "--json",
          q,
        ],
        { input: words, encoding: "utf8" },
      );
      assert.ok([0, 1].includes(run.status), run.stderr);
      const native = run.stdout
        .trim()
        .split("\n")
        .filter(Boolean)
        .map((line) => JSON.parse(line))
        .flatMap((r) =>
          r.spans.map((m) => [
            r.absolute_byte_offset + m.token.start,
            r.absolute_byte_offset + m.token.end,
          ]),
        );
      assert.deepEqual(native, ranges, q);
      if (resourceProfile !== "minimal") {
        let start = 0;
        assert.deepEqual(
          ranges,
          samples.map(([s, g]) => {
            const pair = [start, start + Buffer.byteLength(g)];
            start += Buffer.byteLength(s) + 1;
            return pair;
          }),
          q,
        );
      }
      n += ranges.length;
    }
    console.log(resourceProfile, groups.size, n);
  } finally {
    k.free();
  }
}
