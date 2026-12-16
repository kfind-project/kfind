import assert from "node:assert/strict";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const [base, candidate] = process.argv.slice(2);
if (candidate) {
  const results = [[], []];
  for (let i = 0; i < 8; i++)
    for (const side of i % 2 ? [1, 0] : [0, 1]) {
      const p = spawnSync(
        process.execPath,
        [fileURLToPath(import.meta.url), [base, candidate][side]],
        { encoding: "utf8" },
      );
      assert.equal(p.status, 0, p.stderr);
      if (i) {
        results[side].push(JSON.parse(p.stdout));
        console.log(i, side, p.stdout.trim());
      }
    }
  for (const rows of results)
    console.log(
      rows[0]
        .map((_, i) => {
          const values = rows.map((r) => r[i]).sort((a, b) => a - b);
          return [values[3], values[0], values[6]]
            .map((x) => x.toFixed(2))
            .join("/");
        })
        .join(" "),
    );
} else {
  const { createKfind } = await import(resolve(base, "node.js"));
  const e = await createKfind({ resourceProfile: "standard" });
  try {
    const output = [];
    for (const [lemma, row] of [
      ["갈다", "갈았다 갈아입었다 갈아탔다 갈아엎었다\n"],
      ["집다", "집어넣고 집어넣지만 집어먹고 집어들고\n"],
    ]) {
      const m = await e.compile("v:" + lemma);
      try {
        const text = row.repeat(2000);
        for (const details of [false, true]) {
          const options = { scope: "raw", details };
          m.search(row, options);
          const start = performance.now();
          const r = m.search(text, options);
          output.push(r.matches.length, performance.now() - start);
          assert.equal(r.progress.verification, "complete");
        }
      } finally {
        m.free();
      }
    }
    console.log(JSON.stringify(output));
  } finally {
    e.free();
  }
}
