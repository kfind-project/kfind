import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
const [bin, data] = process.argv.slice(2);
function run(args, text = "") {
  const r = spawnSync(bin, ["--data-dir", data, ...args], {
    input: text,
    encoding: "utf8",
  });
  assert.ok([0, 1].includes(r.status), r.stderr);
  return r.stdout;
}
const totals = [
  [0, 0, 0, 0],
  [0, 0, 0, 0],
];
for (const [query, text, positive] of [
  ["걷다", "돈을 걸다", false],
  ["걷다", "전화를 걸다", false],
  ["걷다", "돈을 걸고", false],
  ["걷다", "걸어봣다", true],
  ["걷어붙이다", "걷어부치고", true],
  ["걷다", "길을 걷 다", true],
  ["보다", "봣으나", true],
  ["호강하다", "호강햇어요", true],
]) {
  const raw = run(["--raw", "--json", "--fuzzy", "v:" + query], text);
  const spans = raw ? JSON.parse(raw).spans : [];
  const observed = spans.filter((s) => s.recovered);
  const kept = observed.filter(
    (s) =>
      !/pos: verb\s+fine_pos: verb\s+source: (enriched-lexicon|full-pos|embedded)/.test(
        run(["--explain", "query", s.surface]),
      ),
  );
  console.log(
    query,
    text,
    observed.map((s) => s.surface),
    kept.map((s) => s.surface),
  );
  for (const [index, group] of [observed, kept].entries()) {
    totals[index][positive ? (group.length ? 0 : 2) : group.length ? 1 : 3]++;
  }
}
console.log(totals);
