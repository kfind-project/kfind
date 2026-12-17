function databaseSource(fields, options) {
  if (
    !Array.isArray(fields) ||
    fields.some(
      (field) => typeof field !== "string" || /[\uD800-\uDFFF]/u.test(field),
    )
  )
    throw new TypeError("invalid column name");
  const names = [...fields];
  const source = { ...options, details: true };
  if ("limit" in source) throw new TypeError("use the document page limit");
  return { names, source };
}

export async function postgresSearchAsync(
  matcher,
  fields,
  bound = 0,
  options = {},
) {
  const { names, source } = databaseSource(fields, options);
  const condition = await matcher.postgresPredicate(names, bound, source);
  return asyncRows(matcher, names, source, condition, columns(names));
}
export async function mysqlSearchAsync(
  matcher,
  fields,
  bound = 0,
  options = {},
) {
  const { names, source } = databaseSource(fields, options);
  const condition = await matcher.mysqlPredicate(names, bound, source);
  return withMatchLimit(
    asyncRows(matcher, names, source, condition, columns(names)),
  );
}
export async function mongoSearchAsync(matcher, fields, options = {}) {
  const { names, source } = databaseSource(fields, options);
  const condition = await matcher.mongoFilter(names, source);
  return withMatchLimit(
    asyncRows(matcher, names, source, condition, paths(names)),
  );
}
function candidatePolicy(matcher, source, condition, extract, worker) {
  return function withPolicy({
    allowFullScan = true,
    maxCandidateDocuments,
    maxCandidateBytes,
    timeoutMs,
  }) {
    const { candidates } = condition;
    if (typeof allowFullScan !== "boolean" || !candidates)
      throw new TypeError("invalid scan policy or missing candidate plan");
    if (!allowFullScan && candidates.effective === "all")
      throw new RangeError(
        condition.fallback ?? "full candidate scan forbidden",
      );
    for (const n of [maxCandidateDocuments, maxCandidateBytes, timeoutMs])
      if (n !== undefined && (!Number.isSafeInteger(n) || n < 0))
        throw new RangeError("invalid candidate budget");
    const start = performance.now();
    const expired = () =>
      timeoutMs !== undefined && performance.now() - start >= timeoutMs;
    let count = 0,
      bytes = 0,
      lastVerified,
      busy = false;
    const encoder = new TextEncoder();
    const scratch = new Uint8Array(4096);
    function size(text, remaining) {
      let length = 0;
      for (let offset = 0; offset < text.length;) {
        // Each remaining UTF-16 code unit needs at least one UTF-8 byte.
        if (text.length - offset > remaining - length) return Infinity;
        const { read, written } = encoder.encodeInto(
          text.slice(offset),
          scratch,
        );
        offset += read;
        length += written;
      }
      return length;
    }
    return async function visitPage(rows, limit, key, emit, signal) {
      if (busy) throw new Error("candidate session already active");
      if (!Number.isSafeInteger(limit) || limit < 1)
        throw new RangeError("invalid document limit");
      signal?.throwIfAborted();
      const verification = new Set();
      let documents = 0,
        presentationLimited = false;
      const finish = (reason) => ({
        reason,
        exhausted: reason === "exhausted",
        documents,
        candidates: count,
        bytes,
        lastVerified,
        verification,
        presentationLimited,
      });
      if (expired()) return finish("timeout");
      busy = true;
      try {
        for await (const row of rows) {
          signal?.throwIfAborted();
          if (expired()) return finish("timeout");
          if (count >= maxCandidateDocuments)
            return finish("candidate-documents");
          const fields = [];
          let next = bytes;
          for (const field of extract(row)) {
            next += size(field.text, (maxCandidateBytes ?? Infinity) - next);
            if (!Number.isSafeInteger(next) || next > maxCandidateBytes)
              return finish("candidate-bytes");
            fields.push(field);
          }
          if (expired()) return finish("timeout");
          const id = key(row);
          count++;
          bytes = next;
          let matched = false;
          for (const { name, text } of fields) {
            const receive = (hit) => {
              matched = true;
              const result = emit(row, name, hit);
              if (typeof result?.then === "function") {
                // The synchronous contract reports one TypeError even for a later rejection.
                Promise.resolve(result).catch(() => {});
                throw new TypeError("synchronous callback required");
              }
              signal?.throwIfAborted();
              return result;
            };
            const { progress, stopped } = worker
              ? await matcher.visitMatchesAsync(text, receive, source, { signal })
              : { progress: matcher.visitMatches(text, receive, source) };
            signal?.throwIfAborted();
            verification.add(progress.verification);
            presentationLimited ||= progress.presentationLimited;
            if (stopped || progress.enumeration !== "complete")
              return finish("consumer-stop");
          }
          lastVerified = id;
          if (matched) documents++;
          if (expired()) return finish("timeout");
          if (documents === limit) return finish("document-limit");
        }
        signal?.throwIfAborted();
        return finish(expired() ? "timeout" : "exhausted");
      } finally {
        busy = false;
      }
    };
  };
}

