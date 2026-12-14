import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const [fixture, trace] = process.argv.slice(2);
const bytes = readFileSync(fixture);
const digest = (s) => createHash("sha256").update(s).digest("hex");
const cases = bytes.toString().trim().split("\n").map(JSON.parse);
if (trace === "--blind") {
  const cards = cases.map(({ text, query, pos }) => ({
    id: digest(JSON.stringify([text, query, pos])),
    text,
    query,
    pos,
  }));
  for (const card of cards.sort((a, b) => a.id.localeCompare(b.id)))
    console.log(JSON.stringify(card));
  process.exit(0);
}
const report = JSON.parse(readFileSync(trace));
assert.equal(report.fixture_sha256, digest(bytes));
const rows = new Map(report.results.map((row) => [row.id, row]));
assert.equal(rows.size, cases.length);
const misses = new Map();
const documents = [0, 0, 0, 0];
let exact = 0,
  extra = 0;
for (const {
  id,
  expected,
  gold_byte_start: start,
  gold_byte_end: end,
} of cases) {
  const { spans, recovery_trace: events } = rows.get(id);
  documents[spans.length ? (expected ? 0 : 1) : expected ? 3 : 2]++;
  const hit =
    expected && spans.some((s) => s.byte_start === start && s.byte_end === end);
  exact += Number(hit);
  extra += spans.length - Number(hit);
  if (!expected || spans.length) continue;
  const local = events.filter(
    ({ anchor }) => start <= anchor.start && anchor.end <= end,
  );
  const stages =
    [...new Set(local.map((e) => e.stage))].sort().join("+") ||
    "no-target-anchor";
  const key =
    stages + (local.some((e) => e.analysis_input !== null) ? "/analysis" : "");
  if (!misses.has(key)) misses.set(key, []);
  misses.get(key).push(id);
}
console.log({ documents, exact, extra });
for (const [stage, ids] of misses)
  console.log(stage, ids.length, ids.join(" "));
