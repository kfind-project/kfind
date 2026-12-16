import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const paths = process.argv.slice(2);
const rounds = paths.at(-1) === "--seven" ? 7 : 5;
if (rounds === 7) paths.pop();
if (paths.length === 1) {
  const rows = readFileSync(new URL("observed.tsv", import.meta.url), "utf8")
    .trimEnd()
    .split("\n")
    .slice(1);
  const start = performance.now();
  const { createKfind } = await import(resolve(paths[0], "node.js"));
  const engine = await createKfind({ resourceProfile: "standard" });
  const options = { scope: "raw", details: true };
  const timings = [];
  try {
    await engine.search("길을 걸었다", "v:걷다", options);
    const ready = performance.now();
    let count = 0;
    for (const line of rows) {
      const row = line.split("\t");
      for (const i of [2, 5, 8, 11])
        if (row[i] !== "NA")
          for (const q of row.slice(0, 2)) {
            const t = performance.now();
            const r = await engine.search(row[i], "v:" + q, options);
            timings.push(performance.now() - t);
            count += r.matches.length;
          }
    }
    const total = performance.now() - ready;
    timings.sort((a, b) => a - b);
    console.log(
      JSON.stringify([
        ready - start,
        (1000 * timings.length) / total,
        timings[Math.ceil(0.95 * timings.length) - 1],
        process.resourceUsage().maxRSS / 1024,
        count,
      ]),
    );
  } finally {
    engine.free();
  }
} else {
  assert.equal(paths.length, 2);
  const all = [[], []];
  for (let i = 0; i <= rounds; i++)
    for (const j of i % 2 ? [1, 0] : [0, 1]) {
      const p = spawnSync(
        process.execPath,
        [fileURLToPath(import.meta.url), paths[j]],
        { encoding: "utf8" },
      );
      assert.equal(p.status, 0, p.stderr);
      if (i) {
        all[j].push(JSON.parse(p.stdout));
        if (rounds === 7) console.log(i, j, p.stdout.trim());
      }
    }
  for (const rows of all)
    console.log(
      ...rows[0].map((_, k) => {
        const v = rows.map((r) => r[k]).sort((a, b) => a - b);
        return [v[Math.floor(rounds / 2)], v[0], v.at(-1)]
          .map((x) => x.toFixed(3))
          .join("/");
      }),
    );
}