function asyncRows(matcher, names, source, condition, extract) {
  return {
    ...condition,
    withPolicy: candidatePolicy(matcher, source, condition, extract, true),
    async visitMatchesAsync(rows, limit, emit, flow = {}) {
      if (!Number.isSafeInteger(limit) || limit < 1)
        throw new RangeError("invalid document limit");
      const page = {
        documents: 0,
        consumed: 0,
        enumerations: new Set(),
        verification: new Set(),
        presentationLimited: false,
      };
      const { signal } = flow;
      signal?.throwIfAborted();
      if (flow.inputCount !== undefined || flow.inputBytes !== undefined) {
        const { visitRows } = await import("./bin/match-consumer.js");
        return visitRows(
          matcher,
          rows,
          names,
          source,
          page,
          limit,
          emit,
          flow,
          extract,
        );
      }
      for await (const row of rows) {
        signal?.throwIfAborted();
        let matched = false;
        for (const { name, text } of extract(row)) {
          const { progress, consumed, stopped } =
            await matcher.visitMatchesAsync(
              text,
              (hit) => emit(row, name, hit),
              source,
              flow,
            );
          signal?.throwIfAborted();
          page.enumerations.add(progress.enumeration);
          page.verification.add(progress.verification);
          page.presentationLimited ||= progress.presentationLimited;
          page.consumed += consumed;
          if (stopped)
            return { ...page, reason: "consumer-stop", exhausted: false };
          matched ||= consumed > 0;
        }
        if (matched && ++page.documents === limit)
          return { ...page, reason: "document-limit", exhausted: false };
      }
      signal?.throwIfAborted();
      return { ...page, reason: "exhausted", exhausted: true };
    },
  };
}

