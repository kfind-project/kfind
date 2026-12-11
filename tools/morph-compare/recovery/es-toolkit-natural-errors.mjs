import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const [binary, resources, checkout, fixture] = process.argv.slice(2).map(path => resolve(path));
assert(checkout, "usage: node es-toolkit-natural-errors.mjs KFIND RESOURCES CHECKOUT [FIXTURE]");
const cases = readFileSync(fixture ?? new URL("es-toolkit-natural-errors.jsonl", import.meta.url), "utf8")
  .trim().split("\n").map(line => JSON.parse(line));
const git = (...args) => execFileSync("git", args, { cwd: checkout, encoding: "utf8" });
const sha256 = bytes => createHash("sha256").update(bytes).digest("hex");
const documents = new Set();
const editors = new Set();

function readVariant(test, variant) {
  const revision = variant === "before" ? `${test.commit}^` : test.commit;
  const gold = test[variant];
  const source = git("show", `${revision}:${test.file}`).split("\n")[test.line - 1];
  assert.equal(sha256(source), gold.sha256);
  assert.equal(Buffer.from(source).subarray(...gold.token).toString(), gold.word);
  return source;
}

function match(source, query, policy) {
  const args = ["--raw", "--json", "--no-pager", "--data-dir", resources];
  if (policy === "fuzzy") args.push("--fuzzy");
  const run = spawnSync(binary, [...args, "--", query, "-"], { input: source, encoding: "utf8" });
  assert.ifError(run.error);
  assert([0, 1].includes(run.status), run.stderr);
  assert.equal(run.stderr, "");
  return run.stdout.trim().split("\n").filter(Boolean).flatMap(line => {
    const { absolute_byte_offset: base, spans } = JSON.parse(line);
    return spans.map(({ core, token }) => ({
      core: [base + core.start, base + core.end],
      token: [base + token.start, base + token.end],
    }));
  });
}

for (const test of cases) {
  const editor = git("show", "-s", "--format=%ae", test.commit).trim();
  assert(!documents.has(test.file) && !editors.has(editor));
  documents.add(test.file);
  editors.add(editor);
  const before = readVariant(test, "before");
  const after = readVariant(test, "after");
  const [start, end] = test.before.token;
  const bytes = Buffer.from(before);
  assert.equal(bytes.subarray(0, start).toString() + test.after.word
    + bytes.subarray(end).toString(), after);
  for (const policy of ["smart", "fuzzy"]) {
    for (const [variant, text] of [["before", before], ["after", after], ["negative", before]]) {
      const query = variant === "negative" ? test.negative : test.query;
      const intended = variant === "negative" ? null : test[variant];
      console.log(JSON.stringify({ commit: test.commit, genre: test.genre, file: test.file,
        policy, variant, query, scope: test.scope, gold: intended?.[test.scope] ?? null,
        matches: match(text, query, policy) }));
    }
  }
}
