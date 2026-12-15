export { matchOccurrences, visitOccurrences } from "./bin/occurrences.js";
import * as bindings from "./generated/kfind.js";
import { browserEngine } from "./bin/browser-engine.js";

export function createKfind({ resourceProfile } = {}) {
  return browserEngine(bindings, resourceProfile);
}
export {
  mysqlSearch,
  mysqlSearchAsync,
  mongoSearch,
  mongoSearchAsync,
} from "./search.js";
export { postgresSearch, postgresSearchAsync } from "./search.js";

function transport(value) {
  const available = typeof SharedArrayBuffer !== "undefined";
  if (value === undefined || value === "auto")
    return available ? "shared" : "message";
  if (value === "shared" && !available)
    throw new Error("shared transport requires cross-origin isolation");
  if (value !== "shared" && value !== "message")
    throw new TypeError("invalid Worker transport");
  return value;
}

export async function createAsyncKfind(limits) {
  const selected = transport(limits.transport);
  const { workerPool } = await import("./bin/match-consumer.js");
  return workerPool(
    () =>
      new Worker(new URL("./bin/browser-matches.js", import.meta.url), {
        type: "module",
      }),
    limits,
    undefined,
    selected,
  );
}

export async function compileAsync(query, options, signal, mode) {
  signal?.throwIfAborted();
  const selected = transport(mode);
  const { prepareWorker } = await import("./bin/match-consumer.js");
  return prepareWorker(
    new Worker(new URL("./bin/browser-matches.js", import.meta.url), {
      type: "module",
    }),
    query,
    options,
    signal,
    undefined,
    selected,
  );
}
