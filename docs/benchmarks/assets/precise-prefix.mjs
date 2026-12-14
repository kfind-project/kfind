import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";

const [baseline, candidate, stem] = process.argv.slice(2);
const queries =
  "n:비빔밥 n:카레라이스 n:일보 학교 v:가다 사용 최고 n:최고 v:바뀌다 v:사귀다 v:쥐다 v:뛰다 n:신발 영화 v:먹다 안내소 adv:그래서 adj:적합하다 adj:정당하다".split(
    " ",
  );
const policies = [
  "",
  "--exact",
  "--broad",
  "--literal",
  "--precise",
  "--fuzzy",
  "--fuzzy-recall",
  "--fuzzy --precise",
  "--fuzzy-recall --precise",
];
let cases = 0,
  previous = 0,
  current = 0;
const digest = createHash("sha256");
for (const scope of ["--raw", "", "--text", "--comments"]) {
  const path = stem + (scope === "--comments" ? ".rs" : ".md");
  const text = readFileSync(path);
  assert.equal(
    createHash("sha256").update(text).digest("hex"),
    "ad047a0c42540f43036726eca379b4e636b06d8820b4f79a55f398858511655f",
  );
  for (const policy of policies)
    for (const query of queries) {
      const args = [
        "--json",
        "--no-pager",
        "--threads",
        "1",
        scope,
        ...policy.split(" "),
        query,
      ].filter(Boolean);
      function run(bin, stdin) {
        const input = stdin ? text : undefined;
        const r = spawnSync(bin, stdin ? args : [...args, path], {
          input,
          encoding: "utf8",
        });
        assert.ok([0, 1, 2].includes(r.status), r.stderr);
        assert.equal(
          r.stderr,
          r.status === 2
            ? "kfind: " + (stdin ? "-" : path) + ": verification-limit\n"
            : "",
        );
        const matches = r.stdout
          .trim()
          .split("\n")
          .filter(Boolean)
          .map((line) => {
            const row = JSON.parse(line);
            delete row.path;
            return row;
          });
        return { matches, status: r.status };
      }
      const base = run(baseline, false),
        after = run(candidate, false);
      assert.deepEqual(after, run(candidate, true));
      assert.deepEqual(base.matches, after.matches);
      digest.update(JSON.stringify(after.matches));
      if (base.status === 2) previous++;
      if (after.status === 2) current++;
      if (base.status !== after.status)
        console.log(scope, policy, query, base.status, after.status);
      cases++;
    }
}
console.log({ cases, previous, current, sha256: digest.digest("hex") });
for (const [query, token] of [
  ["adj:적합하다", "적합한"],
  ["adj:정당하다", "정당한"],
  ["v:검증하다", "검증할"],
]) {
  const long = "자료 ".repeat(100);
  for (const [before, after, status] of [
    ["", long, 0],
    [long, long, 2],
    ["", "자료.", 0],
  ]) {
    for (const form of ["NFC", "NFD"]) {
      const input = (before + token + " " + after).normalize(form);
      const result = spawnSync(
        candidate,
        ["--raw", "--json", "--precise", query],
        {
          input,
          encoding: "utf8",
        },
      );
      assert.equal(result.status, status, result.stderr);
      assert.equal(result.stderr.includes("verification-limit"), status === 2);
      const start = Buffer.byteLength(before.normalize(form));
      const range = {
        start,
        end: start + Buffer.byteLength(token.normalize(form)),
      };
      assert.deepEqual(
        JSON.parse(result.stdout).spans.map(({ core, token }) => [core, token]),
        [[range, range]],
      );
    }
  }
}
