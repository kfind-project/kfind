import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const paths = process.argv.slice(2);
assert(paths.length, "usage: node recovery-standard-differences.mjs OBSERVATIONS.jsonl...");
const policies = [["smart", "fuzzy"], ["precise", "combined"]];
const contains = (ranges, gold) => ranges.some(range => range[0] === gold[0] && range[1] === gold[1]);

for (const path of paths) {
  const pairs = new Map();
  for (const line of readFileSync(path, "utf8").trimEnd().split("\n")) {
    const row = JSON.parse(line);
    if (row.variant === "negative") continue;
    const id = row.id ?? `${row.commit}:${row.file}`;
    const key = JSON.stringify([id, row.query]);
    if (!pairs.has(key)) pairs.set(key, new Map());
    const variant = { before: "original", after: "corrected" }[row.variant] ?? row.variant;
    const observation = `${variant}/${row.policy}`;
    assert(!pairs.get(key).has(observation), `duplicate ${key} ${observation}`);
    pairs.get(key).set(observation, row);
  }

  for (const [standard, fuzzy] of policies) {
    const differences = [];
    const standardOriginalDifferences = [];
    let cases = 0;
    let correctedMisses = 0;
    for (const [key, observations] of pairs) {
      const original = observations.get(`original/${fuzzy}`);
      const standardOriginal = observations.get(`original/${standard}`);
      const corrected = observations.get(`corrected/${standard}`);
      if (!original && !standardOriginal && !corrected) continue;
      assert(original && standardOriginal && corrected, `missing a paired observation for ${key}`);
      for (const row of [original, standardOriginal, corrected]) {
        assert([undefined, 0, 1].includes(row.status) && !row.diagnostic,
          `incomplete observation for ${key}: ${JSON.stringify(row)}`);
      }
      cases++;
      function evidence(row) {
        const scope = row.contract_scope ?? row.scope;
        const gold = row.contract ?? row.gold;
        const ranges = Array.isArray(row.matches)
          ? row.matches.map(match => match[scope])
          : row.matches[scope];
        return { scope, gold, ranges, hit: contains(ranges, gold) };
      }
      const before = evidence(original);
      const after = evidence(corrected);
      if (!after.hit) correctedMisses++;
      if (before.hit && !after.hit) {
        const [id, query] = JSON.parse(key);
        const fromStandard = evidence(standardOriginal);
        const entry = { id, query, original: before, standardOriginal: fromStandard, corrected: after };
        if (fromStandard.hit) standardOriginalDifferences.push(entry);
        else differences.push(entry);
      }
    }
    if (cases) {
      console.log(JSON.stringify({ path, standard, fuzzy, cases, correctedMisses,
        differences, standardOriginalDifferences }));
    }
  }
}
