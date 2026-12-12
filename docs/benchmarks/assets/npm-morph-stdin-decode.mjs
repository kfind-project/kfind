import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, mkdtempSync, openSync, rmSync, writeSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";

const [
  baseline,
  candidate,
  mibArg = "1024",
  repeatArg = "0",
  encoding = "utf-16le",
  transportArg = "both",
] = process.argv.slice(2);
const mib = Number(mibArg);
const repeats = Number(repeatArg);
const directory = mkdtempSync(
  join(tmpdir(), "kfind-nonliteral-input-ceiling-"),
);
const size = 1024 * 1024;
const repeated = Buffer.alloc(size);
const coder = encoding === "utf-16le" ? "utf16le" : "utf8";
const line = Buffer.from("오늘 일정이 있습니다.\n", coder);
repeated.fill(Buffer.from(" ", coder));
const leading = Buffer.from("그는 길을 걸었다.\n", coder);
leading.copy(repeated);
for (
  let offset = leading.length;
  offset + line.length <= size;
  offset += line.length
) {
  line.copy(repeated, offset);
}

async function observe(cli, input, transport) {
  const fd = transport === "stdin" ? openSync(input, "r") : undefined;
  const started = performance.now();
  const args = [
    process.execPath,
    cli,
    "--raw",
    "--json",
    "--encoding",
    encoding,
    "v:걷다",
  ];
  if (fd === undefined) args.push(input);
  const child = spawn("/usr/bin/time", ["-l", ...args], {
    stdio: [fd ?? "ignore", "pipe", "pipe"],
  });
  if (fd !== undefined) closeSync(fd);
  let firstMs = null;
  const stdout = createHash("sha256");
  let stderr = "";
  child.stdout.on("data", (chunk) => {
    firstMs ??= performance.now() - started;
    stdout.update(chunk);
  });
  child.stderr.setEncoding("utf8").on("data", (chunk) => {
    stderr += chunk;
  });
  return new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("close", (status) =>
      resolve({
        status,
        firstMs,
        ms: performance.now() - started,
        rss: Number(stderr.match(/(\d+)\s+maximum resident set size/)?.[1]),
        diagnostic:
          stderr.split("\n").find((line) => line.startsWith("kfind:")) ?? "",
        stdout: stdout.digest("hex"),
      }),
    );
  });
}

try {
  const input = join(directory, "input.txt");
  const fd = openSync(input, "w");
  const hash = createHash("sha256");
  try {
    for (let index = 0; index < mib; index++) {
      writeSync(fd, repeated);
      hash.update(repeated);
    }
  } finally {
    closeSync(fd);
  }
  console.log(
    JSON.stringify({
      inputBytes: mib * size,
      encoding,
      hash: hash.digest("hex"),
      node: process.version,
      arch: process.arch,
    }),
  );
  for (const transport of transportArg === "both"
    ? ["file", "stdin"]
    : [transportArg]) {
    for (let run = repeats === 0 ? 1 : 0; run <= Math.max(1, repeats); run++) {
      const entries = Object.entries({ baseline, candidate });
      for (const [label, cli] of run % 2 === 0 ? entries : entries.reverse()) {
        console.log(
          JSON.stringify({
            transport,
            label,
            run,
            ...(await observe(cli, input, transport)),
          }),
        );
      }
    }
  }
} finally {
  rmSync(directory, { recursive: true, force: true });
}
