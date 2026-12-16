import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { resolve } from "node:path";
const rows = readFileSync(new URL("observed.tsv", import.meta.url), "utf8")
  .trim()
  .split("\n")
  .slice(1)
  .map((x) => x.split("\t"));
let baseline;
for (const pkg of process.argv.slice(2)) {
  const { createKfind } = await import(resolve(pkg, "node.js"));
  const e = await createKfind({ resourceProfile: "standard" });
  const spans = [];
  let fixed = 0,
    kept = 0,
    current = 0,
    retained = 0;
  try {
    for (const r of rows) {
      const counts = [];
      for (const col of [2, 5, 8, 11]) {
        if (r[col] === "NA") continue;
        const input = r[col];
        for (const q of r.slice(0, 2)) {
          const result = await e.search(input, "v:" + q, {
            scope: "raw",
            details: true,
          });
          assert.equal(result.progress.verification, "complete");
          counts.push(result.matches.length);
          spans.push(
            result.matches.map((m) => [
              Buffer.byteLength(input.slice(0, m.start)),
              Buffer.byteLength(input.slice(0, m.end)),
            ]),
          );
        }
      }
      if (r[11] !== "NA" && [6, 7, 13].every((i) => r[i] !== "-")) {
        fixed++;
        kept += Number(counts[6] > 0);
      }
      if (counts[2] && counts[3] && counts[7]) {
        current++;
        retained += Number(counts[6] > 0);
      }
    }
    console.log(
      pkg,
      spans.length,
      spans.flat().length,
      kept,
      fixed,
      retained,
      current,
      createHash("sha256").update(JSON.stringify(spans)).digest("hex"),
    );
    if (baseline) {
      let idx = 0,
        added = 0,
        deleted = 0;
      for (const r of rows)
        for (const col of [2, 5, 8, 11]) {
          if (r[col] === "NA") continue;
          for (const lemma of r.slice(0, 2)) {
            const a = baseline[idx].map((p) => p.join("-")),
              b = spans[idx++].map((p) => p.join("-"));
            assert.equal(new Set(b).size, b.length);
            if (a.join() !== b.join()) {
              console.log(
                [r[1], lemma, r[col], a.join() || "-", b.join() || "-"].join(
                  "\t",
                ),
              );
              added += b.filter((x) => !a.includes(x)).length;
              deleted += a.filter((x) => !b.includes(x)).length;
            }
          }
        }
      console.log("added", added, "deleted", deleted);
    } else baseline = spans;
  } finally {
    e.free();
  }
}
