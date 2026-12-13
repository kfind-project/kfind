import assert from "node:assert/strict";
import { fork, spawnSync } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readdir, rmdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Worker, isMainThread, parentPort } from "node:worker_threads";
import { streamSource } from "../../../packages/kfind/bin/literal.js";

const windows = process.platform === "win32";
const sample = [Buffer.alloc(65536, 65), Buffer.alloc(65536, 66)];
if (process.argv[2] === "finish") {
  const input = [...sample, Buffer.from("끝")];
  const received = [];
  await streamSource(input, "auto", (text) => received.push(text), assert.fail);
  assert.equal(received.join(""), Buffer.concat(input).toString());
  const cancelled = new Error("consumer cancelled");
  await assert.rejects(
    streamSource(
      input,
      "auto",
      () => {
        throw cancelled;
      },
      assert.fail,
    ),
    (error) => error === cancelled,
  );
  await assert.rejects(
    streamSource(
      [...sample, Buffer.from([255])],
      "auto",
      assert.fail,
      assert.fail,
    ),
    /인코딩/,
  );
} else if (parentPort || process.send) {
  async function* input() {
    yield* sample;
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
  const dir = await mkdtemp(join(tmpdir(), "kfind-interrupt-"));
  const env = { ...process.env, TMPDIR: dir, TMP: dir, TEMP: dir };
  const normal = spawnSync(
    process.execPath,
    [fileURLToPath(import.meta.url), "finish"],
    { env, encoding: "utf8" },
  );
  assert.equal(normal.status, 0, normal.stderr);
  assert.deepEqual(await readdir(dir), []);
  const worker = new Worker(new URL(import.meta.url), { env, stdin: true });
  try {
    assert.deepEqual(await once(worker, "message"), ["stored"]);
    if (!windows) assert.deepEqual(await readdir(dir), []);
  } finally {
    assert.equal(await worker.terminate(), 1);
  }
  assert.deepEqual(await readdir(dir), []);
  const child = fork(new URL(import.meta.url), [], { env, silent: true });
  const closed = once(child, "close");
  try {
    assert.deepEqual((await once(child, "message"))[0], "stored");
    if (!windows) assert.deepEqual(await readdir(dir), []);
  } finally {
    const signal = windows ? "SIGKILL" : "SIGINT";
    assert(child.kill(signal));
    const [code, reason] = await closed;
    assert(reason === signal || (windows && code !== null && code !== 0));
    assert.deepEqual(await readdir(dir), []);
    await rmdir(dir);
  }
}