export function postgresSearch(matcher, fields, bound = 0, options = {}) {
  const { names, source } = databaseSource(fields, options);
  const condition = matcher.postgresPredicate(names, bound, source);
  return syncRows(matcher, source, condition, columns(names));
}
export function mysqlSearch(matcher, fields, bound = 0, options = {}) {
  const { names, source } = databaseSource(fields, options);
  const condition = matcher.mysqlPredicate(names, bound, source);
  return withMatchLimit(syncRows(matcher, source, condition, columns(names)));
}
export function mongoSearch(matcher, fields, options = {}) {
  const { names, source } = databaseSource(fields, options);
  const condition = matcher.mongoFilter(names, source);
  return withMatchLimit(syncRows(matcher, source, condition, paths(names)));
}
function syncRows(matcher, source, condition, extract) {
  return {
    ...condition,
    withPolicy: candidatePolicy(matcher, source, condition, extract, false),
    async visitMatches(rows, limit, emit, signal) {
      if (!Number.isSafeInteger(limit) || limit < 1)
        throw new RangeError("invalid document limit");
      const page = {
        documents: 0,
        exhausted: false,
        verification: new Set(),
        presentationLimited: false,
        enumeration: "complete",
      };
      signal?.throwIfAborted();
      for await (const row of rows) {
        signal?.throwIfAborted();
        let matched = false;
        for (const { name, text } of extract(row)) {
          let pending;
          const progress = matcher.visitMatches(
            text,
            (hit) => {
              if (!matched) {
                page.documents++;
                matched = true;
              }
              const next = emit(row, name, hit);
              if (typeof next?.then === "function") {
                pending = next;
                return false;
              }
              signal?.throwIfAborted();
              return next;
            },
            source,
          );
          if (pending) {
            await pending;
            throw new TypeError("visitMatches requires a synchronous callback");
          }
          page.verification.add(progress.verification);
          page.presentationLimited ||= progress.presentationLimited;
          if (progress.enumeration !== "complete") {
            page.enumeration = progress.enumeration;
            return page;
          }
        }
        if (page.documents === limit) {
          page.enumeration = "limited";
          return page;
        }
      }
      signal?.throwIfAborted();
      page.exhausted = true;
      return page;
    },
    async page(rows, limit, visit, signal) {
      if (!Number.isSafeInteger(limit) || limit < 1)
        throw new RangeError("invalid document limit");
      let documents = 0;
      const verification = new Set();
      let presentationLimited = false;
      signal?.throwIfAborted();
      for await (const row of rows) {
        signal?.throwIfAborted();
        const hits = [];
        for (const { name, text } of extract(row)) {
          const result = matcher.search(text, source);
          verification.add(result.progress.verification);
          presentationLimited ||= result.progress.presentationLimited;
          if (result.matches.length) hits.push({ name, result });
        }
        if (hits.length) {
          await visit(row, hits);
          signal?.throwIfAborted();
          if (++documents === limit) {
            return {
              documents,
              exhausted: false,
              verification,
              presentationLimited,
            };
          }
        }
      }
      signal?.throwIfAborted();
      return { documents, exhausted: true, verification, presentationLimited };
    },
  };
}

function withMatchLimit(adapter) {
  const async = !!adapter.visitMatchesAsync;
  const method = async ? "visitMatchesAsync" : "visitMatches";
  const visit = adapter[method];
  adapter[method] = async (rows, limit, emit, control, matchLimit) => {
    if (
      matchLimit !== undefined &&
      (!Number.isSafeInteger(matchLimit) || matchLimit < 1)
    )
      throw new RangeError("invalid match limit");
    let consumed = 0,
      reason;
    function accept(next) {
      consumed++;
      if (next === false) reason = "consumer-stop";
      else if (consumed === matchLimit) reason = "match-limit";
      return !reason;
    }
    const receive = async
      ? async (...args) => accept(await emit(...args))
      : (...args) => {
          const next = emit(...args);
          return typeof next?.then === "function" ? next : accept(next);
        };
    const result = await visit(rows, limit, receive, control);
    return {
      ...result,
      consumed,
      documents: result.documents - (!async && reason ? 1 : 0),
      reason: reason ?? (result.exhausted ? "exhausted" : "document-limit"),
    };
  };
  return adapter;
}

function columns(names) {
  return function* (row) {
    for (const name of names) {
      const text = row[name];
      if (text === null) continue;
      if (typeof text !== "string")
        throw new TypeError("missing or invalid text field");
      yield { name, text };
    }
  };
}

