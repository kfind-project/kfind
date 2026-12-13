import { once } from "node:events";
import process from "node:process";
import { Worker } from "node:worker_threads";

const ready = 0;
const pending = 1;
const cancelled = 2;

export function workerOutput(port, { signal, highWaterMark, stdinIsTTY }) {
  const state = new Int32Array(signal);
  let batch = [];
  let batchBytes = 0;
  let emitted = false;

  function send(stream, data) {
    if (Atomics.compareExchange(state, 0, ready, pending) === ready) {
      port.postMessage({ kind: "write", stream, data });
      Atomics.wait(state, 0, pending);
      if (Atomics.load(state, 0) === ready) return;
    }
    throw new Error("kfind output cancelled");
  }

  function flush() {
    if (batch.length) {
      const data = batch.join("");
      batch = [];
      batchBytes = 0;
      send("stdout", data);
    }
  }

  return {
    stdinIsTTY,
    startStdin() {
      port.postMessage({ kind: "stdin" });
    },
    emit(record) {
      const size = Buffer.byteLength(record);
      if (batchBytes + size > highWaterMark) flush();
      batch.push(record);
      batchBytes += size;
      if (!emitted || batchBytes >= highWaterMark) flush();
      emitted = true;
    },
    flush,
    diagnose(data) {
      flush();
      send("stderr", data);
    },
  };
}

export async function runOutputWorker(url, command, stdoutError) {
  const state = new Int32Array(new SharedArrayBuffer(4));
  const worker = new Worker(url, {
    stdin: true,
    workerData: {
      command,
      signal: state.buffer,
      highWaterMark: process.stdout.writableHighWaterMark,
      stdinIsTTY: process.stdin.isTTY === true,
    },
  });
  let readingStdin = false;
  let stdinError;
  try {
    return await new Promise((resolve, reject) => {
      stdinError = reject;
      process.stdout.once("error", reject);
      worker.once("error", reject);
      worker.once("exit", (code) => reject(new Error(`kfind worker exited (${code})`)));
      worker.stdin.once("error", reject);
      worker.on("message", async (message) => {
        try {
          if (message.kind === "result" || message.kind === "usage-error") {
            resolve(message);
          } else if (message.kind === "stdin") {
            readingStdin = true;
            process.stdin.once("error", stdinError);
            process.stdin.pipe(worker.stdin);
          } else if (message.kind === "write") {
            const stream = message.stream === "stderr" ? process.stderr : process.stdout;
            const error = message.stream === "stdout" ? stdoutError() : undefined;
            if (error) throw error;
            if (!stream.write(message.data)) await once(stream, "drain");
            Atomics.compareExchange(state, 0, pending, ready);
            Atomics.notify(state, 0);
          }
        } catch (error) {
          reject(error);
        }
      });
    });
  } finally {
    process.stdout.removeListener("error", stdinError);
    Atomics.store(state, 0, cancelled);
    Atomics.notify(state, 0);
    if (readingStdin) {
      process.stdin.removeListener("error", stdinError);
      process.stdin.unpipe(worker.stdin);
      process.stdin.pause();
    }
    await worker.terminate();
  }
}
