import { spawnSync } from "node:child_process";
import {
  readFileSync,
  writeFileSync,
  statSync,
  mkdtempSync,
  rmSync,
} from "node:fs";
import { createHash } from "node:crypto";
const variants = process.argv.slice(2);
if (variants.length !== 2)
  throw Error("기준선과 후보 CLI 경로를 순서대로 지정하세요.");
const query = "n:평가 v:마감되다";
const sample =
  "평가가 마감된 이후에 확인한다. 평가가 끝났다. 접수가 마감되었다.\n";
const dense = "평가 평가 평가 평가가 마감되었다. 평가가 마감되었다.\n";
const jobs = [
  ["short", sample, query, "--precise"],
  ["atom", sample.repeat(500), "n:평가", "--precise"],
  ["smart", dense.repeat(500), query],
  ["dense", dense.repeat(500), query, "--precise"],
  ["clause", sample.repeat(500), query, "--precise"],
  [
    "group",
    sample.repeat(500),
    "(n:평가 | n:접수) v:마감되다",
    "--precise",
    "--max-gap",
    "48",
  ],
  [
    "triple",
    "사용자가 평가를 작성했다.\n".repeat(500),
    "n:사용자 n:평가 v:작성하다",
    "--precise",
  ],
  ["comments", ("// " + sample).repeat(200), query, "--comments", "--precise"],
  [
    "markdown",
    readFileSync("specs/matching.md", "utf8"),
    "n:검색 n:결과",
    "--text",
    "--precise",
  ],
  ["fuzzy", sample.repeat(30), query, "--precise", "--fuzzy"],
  ["recall", sample.repeat(30), query, "--precise", "--fuzzy-recall"],
  ...[100, 1024].map((size) => [
    String(size),
    size,
    query,
    "--precise",
    "--raw",
  ]),
];
const dir = mkdtempSync("target/phrase-cost-");
try {
  for (const [name, input, q, ...args] of jobs) {
    const file = dir + "/cost-" + name + ".txt";
    const hash = createHash("sha256");
    if (typeof input === "number") {
      const chunk = Buffer.alloc(1024 * 1024, "x".repeat(127) + "\n");
      chunk.write(sample);
      for (let i = 0; i < input; i++) {
        writeFileSync(file, chunk, { flag: i ? "a" : "w" });
        hash.update(chunk);
      }
    } else {
      writeFileSync(file, input);
      hash.update(input);
    }
    const data = [[], []];
    for (let i = 0; i < 6; i++)
      for (const v of [i % 2, 1 - (i % 2)]) {
        const before = performance.now();
        const run = spawnSync(
          "/usr/bin/time",
          ["-l", variants[v], "--count", ...args, q, file],
          { encoding: "utf8" },
        );
        const ms = performance.now() - before;
        if (![0, 1].includes(run.status)) throw run.error ?? Error(run.stderr);
        if (i)
          data[v].push([
            +ms.toFixed(2),
            Number(run.stderr.match(/(\d+)\s+maximum resident/)[1]),
            run.stdout.trim(),
          ]);
      }
    console.log(
      JSON.stringify({
        name,
        bytes: statSync(file).size,
        hash: hash.digest("hex"),
        data,
      }),
    );
  }
} finally {
  rmSync(dir, { recursive: true });
}
