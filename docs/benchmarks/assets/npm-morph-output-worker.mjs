import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";

const [reference, candidate, runsText = "5", ...selected] =
  process.argv.slice(2);
const runs = Number(runsText);
const root = mkdtempSync(join(tmpdir(), "kfind-morph-output-"));
const MiB = 2 ** 20;
const makeText = (line) =>
  line.repeat(Math.floor(MiB / Buffer.byteLength(line)));
const corpus = {
  plain: makeText("🙂 길을 걸었다.\r\n"),
  markdown: makeText("🙂 길을 **걸었다**.\n\n"),
  comments: makeText("// 길을 **걸었다**.\n\n"),
  sparse: makeText("🙂 입력을 읽었다.\n") + "길을 걸었다.\n",
  absent: makeText("🙂 입력을 읽었다.\n"),
  small: "길을 걸었다.\n",
};
function inputPath(kind) {
  return join(root, kind === "comments" ? "comments.js" : kind + ".md");
}
for (const [kind, text] of Object.entries(corpus)) {
  writeFileSync(inputPath(kind), text);
}
writeFileSync(
  join(root, "utf16.md"),
  Buffer.from("\uFEFF🙂 길을 **걸었다**.\r\n", "utf16le"),
);

const workouts = [
  {
    name: "comments-json",
    type: "comments",
    options: ["--comments", "--json"],
  },
  {
    name: "mixed-json",
    type: "plain",
    options: ["--raw", "--json", "--precise", "--fuzzy"],
    query: "(n:길 | n:산) v:걷다",
  },
  { name: "dense-raw-file", type: "plain", options: ["--raw", "--json"] },
  { name: "dense-auto-file", type: "markdown", options: ["--json"] },
  {
    name: "dense-text-stdin",
    type: "markdown",
    stdin: true,
    options: ["--text", "--json"],
  },
  { name: "dense-text-records", type: "markdown", options: ["--text"] },
  { name: "sparse-file", type: "sparse", options: ["--raw", "--json"] },
  {
    name: "absent-stdin",
    type: "absent",
    stdin: true,
    options: ["--raw", "--json"],
  },
  {
    name: "small-exact-file",
    type: "small",
    options: ["--exact", "--raw", "--json"],
  },
  {
    name: "small-exact-stdin",
    type: "small",
    stdin: true,
    options: ["--exact", "--raw", "--json"],
  },
  {
    name: "utf16le-stdin",
    type: "utf16",
    stdin: true,
    options: ["--text", "--json"],
  },
  {
    name: "slow-consumer",
    type: "plain",
    options: ["--raw", "--json"],
    delay: 200,
  },
  {
    name: "pipe-cancel",
    type: "plain",
    options: ["--raw", "--json"],
    cancel: true,
  },
  {
    name: "grouped-advanced",
    type: "small",
    options: ["--raw", "--json", "--fuzzy", "--precise"],
    query: "(n:길 | n:산) v:걷다",
  },
];

async function probe(cli, workout) {
  const file = inputPath(workout.type);
  const args = [
    ...workout.options,
    workout.query ?? "v:걷다",
    workout.stdin ? "-" : file,
  ];
  const start = performance.now();
  const child = spawn(
    "/usr/bin/time",
    ["-lp", process.execPath, cli, ...args],
    {
      stdio: [workout.stdin ? "pipe" : "ignore", "pipe", "pipe"],
    },
  );
  const hash = createHash("sha256");
  let first;
  let bytes = 0;
  let stderr = "";
  child.stderr.setEncoding("utf8").on("data", (data) => {
    stderr += data;
  });
  child.stdout.on("data", (chunk) => {
    if (first === undefined) {
      first = performance.now() - start;
      if (workout.cancel) child.stdout.destroy();
      if (workout.delay) {
        child.stdout.pause();
        setTimeout(() => child.stdout.resume(), workout.delay);
      }
    }
    bytes += chunk.length;
    hash.update(chunk);
  });
  if (workout.stdin) {
    child.stdin.on("error", (error) => {
      if (error.code !== "EPIPE") throw error;
    });
    child.stdin.end(readFileSync(file));
  }
  const [code, signal] = await once(child, "close");
  assert.equal(signal, null, stderr);
  if (workout.type === "comments") assert.ok(bytes > 0, stderr);
  const rss = /^(\s*\d+)\s+maximum resident set size$/m.exec(stderr);
  assert.ok(rss, stderr);
  const user = /^user\s+([\d.]+)/m.exec(stderr);
  const system = /^sys\s+([\d.]+)/m.exec(stderr);
  assert.ok(user && system, stderr);
  const diagnostics = stderr
    .split(/\n/)
    .filter((line) => line.startsWith("kfind:"));
  return {
    code,
    diagnostics,
    bytes,
    sha256: hash.digest("hex"),
    userSeconds: Number(user[1]),
    systemSeconds: Number(system[1]),
    firstMs: first ?? null,
    wallMs: performance.now() - start,
    rss: Number(rss[1]),
  };
}

try {
  for (const workload of workouts.filter(
    (workload) => selected.length === 0 || selected.includes(workload.name),
  )) {
    for (let run = 0; run <= runs; run++) {
      const measured = {};
      for (const variant of run % 2
        ? ["candidate", "reference"]
        : ["reference", "candidate"]) {
        measured[variant] = await probe(
          variant === "reference" ? reference : candidate,
          workload,
        );
      }
      const same = ({ code, diagnostics, bytes, sha256 }) =>
        workload.cancel
          ? { code, diagnostics }
          : { code, diagnostics, bytes, sha256 };
      assert.deepEqual(
        same(measured.candidate),
        same(measured.reference),
        workload.name,
      );
      console.log(
        JSON.stringify({ workload: workload.name, run, ...measured }),
      );
    }
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
