import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const [baseline, candidate, data] = process.argv.slice(2);
assert(baseline && candidate && data, "usage: node adaptive-precision.mjs BASELINE CANDIDATE DATA");
const digest = (value) => createHash("sha256").update(value).digest("hex");
const source = readFileSync("tools/morph-compare/competition/contextual-natural-object-reserve.tsv", "utf8");
const builds = { baseline, candidate };

function search(binary, query, text, args = ["--precise"], format = "--json") {
  const result = spawnSync("/usr/bin/time", ["-l", binary, "--raw", "--data-dir", data,
    "--threads", "1", format, ...args, "--", query, "-"], { input: text, encoding: "utf8" });
  assert(result.status !== null && [0, 1, 2].includes(result.status), result.stderr || result.error);
  const diagnostic = result.stderr.split("\n").find((line) => line.startsWith("kfind:")) ?? "";
  const matches = format === "--json" ? result.stdout.trim().split("\n").filter(Boolean)
    .flatMap((line) => {
      const record = JSON.parse(line);
      return record.spans.map(({ token }) => [record.absolute_byte_offset + token.start,
        record.absolute_byte_offset + token.end].join(":"));
    }) : Number(result.stdout);
  const rss = Number(result.stderr.match(/(\d+)\s+maximum resident set size/)?.[1]);
  return { matches, status: result.status, diagnostic, rss };
}

const observations = [];
for (const row of source.trimEnd().split("\n").slice(1)) {
  const [id, lemma, pos, marked] = row.split("\t");
  for (const normalization of ["NFC", "NFD"]) {
    const expected = new Map();
    let removed = 0;
    const normalized = marked.normalize(normalization);
    const text = normalized.replace(/([‹⟪])([^›⟫]+)[›⟫]/gu, (_, marker, token, index) => {
      const start = Buffer.byteLength(normalized.slice(0, index)) - removed;
      expected.set(`${start}:${start + Buffer.byteLength(token)}`, marker === "‹");
      removed += Buffer.byteLength("‹›");
      return token;
    });
    const results = Object.fromEntries(Object.entries(builds).map(([name, binary]) =>
      [name, search(binary, `${pos === "verb" ? "v" : "adj"}:${lemma}`, text)]));
    observations.push({ id, normalization, scalars: [...text.normalize("NFC")].length,
      targets: [...expected], ...results });
  }
}

const workload = {
  short: "검사관이 장비에서 고장이 난 부위를 특정했다.",
  long: "장비가 언제부터 정상적으로 작동하지 않았는지 확인하기 위해 현장에 파견된 검사관이 여러 차례 시험을 거쳐 장비에서 고장이 난 부위를 특정했다.",
};
const checks = [];
for (const [name, text] of Object.entries(workload)) {
  for (const normalization of ["NFC", "NFD"]) {
    for (const args of [["--precise"], ["--fuzzy", "--precise"]]) {
      const input = text.normalize(normalization);
      const suffix = "특정했다".normalize(normalization);
      const start = Buffer.byteLength(input.slice(0, input.lastIndexOf(suffix)));
      for (const pos of ["adj", "v"]) {
        const query = `${pos}:특정하다`;
        const before = search(baseline, query, input, args);
        const after = search(candidate, query, input, args);
        assert.deepEqual(after.matches, pos === "v" ? [`${start}:${start + Buffer.byteLength(suffix)}`] : []);
        assert.equal(after.status, pos === "v" ? 0 : 1);
        checks.push({ name, normalization, query, args, baseline: before, candidate: after });
      }
    }
  }
}

const times = [];
for (const [name, sentence] of Object.entries(workload)) {
  const input = `${sentence}\n`.repeat(1200);
  for (let repetition = 0; repetition < 6; repetition++) {
    const order = Object.entries(builds);
    if (repetition % 2) order.reverse();
    for (const [build, binary] of order) {
      const start = performance.now();
      const result = search(binary, "adj:특정하다", input, ["--precise"], "--count");
      times.push({ name, build, repetition, ms: performance.now() - start,
        bytes: Buffer.byteLength(input), sha256: digest(input), ...result });
    }
  }
}

console.log(JSON.stringify({ source: digest(source), observations, checks, times }, null, 2));
