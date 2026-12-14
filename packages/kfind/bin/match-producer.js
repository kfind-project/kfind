import { visitOccurrences } from "./occurrences.js";

// The WASM visitor keeps its stack and document context while the host drains one batch.
export function serve(create, listen, send) {
  let matcher, shared, session, stream;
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
        const { progress, stopped } = visit(
          session,
          { ...stream, ...request },
          send,
        );
        if (request.eof || stopped || progress.enumeration !== "complete") {
          session.free();
          session = stream = undefined;
          send({ value: progress });
        } else if (session.takeReplayPrefix() !== undefined) {
          throw new RangeError("Markdown reference replay required");
        } else send({ pull: true });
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
