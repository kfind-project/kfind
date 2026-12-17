import { readFileSync } from "node:fs";
import { spawnSync, spawn } from "node:child_process";
import { once } from "node:events";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";

const [data, corpus, left, right, mode] = process.argv.slice(2);
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const summary = (values) => {
  const sorted = values.toSorted((a, b) => a - b);
  return [sorted[10], sorted[19]];
};
const natural =
  readFileSync(corpus, "utf8")
    .split("\n")
    .filter((l) => l.startsWith("# text = "))
    .map((l) => l.slice(9))
    .join("\n") + "\n";
const workloads = [
  [
    "general",
    "걷다",
    "길을 걸었다. 오늘은 바람이 불고 비가 내렸다.\n".repeat(4000),
  ],
  ["natural", "가다", natural],
  ["dense", "드리다", "드렸잖아요 드렸잖아 드렸잖소 드렸습니다\n".repeat(1500)],
  ["compound", "꿰다", "꿰입었다 꿰찔렀다 꿰입었 꿰찔렀\n".repeat(1500)],
  ["rejected", "까다", "가까운 가까운 가까운 까다\n".repeat(1500)],
  [
    "mixed",
    "걷다",
    "걸었다 걷고 있었다 걷지 않았다 걷어붙였다 걸으셨다\n".repeat(100),
  ],
];
async function measure(bin, q, text, flags) {
  const start = performance.now();
  const p = spawn(bin, [
    "--data-dir",
    data,
    "--threads",
    "1",
    "--raw",
    ...flags,
    "v:" + q,
  ]);
  const chunks = [];
  let first;
  p.stdout.on("data", (chunk) => {
    first ??= performance.now() - start;
    chunks.push(chunk);
  });
  let error = "";
  p.stderr.on("data", (chunk) => {
    error += chunk;
  });
  p.stdin.end(text);
  const [code] = await once(p, "close");
  const elapsed = performance.now() - start;
  assert.ok(
    code === 0 ||
      (flags.includes("--precise") &&
        code === 2 &&
        error.trim() === "kfind: -: verification-limit"),
    error,
  );
  const out = Buffer.concat(chunks);
  return [elapsed, first, out.length, hash(out), code];
}
if (mode === "pool")
  workloads.splice(
    0,
    workloads.length,
    workloads[0],
    ["derive", "하다", "공부했다 요청했다 작업했다 일을 했다\n".repeat(1500)],
    [
      "passive",
      "되다",
      "해결됐다 적용됐다 완성됐다 준비가 됐다\n".repeat(1500),
    ],
  );
for (const [label, q, text] of workloads) {
  for (const flags of mode === "pool"
    ? [[]]
    : [
        [],
        ["--count"],
        ["--json"],
        ["--json", "--morphology"],
        ["--json", "--precise", "--morphology"],
      ]) {
    const all = [[], []];
    for (let i = 0; i <= 21; i++)
      for (const j of i % 2 ? [1, 0] : [0, 1]) {
        const r = await measure([left, right][j], q, text, flags);
        if (i) all[j].push(r);
      }
    for (let j = 0; j < 2; j++)
      for (const r of all[j])
        assert.equal(r[3], all[flags.includes("--morphology") ? j : 0][0][3]);
    console.log(
      JSON.stringify({
        label,
        flags,
        sha: hash(text),
        summary: all.map((rows) => [
          ...summary(rows.map((r) => r[0])),
          rows[0][2],
        ]),
        all,
      }),
    );
  }
}
