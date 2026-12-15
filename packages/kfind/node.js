export { matchOccurrences, visitOccurrences } from "./bin/occurrences.js";
import { readFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { Kfind, SearchPreparation } from "./node/kfind.js";
import {
  componentResourceFileUrl,
  enrichedPredicatesFileUrl,
  fullPosFileUrl,
  predicateFramesFileUrl,
} from "./assets.js";
import { createSearchEngine } from "./search.js";
export {
  mysqlSearch,
  mysqlSearchAsync,
  mongoSearch,
  mongoSearchAsync,
} from "./search.js";
export { postgresSearch, postgresSearchAsync } from "./search.js";

async function legacyDecoder() {
  const { createDecoder } = await import("./bin/encoding.js");
  const codec = createDecoder("cp949");
  return {
    decode(bytes) {
      return bytes
        ? codec.write(
            Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength),
          )
        : codec.finish();
    },
  };
}

function nodeTransport(mode) {
  if (mode === undefined || mode === "auto" || mode === "shared")
    return "shared";
  if (mode === "message") return mode;
  throw new TypeError("invalid Worker transport");
}

export async function createAsyncKfind(limits) {
  const { Worker } = await import("node:worker_threads");
  const { workerPool } = await import("./bin/match-consumer.js");
  return workerPool(
    () => new Worker(new URL("./bin/node-matches.js", import.meta.url)),
    limits,
    legacyDecoder,
    nodeTransport(limits.transport),
  );
}

export async function compileAsync(query, options, signal, mode) {
  signal?.throwIfAborted();
  const transport = nodeTransport(mode);
  const { Worker } = await import("node:worker_threads");
  const { prepareWorker } = await import("./bin/match-consumer.js");
  return prepareWorker(
    new Worker(new URL("./bin/node-matches.js", import.meta.url)),
    query,
    options,
    signal,
    legacyDecoder,
    transport,
  );
}

export async function createKfind({ resourceProfile } = {}) {
  const urls = {
    fullPos: fullPosFileUrl,
    enrichedPredicates: enrichedPredicatesFileUrl,
    component: componentResourceFileUrl,
    predicateFrames: predicateFramesFileUrl,
  };
  return createSearchEngine(
    new Kfind(),
    SearchPreparation,
    (resource, signal) => readFile(urls[resource], { signal }),
    resourceProfile,
    (bytes) => createHash("sha256").update(bytes).digest("hex"),
  );
}
