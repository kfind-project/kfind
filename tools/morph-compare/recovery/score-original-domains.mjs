import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const rows = readFileSync(0, "utf8").trimEnd().split("\n").map(line => JSON.parse(line));
const policies = ["smart", "precise", "fuzzy", "combined"];
if (rows.some(row => row.policy === "recall")) policies.push("recall", "recall-precise");
const queries = Map.groupBy(rows, row => row.id);
for (const [id, group] of queries) {
  assert.deepEqual(group.map(row => row.policy).sort(), [...policies].sort(), id);
  const identity = ({ genre, source, line, sha256, query, scope, gold }) =>
    [genre, source, line, sha256, query, scope, gold];
  for (const result of group) assert.deepEqual(identity(result), identity(group[0]), id);
}

function matrix(tp, fp, tn, fn) {
  const percent = (a, b) => b ? Number((100 * a / b).toFixed(2)) : null;
  return { tp, fp, tn, fn, precision: percent(tp, tp + fp), recall: percent(tp, tp + fn),
    f1: percent(2 * tp, 2 * tp + fp + fn) };
}

function score(results) {
  const documents = new Set();
  let success = 0, incomplete = 0;
  let hit = 0, extra = 0, empty = 0, missed = 0;
  let tp = 0, fp = 0, fn = 0;
  const core = { exact: 0, total: 0 };
  const token = { exact: 0, total: 0 };
  const failures = [];
  for (const { id, source, line, gold, scope, matches, status, diagnostic } of results) {
    documents.add(JSON.stringify([source, line]));
    assert(["core", "token"].includes(scope), id);
    if (status === 2) {
      assert.match(diagnostic, /: (partial|verification-limit|presentation-limit)$/mu, id);
      incomplete++;
    } else {
      assert.equal(status, matches.length ? 0 : 1, id);
    }
    if (gold.length) {
      if (matches.length) hit++;
      else missed++;
    } else if (matches.length) extra++;
    else empty++;
    const remaining = new Set(gold.map(range => range.join(":")));
    assert.equal(remaining.size, gold.length, id);
    const tally = scope === "core" ? core : token;
    tally.total += gold.length;
    let surplus = 0;
    for (const match of matches) {
      if (remaining.delete(match[scope].join(":"))) {
        tp++;
        tally.exact++;
      } else surplus++;
    }
    fp += surplus;
    fn += remaining.size;
    if (status === 2 || surplus || remaining.size) {
      failures.push({ id, incomplete: status === 2, extra: surplus, missing: remaining.size });
    } else success++;
  }
  assert.equal(hit + extra + empty + missed, results.length);
  assert.equal(tp + fn, core.total + token.total);
  const raw = { document: matrix(hit, extra, empty, missed), span: matrix(tp, fp, empty, fn) };
  return { documents: documents.size, queries: results.length, success, incomplete, core, token,
    raw, contractAdjusted: raw, reviews: 0, failures };
}

for (const policy of policies) {
  const results = rows.filter(row => row.policy === policy);
  const groups = Map.groupBy(results, row => row.genre);
  if (groups.has("learner") && groups.has("corrected")) {
    groups.set("general", results.filter(row => !["learner", "corrected"].includes(row.genre)));
  }
  groups.set("all", results);
  for (const [genre, group] of groups) {
    console.log(JSON.stringify({ policy, genre, ...score(group) }));
  }
}
