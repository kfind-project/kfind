import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [baseline, candidate, resources] = process.argv.slice(2);
assert(resources, "usage: node direct-particle-lexical-contrasts.mjs BASELINE CANDIDATE RESOURCES");

const sentences = [
  ["j:는", "사람 또는 사물"],
  ["j:는", "‘또’‹는› 자주 나오는 부사다."],
  ["j:만", "하지만 곧 돌아왔다."],
  ["j:만", "‘하지만’‹만› 빼면 문장이 자연스럽다."],
  ["j:는", "지나는 사람이 문을 열었다."],
  ["j:는", "사람‹은› 방법을 바꾸었다."],
  ["j:만", "단 한 번‹만› 다시 시도한다."],
];

function search(binary, profile, mode, query, source) {
  const options = ["--data-dir", resources, "--json", "--no-pager"];
  if (profile === "embedded") options.push("--embedded");
  if (mode !== "auto") options.push(`--${mode}`);
  const result = spawnSync(binary, [...options, "--", query, "-"], {
    input: source, encoding: "utf8",
  });
  assert.ifError(result.error);
  assert([0, 1].includes(result.status), result.stderr);
  assert.equal(result.stderr, "");
  return result.stdout.trim().split("\n").filter(Boolean).flatMap(line => {
    const { absolute_byte_offset: base, spans } = JSON.parse(line);
    return spans.map(({ core, token }) =>
      [core, token].map(({ start, end }) => [base + start, base + end]));
  });
}

for (const [query, marked] of sentences) {
  for (const normalization of ["NFC", "NFD"]) {
    let source = "";
    const gold = [];
    for (const [index, text] of marked.normalize(normalization).split(/‹([^›]+)›/u).entries()) {
      if (index % 2) {
        const start = Buffer.byteLength(source);
        gold.push([start, start + Buffer.byteLength(text)]);
      }
      source += text;
    }
    for (const profile of ["full-pos", "embedded"]) {
      for (const mode of ["raw", "auto", "text"]) {
        const before = search(baseline, profile, mode, query, source);
        const after = search(candidate, profile, mode, query, source);
        assert.deepEqual(after, before, `${query} ${source}`);
        console.log(JSON.stringify({ query, source, normalization, profile, mode, gold, before, after }));
      }
    }
  }
}
