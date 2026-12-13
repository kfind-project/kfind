import assert from "node:assert/strict";
import { fork } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readdir, rmdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Worker, isMainThread, parentPort } from "node:worker_threads";
import { streamSource } from "../../../packages/kfind/bin/literal.js";

if (parentPort || process.send) {
  async function* input() {
    yield Buffer.alloc(65536, 65);
    yield Buffer.alloc(65536, 66);
    // The next pull starts after the second ASCII chunk reaches disk.
    if (isMainThread) process.send("stored");
    else parentPort.postMessage("stored");
    await once(parentPort ?? process, "message");
  }
  await streamSource(
    input(),
    "auto",
    () => assert.fail("encoding not selected"),
    () => assert.fail("binary"),
  );
} else {
  assert.notEqual(process.platform, "win32", "POSIX descriptor lifetime");
  const dir = await mkdtemp(join(tmpdir(), "kfind-interrupt-"));
  const env = { ...process.env, TMPDIR: dir };
  const worker = new Worker(new URL(import.meta.url), { env, stdin: true });
  try {
    assert.deepEqual(await once(worker, "message"), ["stored"]);
    assert.deepEqual(await readdir(dir), []);
  } finally {
    assert.equal(await worker.terminate(), 1);
  }
  const child = fork(new URL(import.meta.url), [], { env, silent: true });
  const closed = once(child, "close");
  try {
    assert.deepEqual((await once(child, "message"))[0], "stored");
    assert.deepEqual(await readdir(dir), []);
  } finally {
    child.kill("SIGINT");
    assert.deepEqual(await closed, [null, "SIGINT"]);
    await rmdir(dir);
  }
}
