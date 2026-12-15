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

export async function createAsyncKfind(limits) {
  if (typeof SharedArrayBuffer === "undefined")
    throw new Error(
      "createAsyncKfind requires SharedArrayBuffer and cross-origin isolation",
    );
  const { workerPool } = await import("./bin/match-consumer.js");
  return workerPool(
    () =>
      new Worker(new URL("./bin/browser-matches.js", import.meta.url), {
        type: "module",
      }),
    limits,
  );
}

export async function compileAsync(query, options, signal) {
  signal?.throwIfAborted();
  if (typeof SharedArrayBuffer === "undefined")
    throw new Error(
      "compileAsync requires SharedArrayBuffer and cross-origin isolation",
    );
  const { prepareWorker } = await import("./bin/match-consumer.js");
  return prepareWorker(
    new Worker(new URL("./bin/browser-matches.js", import.meta.url), {
      type: "module",
    }),
    query,
    options,
    signal,
  );
}
