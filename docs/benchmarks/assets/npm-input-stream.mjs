import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, openSync, writeSync } from "node:fs";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { performance } from "node:perf_hooks";

const [baseline, candidate, repetitions = "5", ...sizes] =
  process.argv.slice(2);
if (!baseline || !candidate || sizes.length === 0) {
  throw new Error(
    "node npm-input-stream.mjs BASELINE CANDIDATE REPETITIONS MIB [MIB ...]",
  );
}
const mib = 1024 * 1024;
const workload = process.env.KFIND_NPM_INPUT_WORKLOAD ?? "sparse";
const memoryProbe = `
const memories = [];
WebAssembly.Instance = new Proxy(WebAssembly.Instance, {
  construct(target, args) {
    const instance = Reflect.construct(target, args);
    if (instance.exports.memory instanceof WebAssembly.Memory) memories.push(instance.exports.memory);
    return instance;
  },
});
process.on("exit", () => {
  global.gc();
  const { heapUsed, arrayBuffers } = process.memoryUsage();
  const wasm = memories.reduce((bytes, memory) => bytes + memory.buffer.byteLength, 0);
  process.stderr.write("kfind-bench " + JSON.stringify({ heapUsed, arrayBuffers, wasm }) + "\\n");
});
`;
const directory = await mkdtemp(join(tmpdir(), "kfind-npm-input-"));

function fixture(file, size, encoding) {
  const utf16 = encoding === "utf-16le";
  const coder = utf16 ? "utf16le" : "utf8";
  const raw =
    workload === "long-line" ? "🙂 길을 걸어 갔다. " : "🙂 길을 걸어 갔다.\n";
  const input = Buffer.from(
    workload === "missing" ? "🙂 길을 달려 갔다.\n" : raw,
    coder,
  );
  const filler = Buffer.alloc(mib, 0x20);
  const line = Buffer.from(
    workload === "dense" ? raw : "오늘 일정이 있습니다.\n",
    coder,
  );
  if (utf16) filler.fill(Buffer.from(" ", "utf16le"));
  input.copy(filler, 0);
  if (workload !== "long-line") {
    for (
      let at = input.length;
      at + line.length <= filler.length;
      at += line.length
    ) {
      line.copy(filler, at);
    }
  }
  if (new TextDecoder(encoding, { fatal: true }).decode(filler).length === 0) {
    throw new Error("empty input block");
  }
  const hash = createHash("sha256");
  const fd = openSync(file, "w");
  try {
    for (let index = 0; index < size; index += 1) {
      writeSync(fd, filler);
      hash.update(filler);
    }
  } finally {
    closeSync(fd);
  }
  return hash.digest("hex");
}

function sample(cli, file, encoding, inputMode) {
  return new Promise((resolveSample, reject) => {
    const fd = inputMode === "stdin" ? openSync(file, "r") : undefined;
    const start = performance.now();
    const args = [
      process.execPath,
      "--expose-gc",
      "--import",
      `data:text/javascript,${encodeURIComponent(memoryProbe)}`,
      cli,
      "--encoding",
      encoding,
      "--raw",
      "--literal",
      "--json",
      "걸어",
    ];
    if (fd === undefined) args.push(basename(file));
    const child = spawn("/usr/bin/time", ["-l", ...args], {
      cwd: directory,
      stdio: [fd ?? "ignore", "pipe", "pipe"],
    });
    if (fd !== undefined) closeSync(fd);
    const hash = createHash("sha256");
    let first = null;
    let records = 0;
    let diagnostic = "";
    child.stdout.on("data", (chunk) => {
      first ??= performance.now() - start;
      hash.update(chunk);
      for (const byte of chunk) if (byte === 0x0a) records += 1;
    });
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (chunk) => {
      diagnostic += chunk;
    });
    child.on("error", reject);
    child.on("close", (status, signal) => {
      const elapsed = performance.now() - start;
      const peak = diagnostic.match(
        /^[ \t]*(\d+)[ \t]+maximum resident set size/m,
      );
      const memory = diagnostic.match(/^kfind-bench (.+)$/m);
      resolveSample({
        status,
        signal,
        first,
        elapsed,
        rss: peak ? Number(peak[1]) : null,
        memory: memory ? JSON.parse(memory[1]) : null,
        records,
        output: hash.digest("hex"),
        diagnostic: diagnostic
          .split("\n")
          .find((line) => line.startsWith("kfind:")),
      });
    });
  });
}

try {
  const clis = [resolve(baseline), resolve(candidate)];
  for (const size of sizes.map(Number)) {
    for (const encoding of ["utf-8", "utf-16le"]) {
      const file = join(directory, "input.txt");
      const sha256 = fixture(file, size, encoding);
      for (const inputMode of ["file", "stdin"]) {
        const samples = [[], []];
        for (let run = 0; run <= Number(repetitions); run += 1) {
          for (const index of run % 2 === 0 ? [0, 1] : [1, 0]) {
            const result = await sample(clis[index], file, encoding, inputMode);
            if (run > 0) samples[index].push(result);
          }
        }
        console.log(
          JSON.stringify({
            workload,
            size,
            encoding,
            inputMode,
            sha256,
            samples,
          }),
        );
      }
      await rm(file);
    }
  }
} finally {
  await rm(directory, { recursive: true, force: true });
}
