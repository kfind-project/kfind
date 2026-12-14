export { matchOccurrences } from "./bin/occurrences.js";
import * as bindings from "./generated/kfind.js";
import { browserEngine } from "./bin/browser-engine.js";

export function createKfind() {
  return browserEngine(bindings);
}
export { postgresSearch, postgresSearchAsync } from "./search.js";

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
