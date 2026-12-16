import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const [pkg, original, output] = process.argv.slice(2);
const { createKfind } = await import(resolve(pkg, "node.js"));
const engine = await createKfind({ resourceProfile: "standard" });
const rows = (file) =>
  readFileSync(file, "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((line) => line.split("\t"));
const results = [
  ["group", "whole", "first", "input", "expected", "actual", "path", "kind"],
];
async function probe(group, word, lemma, text, expected, kind) {
  const result = await engine.search(text, "v:" + lemma, {
    scope: "raw",
    details: true,
  });
  assert.equal(result.progress.verification, "complete");
  const byte = (i) => Buffer.byteLength(text.slice(0, i));
  const spans =
    result.matches
      .map((m) => [byte(m.start), byte(m.end)].join("-"))
      .join(",") || "-";
  const path = result.matches
    .flatMap((m) =>
      m.atoms.flatMap((a) => a.origins.map((o) => o.rulePath.join("+"))),
    )
    .join(",");
  results.push([group, word, lemma, text, expected, spans, path, kind]);
}
try {
  for (const [group, word, , , , lemma, label] of rows(
    resolve(output, "reserve.tsv"),
  )) {
    if (label !== "?")
      await probe(
        group,
        word,
        lemma,
        word,
        label === "-" ? "-" : "0-" + Buffer.byteLength(word),
        "reserve",
      );
  }
  for (const [group, word, lemma, text, expected, , , actual] of rows(
    resolve(original, "evaluation.tsv"),
  )) {
    if (["KAIST", "spacing"].includes(group)) continue;
    await probe(group, word, lemma, text, expected, "original");
    if (!group.endsWith("-partial"))
      assert.equal(results.at(-1)[5], actual, word);
    if (group.endsWith("-partial")) {
      for (const suffix of [".", " ", "은", "힣", "다"])
        await probe(group, word, lemma, text + suffix, "?", "suffix");
    }
  }
  writeFileSync(
    resolve(output, "paths.tsv"),
    results.map((r) => r.join("\t")).join("\n") + "\n",
  );
} finally {
  engine.free();
}
