import { readFileSync } from "node:fs";
import { spawnSync, spawn } from "node:child_process";
import { once } from "node:events";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";

const [data, corpus] = process.argv.slice(2);
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const summary = (values) => {
  const sorted = values.toSorted((a, b) => a - b);
  return [sorted[10], sorted[19]];
};
const words = [
  "nikl-doeda-hosts",
  "stdict-ha-roots",
  "nikl-prefix-ha-derivation-hosts",
].flatMap((file) =>
  [
    ...readFileSync("data/rules/" + file + ".rs", "utf8").matchAll(
      /"([^"]+)"/gu,
    ),
  ].map((m) => m[1]),
);
const input = words.flatMap((w) => [w, w + "!"]).join("\n") + "\n";
for (const file of [
  "nikl-doeda-hosts",
  "stdict-ha-roots",
  "nikl-prefix-ha-derivation-hosts",
]) {
  const table = Array.from(
    readFileSync("data/rules/" + file + ".rs", "utf8").matchAll(/"([^"]+)"/gu),
    (m) => m[1],
  );
  assert.deepEqual(table, Array.from(new Set(table)).sort());
}
for (const key of ["", "😀", "가", "\uFFFF", words[0], words.at(-1)]) {
  const results = ["target/host-a", "target/host-b"].map((bin) =>
    spawnSync(bin, [], { input: key + "\n", encoding: "utf8" }),
  );
  assert.ok(results.every((r) => r.status === 0));
  assert.equal(
    results[0].stdout.split("\n")[1],
    results[1].stdout.split("\n")[1],
  );
}
const times = [[], []];
let signature;
for (let i = 0; i <= 21; i++)
  for (const j of i % 2 ? [1, 0] : [0, 1]) {
    const result = spawnSync(["target/host-a", "target/host-b"][j], [], {
      input,
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    const [line, ...body] = result.stdout.split("\n");
    signature ??= hash(body.join("\n"));
    assert.equal(hash(body.join("\n")), signature);
    if (i) times[j].push(Number(line.split(" ")[0]) / 1e6);
  }
console.log(
  JSON.stringify({
    label: "tables",
    words: words.length,
    sha: hash(input),
    times,
    summary: times.map(summary),
  }),
);

if (process.argv.includes("--tables-only")) process.exit(0);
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
for (const [label, q, text] of workloads) {
  if (process.argv.includes("--repeat-rejected") && label !== "rejected")
    continue;
  for (const flags of [
    [],
    ["--count"],
    ["--json"],
    ["--json", "--morphology"],
    ["--json", "--precise", "--morphology"],
  ]) {
    if (process.argv.includes("--repeat-rejected") && flags.length) continue;
    const bins = flags.includes("--morphology")
      ? ["target/release/kfind"]
      : [
          flags.includes("--json") ? "target/p0/kfind" : "target/base/kfind",
          "target/release/kfind",
        ];
    const all = bins.map(() => []);
    for (let i = 0; i <= 21; i++)
      for (const j of i % 2
        ? bins.map((_, j) => j).reverse()
        : bins.map((_, j) => j)) {
        const r = await measure(bins[j], q, text, flags);
        if (i) all[j].push(r);
      }
    for (const r of all.flat()) assert.equal(r[3], all[0][0][3]);
    console.log(
      JSON.stringify({
        label,
        flags,
        sha: hash(text),
        bytes: Buffer.byteLength(text),
        summary: all.map((rows) => [
          ...summary(rows.map((r) => r[0])),
          ...summary(rows.map((r) => r[1])),
          rows[0][2],
        ]),
        all,
      }),
    );
  }
}
const diagnostics = [];
for (let i = 0; i <= 21; i++) {
  const start = performance.now();
  const result = spawnSync(
    "target/release/examples/candidate_trace",
    [data, "v:치다", "가르쳤다", "6", "128"],
    { encoding: "utf8" },
  );
  const ms = performance.now() - start;
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /BareStemJunction.*included=false/);
  if (i) diagnostics.push(ms);
}
console.log(
  JSON.stringify({
    label: "trace",
    diagnostics,
    summary: summary(diagnostics),
  }),
);
