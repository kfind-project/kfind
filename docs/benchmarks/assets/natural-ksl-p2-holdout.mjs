import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";

const [binary, data, corpusPath, fixtureDirectory, manifestPath] = process.argv.slice(2);
assert(binary && data && corpusPath && fixtureDirectory,
  "usage: node natural-ksl-p2-holdout.mjs KFIND DATA_DIR KSL_TEST FIXTURES [MANIFEST]");
const manifest = readFileSync(manifestPath ?? new URL("natural-ksl-p2-holdout.tsv", import.meta.url));
const corpus = readFileSync(corpusPath);
const hash = (data) => createHash("sha256").update(data).digest("hex");
const norm = (sentence) => sentence.normalize("NFC").replace(/\s+/gu, "");
function author(id) {
  if (id.startsWith("ARG-")) return id.split("_").slice(0, 2).join("_");
  if (id.startsWith("KL-H_")) return "KL-H_" + id.split("_")[2];
  return id.split("-").slice(0, id.startsWith("KH-") ? 2 : 3).join("-");
}
const excludedAuthors = new Set();
const excludedSentences = new Set();
for (const file of readdirSync(fixtureDirectory).filter((name) => name.endsWith(".jsonl"))) {
  for (const line of readFileSync(`${fixtureDirectory}/${file}`, "utf8").trimEnd().split("\n")) {
    const row = JSON.parse(line);
    if (typeof row.sent_id === "string") excludedAuthors.add(author(row.sent_id));
    if (row.text) excludedSentences.add(norm(row.text));
  }
}
const source = "tools/morph-compare/recovery/";
for (const file of readdirSync(source).filter((name) => name.endsWith(".tsv"))) {
  for (const id of readFileSync(source + file, "utf8").match(/(?:ARG|KL|KH)-[A-Za-z\d_-]+/g) ?? []) {
    excludedAuthors.add(author(id));
  }
}
if (manifestPath) {
  const previous = readFileSync(new URL("natural-ksl-p2-holdout.tsv", import.meta.url), "utf8");
  for (const line of previous.trimEnd().split("\n").slice(1)) {
    excludedAuthors.add(author(line.split("\t")[0]));
  }
}
const conllu = new Map(corpus.toString("utf8").split(/\n\n+/u).flatMap((block) => {
  const id = block.match(/^# sent_id = (.*)$/mu)?.[1];
  const sentence = block.match(/^# text = (.*)$/mu)?.[1];
  return id && sentence ? [[id, sentence]] : [];
}));
const authors = new Set();
const rows = [];
for (const row of manifest.toString("utf8").trimEnd().split("\n").slice(1)) {
  const [id, observed, corrected, query, negative] = row.split("\t");
  const original = conllu.get(id);
  assert(original, id);
  assert(!excludedSentences.has(norm(original)), id);
  const group = author(id);
  assert(!authors.has(group) && !excludedAuthors.has(group), id);
  authors.add(group);
  const index = original.indexOf(observed);
  assert(index >= 0 && index === original.lastIndexOf(observed), id);
  const begin = Buffer.byteLength(original.slice(0, index));
  rows.push({ id, version: "observed", query, source: original,
    gold: begin + ":" + (begin + Buffer.byteLength(observed)) });
  rows.push({ id, version: "corrected", query, source: original.replace(observed, corrected),
    gold: begin + ":" + (begin + Buffer.byteLength(corrected)) });
  rows.push({ id, version: "negative", query: negative, source: original, gold: null });
}

for (const row of rows) {
  row.matches = {};
  for (const [policy, options] of [
    ["Smart", []], ["Broad", ["--broad"]], ["Fuzzy", ["--fuzzy"]],
    ["Precise", ["--precise"]], ["Fuzzy+Precise", ["--fuzzy", "--precise"]],
  ]) {
    const result = spawnSync(binary, ["--data-dir", data, "--raw", "--json", ...options, "--", row.query, "-"], {
      input: row.source, encoding: "utf8",
    });
    if (result.error) throw result.error;
    assert([0, 1, 2].includes(result.status), result.stderr);
    const ranges = new Set(result.stdout.trimEnd().split("\n").filter(Boolean).flatMap((line) => {
      const json = JSON.parse(line);
      return json.spans.map(({ token }) =>
        (json.absolute_byte_offset + token.start) + ":" + (json.absolute_byte_offset + token.end));
    }));
    row.matches[policy] = { ranges: [...ranges], status: result.status, diagnostics: result.stderr.trim() };
  }
}
const policies = {};
for (const policy of Object.keys(rows[0].matches)) {
  policies[policy] = Object.fromEntries(["observed", "corrected"].map((version) => {
    const positives = rows.filter((row) => row.version === version);
    const negatives = rows.filter((row) => row.version === "negative");
    const tp = positives.filter((row) => row.matches[policy].ranges.includes(row.gold)).length;
    const fp = negatives.filter((row) => row.matches[policy].ranges.length > 0).length;
    const fn = positives.length - tp;
    const tn = negatives.length - fp;
    const extra = positives.flatMap((row) => row.matches[policy].ranges.filter((range) => range !== row.gold)).length;
    return [version, { tp, fp, tn, fn, extra }];
  }));
}
console.log(JSON.stringify({
  manifest: hash(manifest), corpus: hash(corpus), independentAuthors: authors.size, policies, rows,
}, null, 2));
