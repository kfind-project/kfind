import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const [binary, resourceDir, fixture = new URL("independent-standard-morphology.jsonl", import.meta.url)] =
  process.argv.slice(2);
assert(binary && resourceDir, "usage: node independent-standard-morphology.mjs KFIND RESOURCES [FIXTURE]");
const policies = [["smart", []], ["precise", ["--precise"]],
  ["fuzzy", ["--fuzzy"]], ["combined", ["--fuzzy", "--precise"]]];
if (process.argv[5] === "--fuzzy-recall") {
  policies.push(["recall", ["--fuzzy-recall"]], ["recall-precise", ["--fuzzy-recall", "--precise"]]);
}
const ids = new Set();
for (const line of readFileSync(fixture === "-" ? 0 : fixture, "utf8").trimEnd().split("\n")) {
  const { id, marked, query, scope, ...origin } = JSON.parse(line);
  assert(!ids.has(id), id);
  ids.add(id);
  const parts = marked.split(/‹([^›]+)›/u);
  const gold = [];
  let text = "";
  for (const [index, part] of parts.entries()) {
    const start = Buffer.byteLength(text);
    text += part;
    if (index % 2) gold.push([start, Buffer.byteLength(text)]);
  }
  for (const [policy, options] of policies) {
    const run = spawnSync(resolve(binary), ["--data-dir", resolve(resourceDir), "--raw", "--json",
      "--no-pager", ...options, "--", query, "-"], { input: text, encoding: "utf8" });
    assert.ifError(run.error);
    assert([0, 1, 2].includes(run.status), run.stderr);
    const matches = run.stdout.trim().split("\n").filter(Boolean).flatMap(row => {
      const { absolute_byte_offset: base, spans } = JSON.parse(row);
      return spans.map(({ core, token }) => ({
        core: [base + core.start, base + core.end],
        token: [base + token.start, base + token.end],
      }));
    });
    console.log(JSON.stringify({ id, ...origin, query, scope, policy, gold, matches,
      status: run.status, diagnostic: run.stderr }));
  }
}
