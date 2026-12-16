import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { once } from "node:events";
import assert from "node:assert/strict";
const [before, after, data] = process.argv.slice(2);
const directory = mkdtempSync(join(tmpdir(), "kfind-predicates-"));
const file = join(directory, "input.txt");
const hash = () => createHash("sha256");
async function run(bin, args, partial, mode) {
  const start = performance.now();
  const p = spawn("/usr/bin/time", [
    "-l",
    bin,
    "--raw",
    "--data-dir",
    data,
    "--threads",
    "1",
    ...mode,
    ...args,
    file,
  ]);
  let first,
    stderr = "",
    lines = 0;
  const digest = hash();
  const chunks = [];
  p.stdout.on("data", (chunk) => {
    first ??= performance.now() - start;
    for (const b of chunk) if (b === 10) lines++;
    digest.update(chunk);
    chunks.push(chunk);
  });
  p.stderr.on("data", (s) => (stderr += s));
  const [code] = await once(p, "close");
  assert.equal(code, partial ? 2 : 0, stderr);
  if (partial) assert.match(stderr, /input.txt: partial\n/);
  assert.ok(lines);
  const elapsed = performance.now() - start;
  const output = Buffer.concat(chunks).toString().trimEnd();
  const hits = mode.includes("--json")
    ? output
        .split("\n")
        .reduce((n, line) => n + JSON.parse(line).spans.length, 0)
    : mode.includes("--count")
      ? Number(output.split(":").at(-1))
      : lines;
  return [
    first,
    elapsed,
    +stderr.match(/(\d+)\s+maximum resident set size/)[1] / 2 ** 20,
    lines,
    digest.digest("hex"),
    hits,
  ];
}
try {
  for (const [label, args, line, n, mode = ["--json"]] of [
    [
      "일반",
      ["v:걷다"],
      "길을 걸었다. 오늘은 바람이 불고 비가 내렸다.\n",
      4000,
    ],
    ["밀집", ["v:집다"], "집어넣고 집어넣었다 집어넣겠지만 집어던졌다\n", 2000],
    [
      "밀집동일범위",
      ["v:집다"],
      "집어넣고 집어넣지만 집어먹고 집어들고\n",
      2000,
    ],
    ["신규", ["v:갈다"], "갈았다 갈아입었다 갈아탔다 갈아엎었다\n", 2000],
    ["신규행", ["v:갈다"], "갈았다 갈아입었다 갈아탔다 갈아엎었다\n", 2000, []],
    [
      "신규count",
      ["v:갈다"],
      "갈았다 갈아입었다 갈아탔다 갈아엎었다\n",
      2000,
      ["--count"],
    ],
    [
      "탈락",
      ["v:갈다"],
      "갈았다 갈아입었 갈아탔 갈아엎었 갈아입었다힣\n",
      2000,
    ],
    ["미등록", ["v:집다"], "집었다 " + "힣".repeat(1000) + "\n", 500],
    ["부분검증", ["v:집다"], "집었다 집어" + "힣".repeat(1000) + "\n", 500],
    ["복구", ["--fuzzy", "v:걷다"], "걸어봣다 돈을 걸다 길을 걸었다\n", 200],
    [
      "대용량",
      ["v:걷다"],
      "걸었다\n" + "오늘도 바람이 불고 비가 내렸다.\n".repeat(1024),
      2500,
    ],
  ]) {
    const input = line.repeat(n);
    writeFileSync(file, input);
    console.log(
      label,
      Buffer.byteLength(input),
      hash().update(input).digest("hex"),
    );
    const all = [[], []];
    for (let i = 0; i < 6; i++)
      for (const j of i % 2 ? [1, 0] : [0, 1]) {
        const r = await run(
          [before, after][j],
          args,
          label === "부분검증",
          mode,
        );
        if (i) all[j].push(r);
      }
    for (const rows of all) {
      assert.ok(rows.every((r) => r[4] === rows[0][4]));
      console.log(
        rows[0][3],
        rows[0][5],
        ...[0, 1, 2].map((k) => {
          const v = rows.map((r) => r[k]).sort((a, b) => a - b);
          return [v[2], v[0], v[4]].map((x) => x.toFixed(2)).join("/");
        }),
      );
    }
    if (!["밀집", "신규"].includes(label))
      assert.equal(all[0][0][4], all[1][0][4]);
  }
} finally {
  rmSync(directory, { recursive: true });
}
