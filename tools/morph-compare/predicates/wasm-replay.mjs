import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
const [base, candidate] = process.argv.slice(2);
const rows = readFileSync(new URL("observed.tsv", import.meta.url), "utf8")
  .trimEnd()
  .split("\n")
  .slice(1);
for (const dir of [base, candidate]) {
  const { createKfind } = await import(resolve(dir, "node.js"));
  const engine = await createKfind({ resourceProfile: "standard" });
  let checks = 0;
  try {
    for (const line of rows) {
      const row = line.split("\t");
      const changes = [];
      for (const col of [2, 5, 8, 11]) {
        const text = row[col];
        if (text === "NA") continue;
        for (const offset of [0, 1]) {
          const result = await engine.search(text, "v:" + row[offset], {
            scope: "raw",
            details: true,
          });
          assert.equal(result.progress.verification, "complete");
          const actual =
            result.matches.map((m) => text.slice(m.start, m.end)).join(",") ||
            "-";
          const old = row[col + offset + 1];
          if (old !== actual)
            changes.push(text + "/" + row[offset] + " " + old + "→" + actual);
          checks++;
        }
      }
      console.log(row[0] + "\t" + row[1] + "\t" + (changes.join(", ") || "="));
    }
  } finally {
    engine.free();
  }
  assert.equal(checks, 1640);
}
