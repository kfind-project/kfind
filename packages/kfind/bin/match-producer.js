import { visitOccurrences } from "./occurrences.js";

// The WASM visitor keeps its stack and document context while the host drains one batch.
export function serve(create, listen, send, openReplay) {
  let matcher, shared, session, stream, store;
  async function save(text) {
    stream.replayBytes -= new TextEncoder().encode(text).length;
    if (stream.replayBytes < 0)
      throw new RangeError("Markdown replay exceeds replayBytes");
    await store.write(text);
  }
  listen(async (request) => {
    try {
      if (request.kind === "compile") {
        if (request.pooled) shared ??= await create();
        const engine = shared ?? (await create());
        try {
          matcher = await engine.compile(request.query, request.options);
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
