import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const [observations, reviewPath] = process.argv.slice(2);
assert(observations, "usage: node ksl-range-review.mjs CLI_OBSERVATIONS.jsonl [RANGE_REVIEW.tsv]");
const review = readFileSync(
  reviewPath ?? new URL("2026-12-11-ksl-range-review.tsv", import.meta.url), "utf8",
).trim().split("\n").slice(1);
const assessments = new Map(review.map(row => {
  const [id, variant, start, end, assessment] = row.split("\t");
  return [[id, variant, start, end].join("\t"), assessment];
}));
assert.equal(assessments.size, review.length, "two assessments for one range");
const records = readFileSync(observations, "utf8").trim().split("\n").map(row => JSON.parse(row));

for (const policy of ["fuzzy", "combined"]) {
  const counts = new Map();
  const used = new Set();
  const changes = [];
  let returned = 0;
  for (const row of records.filter(row => row.policy === policy && row.variant !== "corrected")) {
    for (const range of row.matches.token) {
      const key = [row.id, row.variant, ...range].join("\t");
      const isTarget = row.variant === "original"
        && range[0] === row.raw[0] && range[1] === row.raw[1];
      const assessment = isTarget ? "exact-target" : assessments.get(key);
      if (assessment) {
        if (!isTarget) used.add(key);
        counts.set(assessment, (counts.get(assessment) ?? 0) + 1);
      } else {
        changes.push({ id: row.id, variant: row.variant, range });
      }
      returned++;
    }
  }
  const disappeared = [...assessments.keys()].filter(key => !used.has(key));
  const valid = ["exact-target", "contract-core", "separate-valid"]
    .reduce((count, type) => count + (counts.get(type) ?? 0), 0);
  const invalid = counts.get("false-positive") ?? 0;
  console.log(JSON.stringify({ policy, returned, counts: Object.fromEntries(counts),
    valid, invalid, allReturnedPrecisionLowerBound: valid / returned,
    conclusivePrecision: valid / (valid + invalid), disappeared, unreviewed: changes }));
}
