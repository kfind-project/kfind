import { occurrenceOptions, visitOccurrences } from "./occurrences.js";
import { visitSuspended } from "./suspended.js";

// The WASM visitor keeps its stack and document context while the host drains one batch.
export function serve(create, listen, send, openReplay) {
  let matcher, shared, session, stream, store;
  let delivery, literal, resume, suspend;
  async function save(text) {
    stream.replayBytes -= new TextEncoder().encode(text).length;
    if (stream.replayBytes < 0)
      throw new RangeError("Markdown replay exceeds replayBytes");
    await store.write(text);
  }
  listen(async (request) => {
    try {
      if (request.kind === "visit" && !request.credit) {
        if (suspend && (!literal || request.source?.scope === "comments")) {
          const value = await visitSuspended(
            matcher,
            request,
            (message) =>
              new Promise((resolve) => {
                resume = (ack) => {
                  if (
                    ack.requestId !== message.requestId ||
                    ack.batchId !== message.batchId
                  )
                    return;
                  resume = undefined;
                  resolve(ack.stopped);
                };
                send(message);
              }),
          );
          send({ requestId: request.requestId, value });
          return;
        }
        delivery = deliver(matcher, request, send, literal);
        const step = delivery.next();
        if (step.done) {
          delivery = undefined;
          send({ requestId: request.requestId, value: step.value });
        }
      } else if (request.kind === "ack") {
        if (resume) return resume(request);
        if (!delivery) return;
        const step = delivery.next(request);
        if (step.done) {
          delivery = undefined;
          send({ requestId: request.requestId, value: step.value });
        }
      } else if (request.kind === "compile") {
        suspend =
          request.transport === "message" &&
          typeof WebAssembly.Suspending === "function";
        if (request.pooled) shared ??= await create(request.transport);
        const engine = shared ?? (await create(request.transport));
        try {
          matcher = await engine.compile(request.query, request.options);
          literal =
            request.options?.mode === "literal" && !request.options.relations;
        } finally {
          if (!shared) engine.free();
        }
        send({ value: true });
      } else if (request.kind === "stream") {
        session = matcher.session(request.workspaceBytes, request.source);
        stream = request;
        send({ pull: true });
      } else if (request.kind === "chunk") {
        if (store) {
          if (!request.eof) {
            await save(request.text);
            send({ pull: true });
            return;
          }
          const width = Math.max(
            1,
            Math.min(65536, Math.floor(stream.workspaceBytes / 4)),
          );
          for await (const part of store.read(width))
            session.scanReferences(part, false);
          session.scanReferences("", true);
          let result;
          for await (const text of store.read(width)) {
            result = visit(session, { ...stream, text, eof: false }, send);
            if (result.stopped || result.progress.enumeration !== "complete")
              break;
          }
          if (
            !result ||
            (!result.stopped && result.progress.enumeration === "complete")
          )
            result = visit(session, { ...stream, text: "", eof: true }, send);
          await store.close();
          session.free();
          store = session = stream = undefined;
          send({ value: result.progress });
          return;
        }
        const { progress, stopped } = visit(
          session,
          { ...stream, ...request },
          send,
        );
        if (request.eof || stopped || progress.enumeration !== "complete") {
          session.free();
          session = stream = undefined;
          send({ value: progress });
        } else {
          const prefix = session.takeReplayPrefix();
          if (prefix !== undefined) {
            if (!stream.replayBytes || !openReplay)
              throw new RangeError("Markdown reference replay required");
            store = await openReplay();
            await save(prefix);
          }
          send({ pull: true });
        }
      } else if (request.kind === "release") {
        matcher.free();
        matcher = undefined;
        send({ value: true });
      } else if (request.kind === "mysql") {
        send({
          value: matcher.mysqlPredicate(
            request.fields,
            request.bound,
            request.source,
          ),
        });
      } else if (request.kind === "mongo") {
        send({ value: matcher.mongoFilter(request.fields, request.source) });
      } else if (request.kind === "predicate") {
        send({
          value: matcher.postgresPredicate(
            request.fields,
            request.bound,
            request.source,
          ),
        });
      } else {
        const { progress } = visit(matcher, request, send);
        send({ value: progress });
      }
    } catch (error) {
      if (store) {
        try {
          await store.close();
        } catch (cleanup) {
          error = new AggregateError(
            [error, cleanup],
            "Markdown replay cleanup failed",
          );
        }
        store = undefined;
      }
      send({ error: String(error), range: error instanceof RangeError });
    }
  });
}

