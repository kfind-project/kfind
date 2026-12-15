import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const [vue, react, binary, resources] = process.argv.slice(2);
assert(vue && react && Boolean(binary) === Boolean(resources),
  "usage: node git-corrections-reserve.mjs VUE_CHECKOUT REACT_CHECKOUT [KFIND RESOURCES]");
const checkouts = { vue, react };
const manifest = new URL("git-corrections-reserve.jsonl", import.meta.url);
const cases = readFileSync(manifest, "utf8").trimEnd().split("\n").map(line => JSON.parse(line));

const policies = process.argv[6] === "--compare-recall" ? [
  ["smart", []],
  ["fuzzy", ["--fuzzy"]],
  ["recall", ["--fuzzy-recall"]],
] : [
  ["smart", []],
  ["fuzzy", ["--fuzzy"]],
  ["precise", ["--precise"]],
  ["combined", ["--fuzzy", "--precise"]],
];
const utf8 = new TextDecoder("utf-8", { fatal: true });

function unique(values, label) {
  assert.equal(new Set(values).size, values.length, `duplicate ${label}`);
}

function verifyCase(test) {
  const git = (...args) => execFileSync("git", args, {
    cwd: checkouts[test.source], encoding: "utf8",
  });
  const prior = `${test.revision}^1`;
  const variants = [["before", prior], ["after", test.revision]].map(([version, revision]) => {
    const text = git("show", `${revision}:${test.file}`).split("\n")[test.line - 1];
    const bytes = Buffer.from(text);
    const gold = test[version];
    const editEnd = test.start + Buffer.byteLength(gold.edit);
    assert.equal(createHash("sha256").update(bytes).digest("hex"), gold.sha256, test.id);
    assert.equal(bytes.subarray(test.start, editEnd).toString(), gold.edit, test.id);
    for (const [start, end] of [gold.token, gold.contract]) {
      assert(test.start <= start && start < end && end <= editEnd, test.id);
      utf8.decode(bytes.subarray(start, end));
    }
    return { version, text, prefix: bytes.subarray(0, test.start), suffix: bytes.subarray(editEnd), gold };
  });
  const [before, after] = variants;
  assert.notEqual(before.gold.edit, after.gold.edit, test.id);
  assert.deepEqual([before.prefix, before.suffix], [after.prefix, after.suffix], test.id);
  const range = `${test.line},${test.line}`;
  const blame = git("blame", "--line-porcelain", "-L", range, prior, "--", test.file);
  const writer = /^author-mail <(.+)>$/mu.exec(blame)?.[1];
  const editor = git("show", "-s", "--format=%ae", test.revision).trim();
  assert(writer && editor, test.id);
  return { test, variants, writer: writer.toLowerCase(), editor: editor.toLowerCase() };
}

function search(text, query, flags) {
  const run = spawnSync(resolve(binary), ["--data-dir", resolve(resources), "--raw", "--json",
    "--no-pager", "--explain", "match", ...flags, "--", query, "-"], { input: text, encoding: "utf8" });
  assert.ifError(run.error);
  assert([0, 1, 2].includes(run.status), run.stderr);
  const matches = run.stdout.split("\n").filter(Boolean).flatMap(line => {
    const { type, absolute_byte_offset: offset, spans } = JSON.parse(line);
    assert.equal(type, "match");
    return spans.map(({ core, token, origins }) => ({
      core: [offset + core.start, offset + core.end],
      token: [offset + token.start, offset + token.end],
      origins,
    }));
  });
  return { status: run.status, diagnostic: run.stderr, matches };
}

const verified = cases.map(verifyCase);
unique(cases.map(test => test.id), "case ID");
unique(cases.map(test => `${test.source}/${test.file}`), "document");
unique(verified.map(item => item.writer), "original writer");
unique(verified.map(item => item.editor), "editor");
unique(verified.map(({ variants }) => variants[0].text.normalize("NFC").replace(/[^\p{L}\p{N}]/gu, "")),
  "normalized original excerpt");

if (!binary) {
  console.log(JSON.stringify({ cases: verified.length, writers: verified.length, editors: verified.length }));
} else {
  for (const { test, variants } of verified) {
    const queries = [
      ["untagged", test.query, test.control],
      ["tagged", test.tagged, test.taggedControl],
    ];
    for (const [policy, flags] of policies) {
      for (const { version, text, gold } of variants) {
        for (const [profile, positive, negative] of queries) {
          for (const [query, expected] of [[positive, { token: gold.token, contract: gold.contract }],
            [negative, null]]) {
            console.log(JSON.stringify({ id: test.id, source: test.source, kind: test.kind,
              query, profile, version, policy, gold: expected, contractScope: test.contractScope,
              ...search(text, query, flags),
            }));
          }
        }
      }
    }
  }
}
