export async function prepareWorker(worker, query, options, signal) {
  let current,
    closed = false;
  function close(error) {
    if (closed) return;
    closed = true;
    current?.reject(error);
    worker.terminate();
  }
  function receive(message) {
    const pending = current;
    if (!pending || closed) return;
    if ("error" in message) {
      const ErrorType = message.range ? RangeError : Error;
      close(new ErrorType(message.error));
    } else if (message.batch) {
      pending.drain(message).catch(close);
    } else {
      pending.resolve(message.value);
    }
  }
  if (worker.on) {
    worker.on("message", receive);
    worker.on("error", close);
    worker.on("messageerror", close);
    worker.on("exit", (code) =>
      close(new Error("search worker exited: " + code)),
    );
  } else {
    worker.onmessage = ({ data }) => receive(data);
    worker.onerror = (event) => close(new Error(event.message));
    worker.onmessageerror = () => close(new Error("invalid worker message"));
  }

  async function run(request, signal, drain) {
    if (closed) throw new Error("search worker has been freed");
    if (current) throw new Error("search worker is busy");
    const abort = () => close(signal.reason);
    try {
      signal?.throwIfAborted();
      signal?.addEventListener("abort", abort, { once: true });
      return await new Promise((resolve, reject) => {
        current = { resolve, reject, drain };
        worker.postMessage(request);
      });
    } catch (error) {
      close(error);
      throw error;
    } finally {
      signal?.removeEventListener("abort", abort);
      current = undefined;
    }
  }

  await run({ kind: "compile", query, options }, signal);
  return {
    postgresPredicate(fields, bound, source) {
      return run({ kind: "predicate", fields, bound, source });
    },
    async visitMatchesAsync(text, emit, source, flow = {}) {
      const { batchSize = 256, batchBytes = 262144, signal } = flow;
      if (
        ![batchSize, batchBytes].every((n) => Number.isSafeInteger(n) && n > 0)
      )
        throw new RangeError("invalid batch limit");
      if (typeof emit !== "function") throw new TypeError("invalid visitor");
      const credit = new Int32Array(new SharedArrayBuffer(4));
      const stats = {
        consumed: 0,
        stopped: false,
        maxBatchSize: 0,
        maxBatchBytes: 0,
      };
      const progress = await run(
        { kind: "visit", text, source, credit, batchSize, batchBytes },
        signal,
        async ({ batch, bytes }) => {
          stats.maxBatchSize = Math.max(stats.maxBatchSize, batch.length);
          stats.maxBatchBytes = Math.max(stats.maxBatchBytes, bytes);
          for (const hit of batch) {
            const next = await emit(hit);
            if (closed) return;
            stats.consumed++;
            if (next === false) {
              stats.stopped = true;
              break;
            }
          }
          Atomics.store(credit, 0, stats.stopped ? 2 : 1);
          Atomics.notify(credit, 0);
        },
      );
      return { progress, ...stats };
    },
    free() {
      close(new Error("search worker has been freed"));
    },
  };
}
