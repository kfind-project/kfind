import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const [before, after, data] = process.argv.slice(2);
const rows = readFileSync(new URL("observed.tsv", import.meta.url), "utf8")
  .trimEnd()
  .split("\n")
  .slice(1)
  .map((line) => line.split("\t"));
assert.equal(rows.length, 227);
const variants = [2, 5, 8, 11];
function search(bin, lemma, input) {
  const result = spawnSync(
    bin,
    ["--data-dir", data, "--raw", "--json", "v:" + lemma],
    { input, encoding: "utf8" },
  );
  assert.ok([0, 1].includes(result.status), result.stderr);
  return (
    result.stdout
      .trim()
      .split("\n")
      .filter(Boolean)
      .flatMap((line) => JSON.parse(line).spans.map((s) => s.surface))
      .join(",") || "-"
  );
}
function measure(bin) {
  const totals = [0, 0, 0, 0, 0, 0, 0];
  const results = rows.map((row) => {
    const cells = variants.flatMap((i) =>
      row[i] === "NA"
        ? ["NA", "NA"]
        : row.slice(0, 2).map((q) => search(bin, q, row[i])),
    );
    for (let i = 0; i < 3; i++) totals[i] += Number(cells[2 * i] !== "-");
    if (row[11] !== "NA") {
      totals[3]++;
      if (cells[3] !== "-" && cells[7] !== "-") {
        totals[4]++;
        if (cells[2] !== "-") {
          totals[5]++;
          if (cells[6] !== "-") totals[6]++;
        }
      }
    }
    return cells;
  });
  console.error(bin, totals);
  return results;
}
const base = measure(before);
const next = measure(after);
console.log(
  "성분\t전체\t2.3.0과 기준선 차이\t기준선과 후보 차이\t고정 소실군 과거형",
);
for (const [i, row] of rows.entries()) {
  const old = variants.flatMap((j) => row.slice(j + 1, j + 3));
  const diff = (a, b) =>
    a
      .flatMap((v, j) =>
        v === b[j]
          ? []
          : [
              row[variants[Math.floor(j / 2)]] +
                "/" +
                row[j % 2] +
                " " +
                v +
                "→" +
                b[j],
            ],
      )
      .join(", ") || "=";
  const lost =
    row[11] !== "NA" &&
    old[3] !== "-" &&
    old[7] !== "-" &&
    old[2] !== "-" &&
    old[6] === "-";
  console.log(
    [
      ...row.slice(0, 2),
      diff(old, base[i]),
      diff(base[i], next[i]),
      lost ? next[i][6] : "해당없음",
    ].join("\t"),
  );
}
