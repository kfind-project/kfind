export async function prepareWorker(
  worker,
  query,
  options,
  signal,
  legacyDecoder,
  transport = "shared",
) {
  return connection(worker, undefined, legacyDecoder, transport).compile(
    query,
    options,
    signal,
  );
}

const releaseMatcher = Symbol("releaseMatcher");

function connection(worker, pool, legacyDecoder, transport) {
  // Each replacement has a new Worker and connection, including its own sequence.
  let sequence = 0;
  let current, closed;
  function close(error = new Error("search worker has been freed")) {
    if (closed) return closed;
    current?.reject(error);
    closed = Promise.resolve(worker.terminate()).then(() => pool?.remove(slot));
    return closed;
  }
  function receive(message) {
    const pending = current;
    if (!pending || closed) return;
    if (message.requestId !== undefined && message.requestId !== sequence)
      return;
    if ("error" in message) {
      const ErrorType = message.range ? RangeError : Error;
      close(new ErrorType(message.error));
    } else if (message.pull) {
      pending.pull().catch(close);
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

  async function send(request, signal, drain, pull) {
    if (closed) throw new Error("search worker has been freed");
    if (current) throw new Error("search worker is busy");
    const abort = () => close(signal.reason);
    try {
      signal?.throwIfAborted();
      signal?.addEventListener("abort", abort, { once: true });
      return await new Promise((resolve, reject) => {
        current = { resolve, reject, drain, pull };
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

  const slot = { close, compile };
  return slot;

  async function compile(query, options, signal) {
    let released;
    function release() {
      return (released ??=
        closed ||
        (!pool || current
          ? close()
          : send({ kind: "release" }).then(() => {
              if (closed) return closed;
              pool.release(slot);
            }, close)));
    }
    async function run(...args) {
      if (released) throw new Error("search matcher has been freed");
      return send(...args);
    }
    async function visit(input, emit, source, flow = {}, pull) {
      const { batchSize = 256, batchBytes = 262144, signal } = flow;
      if (
        ![batchSize, batchBytes].every((n) => Number.isSafeInteger(n) && n > 0)
      )
        throw new RangeError("invalid batch limit");
      if (typeof emit !== "function") throw new TypeError("invalid visitor");
      if (transport === "message" && pull)
        throw new TypeError("streaming requires shared transport");
      const credit =
        transport === "shared"
          ? new Int32Array(new SharedArrayBuffer(4))
          : undefined;
      if (current) throw new Error("search worker is busy");
      const requestId = ++sequence;
      const stats = {
        consumed: 0,
        stopped: false,
        maxBatchSize: 0,
        maxBatchBytes: 0,
      };
      const progress = await run(
        {
          kind: "visit",
          ...input,
          source,
          credit,
          batchSize,
          batchBytes,
          requestId,
        },
        signal,
        async ({ batch, batchId, bytes }) => {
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
          if (!credit) {
            worker.postMessage({
              kind: "ack",
              batchId,
              requestId,
              stopped: stats.stopped,
            });
            return;
          }
          Atomics.store(credit, 0, stats.stopped ? 2 : 1);
          Atomics.notify(credit, 0);
        },
        pull,
      );
      return { progress, ...stats };
    }

    await run(
      { kind: "compile", query, options, pooled: !!pool, transport },
      signal,
    );
    const matcher = {
      transport,
      mysqlPredicate(fields, bound, source) {
        return run({ kind: "mysql", fields, bound, source });
      },
      mongoFilter(fields, source) {
        return run({ kind: "mongo", fields, source });
      },
      postgresPredicate(fields, bound, source) {
        return run({ kind: "predicate", fields, bound, source });
      },
      visitOccurrencesAsync(text, emit, source, flow) {
        return visit({ text, occurrences: true }, emit, source, flow);
      },
      visitMatchesAsync(text, emit, source, flow) {
        return visit({ text }, emit, source, flow);
      },
      async visitByteStreamAsync(chunks, emit, source, flow) {
        const { decodeBytes } = await import("./byte-stream.js");
        return matcher.visitStreamAsync(
          decodeBytes(chunks, flow, legacyDecoder),
          emit,
          source,
          flow,
        );
      },
      async visitStreamAsync(chunks, emit, source, flow) {
        const { workspaceBytes, signal } = flow;
        if (
          flow.replayBytes !== undefined &&
          (!Number.isSafeInteger(flow.replayBytes) || flow.replayBytes < 0)
        )
          throw new RangeError("invalid replayBytes");
        if (
          !Number.isSafeInteger(workspaceBytes) ||
          workspaceBytes <= 0 ||
          workspaceBytes > 0xffffffff
        )
          throw new RangeError("invalid workspaceBytes");
        signal?.throwIfAborted();
        let iterator,
          inputExhausted = false;
        async function pull() {
          iterator ??= chunks[Symbol.asyncIterator]();
          const { done, value } = await iterator.next();
          if (closed) return;
          inputExhausted = !!done;
          const text = done ? "" : value;
          if (typeof text !== "string" || !text.isWellFormed())
            throw new TypeError("expected Unicode text chunks");
          if (text.length > workspaceBytes || utf8Length(text) > workspaceBytes)
            throw new RangeError("chunk exceeds workspaceBytes");
          worker.postMessage({ kind: "chunk", text, eof: inputExhausted });
        }
        try {
          const report = await visit(
            { kind: "stream", workspaceBytes, replayBytes: flow.replayBytes },
            emit,
            source,
            flow,
            pull,
          );
          return { ...report, inputExhausted };
        } finally {
          if (!inputExhausted && iterator?.return) {
            const cleanup = iterator.return();
            if (!closed) await cleanup;
            else Promise.resolve(cleanup).catch(() => {});
          }
        }
      },
      async visitBatchAsync(texts, emit, source, flow) {
        const { inputCount, inputBytes, signal } = flow;
        signal?.throwIfAborted();
        if (typeof emit !== "function" || !Array.isArray(texts))
          throw new TypeError("invalid input batch");
        if (
          ![inputCount, inputBytes].every(
            (n) => Number.isSafeInteger(n) && n > 0,
          ) ||
          texts.length > inputCount
        )
          throw new RangeError("invalid input batch limit");
        const snapshot = [];
        let remaining = inputBytes;
        for (const text of texts) {
          if (typeof text !== "string")
            throw new TypeError("invalid input text");
          if (snapshot.length === inputCount || text.length > remaining)
            throw new RangeError("input exceeds batch limit");
          remaining -= utf8Length(text);
          if (remaining < 0) throw new RangeError("input exceeds batch limit");
          snapshot.push(text);
        }
        return visit(
          { texts: snapshot },
          ([index, hit]) => emit(index, hit),
          source,
          flow,
        );
      },
      [releaseMatcher]: release,
      free() {
        release();
      },
    };
    return matcher;
  }
}

export function workerPool(
  create,
  { workers, maxPendingRequests, maxPendingBytes },
  legacyDecoder,
  transport = "shared",
) {
  if (
    ![workers, maxPendingRequests, maxPendingBytes].every(
      (n) => Number.isSafeInteger(n) && n >= 0,
    ) ||
    !workers
  )
    throw new RangeError("invalid worker pool limits");
  const slots = new Set(),
    idle = new Set(),
    queue = new Set();
  let bytes = 0,
    closing;
  const freed = new Error("search engine has been freed");
  function dequeue(job) {
    queue.delete(job);
    bytes -= job.size;
    job.signal?.removeEventListener("abort", job.abort);
  }
  const pool = {
    remove(slot) {
      slots.delete(slot);
      idle.delete(slot);
      schedule();
    },
    release(slot) {
      idle.add(slot);
      schedule();
    },
  };
  function schedule() {
    while (!closing && queue.size && (idle.size || slots.size < workers)) {
      const job = queue.values().next().value;
      dequeue(job);
      let slot = idle.values().next().value;
      try {
        if (slot) idle.delete(slot);
        else {
          slot = connection(create(), pool, legacyDecoder, transport);
          slots.add(slot);
        }
        slot
          .compile(job.query, job.options, job.signal)
          .then(job.resolve, async (error) => {
            await slot.close(error);
            job.reject(error);
          });
      } catch (e) {
        job.reject(e);
      }
    }
  }
  const engine = {
    transport,
    async withMatcher(query, options, use, signal) {
      if (typeof use !== "function")
        throw new TypeError("invalid matcher callback");
      const matcher = await engine.compile(query, options, signal);
      try {
        signal?.throwIfAborted();
        return await use(matcher);
      } finally {
        await matcher[releaseMatcher]();
      }
    },
    async compile(query, options = {}, signal) {
      const { mode, derived, maxGap, fuzzy, fuzzyRecall, precise } = options;
      if (
        typeof query !== "string" ||
        (mode !== undefined &&
          !["smart", "exact", "broad", "literal"].includes(mode)) ||
        (maxGap !== undefined && typeof maxGap !== "number") ||
        ![derived, fuzzy, fuzzyRecall, precise].every(
          (v) => v === undefined || typeof v === "boolean",
        )
      )
        throw new TypeError("invalid search query options");
      if (closing) throw freed;
      signal?.throwIfAborted();
      const relations =
        options.relations === undefined
          ? undefined
          : structuredClone(options.relations);
      const size =
        utf8Length(query) +
        (relations === undefined ? 0 : utf8Length(JSON.stringify(relations)));
      if (
        !idle.size &&
        slots.size === workers &&
        (queue.size >= maxPendingRequests || size > maxPendingBytes - bytes)
      )
        throw new RangeError("worker queue limit exceeded");
      return new Promise((resolve, reject) => {
        const job = {
          query,
          options: {
            mode,
            derived,
            maxGap,
            fuzzy,
            fuzzyRecall,
            precise,
            relations,
          },
          size,
          signal,
          resolve,
          reject,
          abort() {
            dequeue(job);
            reject(signal.reason);
          },
        };
        signal?.addEventListener("abort", job.abort, { once: true });
        queue.add(job);
        bytes += size;
        schedule();
      });
    },
    free() {
      if (!closing) {
        for (const job of queue) {
          dequeue(job);
          job.reject(freed);
        }
        closing = Promise.all(Array.from(slots, (s) => s.close())).then(
          () => {},
        );
      }
      return closing;
    },
  };
  return engine;
}

function utf8Length(text) {
  let bytes = 0;
  for (let i = 0; i < text.length; i++) {
    const code = text.codePointAt(i);
    if (code > 65535) i++;
    bytes += code < 128 ? 1 : code < 2048 ? 2 : code < 65536 ? 3 : 4;
  }
  return bytes;
}

export async function visitRows(
  matcher,
  rows,
  names,
  source,
  page,
  limit,
  emit,
  flow,
  extract,
) {
  const { inputCount, inputBytes, signal } = flow;
  if (
    ![inputCount, inputBytes].every((n) => Number.isSafeInteger(n) && n > 0) ||
    inputCount < names.length ||
    !names.length
  )
    throw new RangeError("invalid input batch limit");
  const capacity = Math.floor(inputCount / names.length);
  const fields = [];
  let count = 0,
    bytes = 0;
  async function flush() {
    if (fields.length) {
      let last = -1;
      function receive(index, hit) {
        const { row, name, ordinal } = fields[index];
        if (last !== ordinal) {
          if (last !== -1) page.documents++;
          last = ordinal;
        }
        return emit(row, name, hit);
      }
      const single = fields.length === 1;
      const result = single
        ? await matcher.visitMatchesAsync(
            fields[0].text,
            (hit) => receive(0, hit),
            source,
            flow,
          )
        : await matcher.visitBatchAsync(
            fields.map((f) => f.text),
            receive,
            source,
            flow,
          );
      signal?.throwIfAborted();
      for (const progress of single ? [result.progress] : result.progress) {
        page.enumerations.add(progress.enumeration);
        page.verification.add(progress.verification);
        page.presentationLimited ||= progress.presentationLimited;
      }
      page.consumed += result.consumed;
      if (result.stopped)
        return { ...page, reason: "consumer-stop", exhausted: false };
      if (last !== -1) page.documents++;
      if (page.documents === limit)
        return { ...page, reason: "document-limit", exhausted: false };
    }
    fields.length = 0;
    count = bytes = 0;
  }
  signal?.throwIfAborted();
  for await (const row of rows) {
    signal?.throwIfAborted();
    const next = [];
    let size = 0;
    for (const { name, text } of extract(row)) {
      if (next.length === inputCount)
        throw new RangeError("row exceeds inputCount");
      if (text.length > inputBytes - size)
        throw new RangeError("row exceeds inputBytes");
      size += utf8Length(text);
      if (size > inputBytes) throw new RangeError("row exceeds inputBytes");
      next.push({ row, name, text });
    }
    if (bytes + size > inputBytes || fields.length + next.length > inputCount) {
      const done = await flush();
      if (done) return done;
    }
    for (const field of next) fields.push({ ...field, ordinal: count });
    bytes += size;
    count++;
    if (count === capacity || count === limit - page.documents) {
      const done = await flush();
      if (done) return done;
    }
  }
  signal?.throwIfAborted();
  return (await flush()) ?? { ...page, reason: "exhausted", exhausted: true };
}
