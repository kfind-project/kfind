import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { on } from "node:events";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import {
  isMainThread,
  parentPort,
  Worker,
  workerData,
} from "node:worker_threads";

// Capture output rather than writing it to a terminal. The acknowledgement
// still travels through the production Atomics protocol.
if (isMainThread) {
  const [pkg, scope = "raw", repetitions = "5"] = process.argv.slice(2);
  for (let run = 0; run <= Number(repetitions); run++) {
    const signal = new SharedArrayBuffer(4);
    const state = new Int32Array(signal);
    const worker = new Worker(new URL(import.meta.url), {
      workerData: {
        pkg: resolve(pkg),
        scope,
        signal,
        highWaterMark: process.stdout.writableHighWaterMark,
      },
    });
    const hash = createHash("sha256");
    let batches = 0,
      maxBytes = 0;
    for await (const message of on(worker, "message", { close: ["exit"] })) {
      const [event] = message;
      if (event.kind === "write") {
        batches++;
        maxBytes = Math.max(maxBytes, Buffer.byteLength(event.data));
        hash.update(event.data);
        Atomics.store(state, 0, 0);
        Atomics.notify(state, 0);
      } else {
        console.log(
          JSON.stringify({
            run,
            scope,
            ...event,
            batches,
            maxBytes,
            sha256: hash.digest("hex"),
          }),
        );
      }
    }
  }
} else {
  const { pkg, scope } = workerData;
  const load = (name) => import(pathToFileURL(resolve(pkg, name)));
  const { workerOutput } = await load("bin/worker-output.js");
  const { streamSession } = await load("bin/literal.js");
  const { createKfind } = await load("node.js");
  const output = workerOutput(parentPort, workerData);
  const engine = await createKfind();
  const matcher = await engine.compile("v:걷다");
  const session = matcher.session(256 * 1024 * 1024, { scope, details: true });
  const line =
    scope === "raw" ? "🙂 길을 걸었다.\r\n" : "🙂 길을 **걸었다**.\n\n";
  const source = Buffer.from(
    line.repeat(Math.floor(2 ** 20 / Buffer.byteLength(line))),
  );
  function* chunks() {
    for (let at = 0; at < source.length; at += 65536)
      yield source.subarray(at, at + 65536);
  }
  let calls = 0,
    pushes = 0,
    jsonMs = 0,
    outputMs = 0,
    pushMs = 0;
  const start = performance.now();
  await streamSession(
    chunks(),
    "auto",
    session,
    (text, inputEncoding, eof = false) => {
      const begin = performance.now();
      pushes++;
      function emit(match, surface, line, column) {
        calls++;
        const before = performance.now();
        const record = JSON.stringify({
          path: "input.md",
          line,
          column,
          surface,
          inputEncoding,
          offsetUnit: "utf16-code-units",
          ...match,
        });
        const after = performance.now();
        jsonMs += after - before;
        output.emit(record + "\n");
        outputMs += performance.now() - after;
      }
      const progress = session.pushOutput
        ? session.pushOutput(text, eof, emit, true)
        : session.push(text, eof, emit);
      if (eof) assert.equal(progress.verification, "complete");
      const flush = performance.now();
      output.flush();
      outputMs += performance.now() - flush;
      pushMs += performance.now() - begin;
    },
    () => assert.fail("binary input"),
  );
  const totalMs = performance.now() - start;
  parentPort.postMessage({
    pushes,
    calls,
    totalMs,
    decodeMs: totalMs - pushMs,
    sessionMs: pushMs - jsonMs - outputMs,
    jsonMs,
    outputMs,
  });
  session.free();
  matcher.free();
  engine.free();
}
