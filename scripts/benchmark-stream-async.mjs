import assert from "node:assert/strict";
import { open, unlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { randomUUID } from "node:crypto";
import { pathToFileURL } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
const [, , entry, mode, workload] = process.argv;
const { compileAsync } = await import(pathToFileURL(entry));
const matcher = await compileAsync("API", { mode: "literal" });
const dense = workload === "dense";
const chunk = dense
  ? "API\n".repeat(10000)
  : "API\n" + (".".repeat(1023) + "\n").repeat(255) + ".".repeat(1019) + "\n";
const count = dense ? 100 : workload === "1GiB" ? 4096 : 400;
let first,
  seen = 0;
let file;
async function* source() {
  if (file) {
    yield* file.createReadStream({
      start: 0,
      autoClose: false,
      encoding: mode === "bytes" ? undefined : "utf8",
      highWaterMark: chunk.length,
    });
    return;
  }
  const part = mode === "bytes" ? Buffer.from(chunk) : chunk;
  for (let i = 0; i < count; i++) yield part;
}
async function emit(hit) {
  first ??= performance.now();
  assert.equal(hit.start, seen * (dense ? 4 : chunk.length));
  assert.equal(hit.end, hit.start + 3);
  seen++;
  if (dense && seen % 4096 === 0) await delay(1);
}
try {
  if (process.argv[5] === "file") {
    const path = join(tmpdir(), "kfind-bench-" + randomUUID());
    file = await open(path, "wx+", 0o600);
    await unlink(path);
    const data = Buffer.from(chunk);
    for (let i = 0; i < count; i++) await file.writeFile(data);
  }
  const begin = performance.now();
  const report =
    mode === "stream" || mode === "bytes"
      ? await matcher[
          mode === "bytes" ? "visitByteStreamAsync" : "visitStreamAsync"
        ](source(), emit, { scope: "raw" }, { workspaceBytes: 1 << 20 })
      : await matcher.visitMatchesAsync(chunk.repeat(count), emit, {
          scope: "raw",
        });
  const elapsed = performance.now() - begin;
  assert.equal(report.progress.verification, "complete");
  assert.equal(report.progress.enumeration, "complete");
  assert.equal(seen, dense ? 1000000 : count);
  assert.equal(report.consumed, seen);
  if (mode === "stream" || mode === "bytes")
    assert.equal(report.inputExhausted, true);
  console.log(
    mode,
    workload,
    (first - begin).toFixed(2),
    elapsed.toFixed(2),
    process.resourceUsage().maxRSS,
    report.maxBatchSize,
    report.maxBatchBytes,
  );
} finally {
  matcher.free();
  await file?.close();
}