function paths(names) {
  const parts = names.map((name) => name.split("."));
  function* walk(value, path, index, name) {
    if (value === null) return;
    if (Array.isArray(value)) {
      for (let i = 0; i < value.length; i++) {
        if (!Object.hasOwn(value, i)) continue;
        if (Array.isArray(value[i])) throw new TypeError("nested arrays");
        yield* walk(value[i], path, index, name + "." + i);
      }
    } else if (index === path.length) {
      if (typeof value !== "string")
        throw new TypeError("invalid MongoDB string field");
      yield { name, text: value };
    } else {
      if (typeof value !== "object" || !value)
        throw new TypeError("invalid MongoDB object");
      const part = path[index];
      if (Object.hasOwn(value, part))
        yield* walk(
          value[part],
          path,
          index + 1,
          name ? name + "." + part : part,
        );
    }
  }
  return function* (row) {
    for (const path of parts) yield* walk(row, path, 0, "");
  };
}

export function createSearchEngine(engine, SearchPreparation, load, profile, digest) {
  let allowed;
  try {
    if (profile !== undefined) allowed = engine.profileResources(profile);
  } catch (error) {
    engine.free();
    throw error;
  }
  const resources = new Map();
  const installed = new Set();
  let closed = false;
  let resourceLoads;

  function checkOpen() {
    if (closed) throw new Error("kfind search engine has been freed");
  }

  function install(resource) {
    const existing = resources.get(resource);
    if (existing) return existing;
    const request = Promise.resolve()
      .then(() => {
        checkOpen();
        resourceLoads ??= new AbortController();
        return load(resource, resourceLoads.signal);
      })
      .then((bytes) => {
        checkOpen();
        if (allowed && !digest) {
          engine.installProfileResource(profile, resource, bytes);
        } else {
          // Node owns this readFile buffer through the synchronous WASM copy.
          if (allowed) engine.verifyProfileDigest(profile, resource, digest(bytes));
          engine.installSearchResource(resource, bytes);
        }
        installed.add(resource);
      })
      .catch((error) => {
        resources.delete(resource);
        checkOpen();
        throw error;
      });
    resources.set(resource, request);
    return request;
  }

  async function prepare(query, options, includeSource) {
    checkOpen();
    const preparation = new SearchPreparation(query, options, includeSource);
    try {
      if (
        preparation.needsLexicon &&
        (!allowed || allowed.includes("fullPos"))
      ) {
        await Promise.all([install("fullPos"), install("enrichedPredicates")]);
      }
      checkOpen();
      const required = preparation
        .plan(engine)
        .filter((name) => !allowed || allowed.includes(name));
      if (required.length > 0) await Promise.all(required.map(install));
      return preparation;
    } catch (error) {
      preparation.free();
      throw error;
    }
  }

  async function run(query, options, includeSource, execute) {
    const preparation = await prepare(query, options, includeSource);
    if (closed) {
      preparation.free();
      checkOpen();
    }
    return execute(preparation);
  }

  return {
    resourceStatus() {
      checkOpen();
      return { profile, installed: [...installed].sort() };
    },
    visitDocument(document, matcher, emit) {
      checkOpen();
      const { id, regions, pagesWithoutText } = document;
      if (
        typeof id !== "string" ||
        !Array.isArray(regions) ||
        !Array.isArray(pagesWithoutText) ||
        typeof emit !== "function"
      )
        throw new TypeError("invalid document or visitor");
      const progress = [];
      let complete = pagesWithoutText.length === 0;
      for (const [region, { text, location }] of regions.entries()) {
        if (typeof text !== "string" || !location)
          throw new TypeError("invalid document region");
        const state = matcher.visitMatches(
          text,
          (match) => emit({ id, region, location, match }),
          { scope: "raw", details: true },
        );
        progress.push(state);
        if (state.verification !== "complete" || state.presentationLimited)
          complete = false;
        if (state.enumeration !== "complete")
          return { progress, complete: false };
      }
      return { progress, complete };
    },
    compile(query, options) {
      return run(query, options, false, (preparation) =>
        preparation.compile(engine),
      );
    },
    search(text, query, options) {
      return run(query, options, true, (preparation) =>
        preparation.search(engine, text),
      );
    },
    free() {
      if (!closed) {
        closed = true;
        resourceLoads?.abort();
        resources.clear();
        engine.free();
      }
    },
  };
}
