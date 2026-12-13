import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const [baseline, candidate, resources, probe] = process.argv.slice(2);
assert(baseline && candidate && resources && probe, "usage: irregular-bieup.mjs BASE CANDIDATE RESOURCE_DIR SOURCE_PATHS");
const predicates = ["data/lexicon/predicates.tsv", join(resources, "predicates.enriched.tsv")]
  .flatMap(path => readFileSync(path, "utf8").split("\n").map(line => line.split("\t")))
  .filter(([, , alternation]) => ["BToWo", "BToWa"].includes(alternation));

function openStem(lemma) {
  const stem = lemma.slice(0, -1).normalize("NFD");
  assert(stem.endsWith("ᆸ"), lemma);
  return stem.slice(0, -1).normalize("NFC");
}

const readings = spawnSync(probe, [join(resources, "morphology-component-compact.kfc")], {
  input: predicates.map(([lemma]) => lemma + "\t" + openStem(lemma) + "웁니다\n").join(""),
  encoding: "utf8",
});
assert.ifError(readings.error);
assert.equal(readings.status, 0, readings.stderr);
const competing = new Set(readings.stdout.trim().split("\n").filter(line => line.includes("\ttrue"))
  .map(line => line.split("\t")[0]));

if (process.argv.includes("--fixture")) {
  for (const [query, pos] of predicates) {
    if (pos !== "VA") continue;
    for (const host of [query.slice(0, -1) + "습", openStem(query) + "웁"]) {
      const text = host + "니다";
      console.log(JSON.stringify({ id: query + "/" + text, query, pos: "adjective", text,
        expected: true, gold_byte_start: 0, gold_byte_end: Buffer.byteLength(text) }));
    }
  }
  process.exit(0);
}

function search(binary, query, input, flags) {
  const result = spawnSync(binary, ["--raw", "--data-dir", resources, "--json", "--fuzzy",
    "--no-pager", ...flags, "--", query, "-"], { input, encoding: "utf8" });
  assert.ifError(result.error);
  assert([0, 1].includes(result.status), result.stderr);
  assert.equal(result.stderr, "");
  return result.stdout.trim().split("\n").filter(Boolean).flatMap(line => {
    const { spans, absolute_byte_offset: offset } = JSON.parse(line);
    return spans.map(({ core, token, recoveries }) =>
      [offset + core.start, offset + core.end, offset + token.start, offset + token.end,
        recoveries?.[0]?.corrected, recoveries?.[0]?.rule, recoveries?.[0]?.cost]);
  });
}

for (const flags of [[], ["--precise"]]) {
  let additions = 0;
  let unchanged = 0;
  for (const [lemma, pos] of predicates) {
    const stem = lemma.slice(0, -1);
    const open = openStem(lemma);
    const expected = [];
    let input = "";
    for (const form of ["NFC", "NFD"]) {
      for (const ending of ["니다", "니까"]) {
        for (const repair of [false, true]) {
          input += "🙂 ";
          const start = Buffer.byteLength(input);
          input += (repair ? open : stem).normalize(form);
          const coreEnd = Buffer.byteLength(input);
          input += ((repair ? "웁" : "습") + ending).normalize(form);
          const end = Buffer.byteLength(input);
          if (!repair) {
            expected.push([start, coreEnd, start, end, undefined, undefined, undefined]);
          } else if (ending === "니까") {
            const connected = coreEnd + Buffer.byteLength("웁".normalize(form));
            expected.push([start, connected, start, end, open + "우니까", "hangul-typo.remove-jamo", 1]);
          } else if (!competing.has(lemma)) {
            expected.push([start, coreEnd, start, end, stem + "습" + ending, "nonstandard-morphology.irregular-bieup-ending", 2]);
          }
          input += ".\n";
        }
      }
    }
    const before = search(baseline, lemma, input, flags);
    const after = search(candidate, lemma, input, flags);
    if (pos === "VA") {
      assert.deepEqual(after, expected, lemma);
      assert.deepEqual(before, expected.filter(row => row[6] !== 2), lemma);
    } else {
      assert.deepEqual(after, before, lemma);
    }
    additions += after.length - before.length;
    unchanged += before.length;
  }
  console.log(JSON.stringify({ flags, lemmas: predicates.length, additions, unchanged }));
}
