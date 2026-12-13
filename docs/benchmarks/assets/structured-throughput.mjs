import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, createReadStream, openSync, closeSync, statSync } from "node:fs";
import { resolve } from "node:path";

const [baseline, candidate, resources, ...inputs] = process.argv.slice(2);
assert(baseline && candidate && resources && inputs.length,
  "usage: node structured-throughput.mjs BASELINE CANDIDATE RESOURCE_DIR INPUT...");

const env = { ...process.env, KFIND_DATA_DIR: resolve(resources) };
const builds = baseline === candidate ? [baseline] : [baseline, candidate];
const defaultModes = ["raw", "auto", "text"];
const supportedModes = [...defaultModes, "comments"];
const modes = process.env.KFIND_BENCH_MODES?.split(",") ?? defaultModes;
assert(modes.length > 0 && new Set(modes).size === modes.length &&
  modes.every((mode) => supportedModes.includes(mode)));
const query = process.env.KFIND_BENCH_QUERY ?? "걷다";
const transport = process.env.KFIND_BENCH_TRANSPORT ?? "file";
assert(["file", "stdin", "both"].includes(transport));
const transports = transport === "both" ? ["file", "stdin"] : [transport];
const countRounds = process.env.KFIND_BENCH_DETAILS_ONLY ? 0 : 6;

function invocation(binary, mode, transport, input, output) {
  const args = ["--threads", "1", output, "--no-pager", "--no-ignore"];
  if (mode !== "auto") args.push(`--${mode}`);
  const fd = transport === "stdin" ? openSync(input, "r") : undefined;
  return { args: ["-lp", resolve(binary), ...args, "--", query, fd === undefined ? input : "-"], fd };
}

function resultMetadata(stderr) {
  const rss = Number(stderr.match(/(\d+)\s+maximum resident set size/)?.[1]);
  assert(Number.isFinite(rss), stderr);
  const userSeconds = Number(stderr.match(/^user ([\d.]+)$/m)?.[1]);
  const systemSeconds = Number(stderr.match(/^sys ([\d.]+)$/m)?.[1]);
  assert(Number.isFinite(userSeconds) && Number.isFinite(systemSeconds), stderr);
  const diagnostics = stderr.split("\n").filter((line) => line.startsWith("kfind:"));
  return { rss, userSeconds, systemSeconds, diagnostics };
}

function count(binary, mode, transport, input) {
  const { args, fd } = invocation(binary, mode, transport, input, "--count");
  try {
    const start = performance.now();
    const result = spawnSync("/usr/bin/time", args, {
      env,
      stdio: [fd ?? "ignore", "pipe", "pipe"],
      encoding: "utf8",
    });
    const ms = performance.now() - start;
    assert.ifError(result.error);
    assert([0, 1].includes(result.status), `${mode} ${transport} ${input}\n${result.stderr}`);
    return { ms, ...resultMetadata(result.stderr), count: Number(result.stdout.trim()), status: result.status };
  } finally {
    if (fd !== undefined) closeSync(fd);
  }
}

async function details(binary, mode, transport, input) {
  const { args, fd } = invocation(binary, mode, transport, input, "--json");
  const start = performance.now();
  const process = spawn("/usr/bin/time", args, { env, stdio: [fd ?? "ignore", "pipe", "pipe"] });
  if (fd !== undefined) closeSync(fd);
  const completion = new Promise((resolve, reject) => {
    process.once("error", reject);
    process.once("close", resolve);
  });
  let stderr = "";
  process.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
  const hash = createHash("sha256");
  const core = new Set();
  let rows = 0;
  let firstMs = null;
  let tail = "";
  for await (const chunk of process.stdout.setEncoding("utf8")) {
    const lines = (tail + chunk).split("\n");
    tail = lines.pop();
    for (const line of lines) {
      firstMs ??= performance.now() - start;
      const row = JSON.parse(line);
      delete row.path;
      if (rows++) hash.update("\n");
      hash.update(JSON.stringify(row));
      for (const { core: span } of row.spans) {
        core.add(`${row.absolute_byte_offset + span.start}:${row.absolute_byte_offset + span.end}`);
      }
    }
  }
  assert.equal(tail, "", "JSON Lines output ends with LF");
  const status = await completion;
  assert([0, 1].includes(status), `${mode} ${transport} ${input}\n${stderr}`);
  const { rss, userSeconds, systemSeconds, diagnostics } = resultMetadata(stderr);
  return { rows, cores: core.size, sha256: hash.digest("hex"), diagnostics, status,
    timing: { firstMs, ms: performance.now() - start, rss, userSeconds, systemSeconds } };
}

for (const input of inputs) {
  const hash = createHash("sha256");
  for await (const block of createReadStream(input)) hash.update(block);
  const cases = modes.flatMap((mode) => transports.flatMap((transport) => builds.map((binary) => ({ mode, transport, binary, samples: [] }))));
  for (let round = 0; round < countRounds; round++) {
    const ordered = round % 2 ? cases.toReversed() : cases;
    for (const entry of ordered) {
      const { mode, transport, binary, samples } = entry;
      const sample = count(binary, mode, transport, input);
      if (round) samples.push(sample);
    }
  }
  for (const entry of cases) {
    const { mode, transport, binary } = entry;
    const { timing, ...detail } = await details(binary, mode, transport, input);
    entry.detail = detail;
    entry.jsonTiming = timing;
    for (const { count, status, diagnostics } of entry.samples) {
      assert.equal(count, detail.rows);
      assert.equal(status, detail.status);
      assert.deepEqual(diagnostics, detail.diagnostics);
    }
    assert.deepEqual(entry.detail, cases.find((item) => item.mode === mode).detail);
  }
  const summary = JSON.stringify({ input, bytes: statSync(input).size, sha256: hash.digest("hex"), query, cases });
  if (process.env.KFIND_BENCH_OUTPUT) appendFileSync(process.env.KFIND_BENCH_OUTPUT, `${summary}\n`);
  console.log(summary);
}