function* deliver(matcher, request, send, literal) {
  const { text, texts, source, occurrences, batchBytes, batchSize, requestId } =
    request;
  const encoder = new TextEncoder();
  const results = [];
  let batchId = 0;
  function* flush(batch, bytes) {
    send({ requestId, batchId: ++batchId, batch, bytes });
    let ack = yield;
    while (ack.requestId !== requestId || ack.batchId !== batchId) ack = yield;
    return ack.stopped;
  }
  for (const [index, document] of (texts ?? [text]).entries()) {
    if (literal && source?.scope !== "comments") {
      const cursor = matcher.literalCursor(
        document,
        occurrences ? occurrenceOptions(source) : source,
      );
      try {
        let batch = [],
          bytes = 0,
          stopped = false;
        for (let hit; (hit = cursor.advance()) !== undefined;) {
          const item = texts
            ? [index, hit]
            : occurrences
              ? { primary: hit, alternatives: [] }
              : hit;
          const size = encoder.encode(JSON.stringify(item)).byteLength;
          if (size > batchBytes)
            throw new RangeError("match exceeds batchBytes");
          if (bytes + size > batchBytes) {
            stopped = yield* flush(batch, bytes);
            batch = [];
            bytes = 0;
            if (stopped) break;
          }
          bytes += size;
          batch.push(item);
          if (batch.length === batchSize) {
            stopped = yield* flush(batch, bytes);
            batch = [];
            bytes = 0;
            if (stopped) break;
          }
        }
        if (batch.length) stopped = yield* flush(batch, bytes);
        const progress = cursor.progress();
        if (stopped) progress.enumeration = "stopped";
        results.push(progress);
        if (stopped) break;
      } finally {
        cursor.free();
      }
      continue;
    }
    // Contextual visitors still need the complete document on each entry.
    let delivered = 0;
    for (;;) {
      let seen = 0,
        bytes = 0,
        overflow = false;
      const batch = [];
      function append(hit) {
        if (seen++ < delivered) return true;
        const item = texts ? [index, hit] : hit;
        const size = encoder.encode(JSON.stringify(item)).byteLength;
        if (size > batchBytes) throw new RangeError("match exceeds batchBytes");
        if (batch.length === batchSize || bytes + size > batchBytes) {
          overflow = true;
          return false;
        }
        bytes += size;
        batch.push(item);
        return true;
      }
      const progress = occurrences
        ? visitOccurrences(matcher, document, append, source)
        : matcher.visitMatches(document, append, source);
      if (batch.length) {
        if (yield* flush(batch, bytes)) {
          const stopped = { ...progress, enumeration: "stopped" };
          return texts ? [...results, stopped] : stopped;
        }
        delivered += batch.length;
      }
      if (!overflow) {
        results.push(progress);
        break;
      }
    }
  }
  return texts ? results : results[0];
}

function visit(
  matcher,
  { text, texts, source, credit, batchSize, batchBytes, eof, occurrences },
  send,
) {
  const encoder = new TextEncoder();
  let batch = [],
    bytes = 0,
    stopped = false;
  function flush() {
    if (!batch.length) return true;
    Atomics.store(credit, 0, 0);
    send({ batch, bytes });
    batch = [];
    bytes = 0;
    while (Atomics.load(credit, 0) === 0) Atomics.wait(credit, 0, 0);
    stopped = Atomics.load(credit, 0) === 2;
    return !stopped;
  }
  function append(hit) {
    const size = encoder.encode(JSON.stringify(hit)).byteLength;
    if (size > batchBytes) throw new RangeError("match exceeds batchBytes");
    if (bytes + size > batchBytes && !flush()) return false;
    batch.push(hit);
    bytes += size;
    return batch.length < batchSize || flush();
  }
  let progress;
  if (eof !== undefined) {
    progress = matcher.push(text, eof, append);
  } else if (occurrences) {
    progress = visitOccurrences(matcher, text, append, source);
  } else if (texts) {
    progress = [];
    for (let i = 0; i < texts.length && !stopped; i++) {
      progress.push(
        matcher.visitMatches(texts[i], (hit) => append([i, hit]), source),
      );
    }
  } else {
    progress = matcher.visitMatches(text, append, source);
  }
  if (!stopped) flush();
  return { progress, stopped };
}
