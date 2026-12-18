import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { registerHooks } from "node:module";
import { browserEngine } from "../packages/kfind/bin/browser-engine.js";
import * as bindings from "../packages/kfind/node/kfind.js";

// Worker-only consumers must be able to import the entry point before the
// main-thread WASM module is available. Only createKfind should request it.
const unavailable = new Error("main-thread WASM unavailable");
const mainModule = new URL(
  "../packages/kfind/generated/kfind.js",
  import.meta.url,
);
const hooks = registerHooks({
  load(url, context, nextLoad) {
    if (url === mainModule.href) throw unavailable;
    return nextLoad(url, context);
  },
});
try {
  const browser = await import("../packages/kfind/browser.js");
  assert.equal(typeof browser.compileAsync, "function");
  await assert.rejects(browser.createKfind(), (error) => error === unavailable);
} finally {
  hooks.deregister();
}

const original = globalThis.fetch;
for (const failure of ["cache", "network", "missing"]) {
  const engine = await browserEngine(bindings);
  const requests = [];
  globalThis.fetch = async (url, { cache }) => {
    requests.push({ url: url.href, cache });
    if (failure === "missing") return new Response(null, { status: 404 });
    if (failure === "network" || requests.length === 1)
      throw new TypeError("Failed to fetch");
    return new Response(await readFile(url));
  };
  try {
    const search = engine.search("평가", "n:평가");
    if (failure === "cache") {
      assert.equal((await search).matches.length, 1);
      assert.deepEqual(
        requests.filter(({ cache }) => cache === "no-store"),
        [{ url: requests[0].url, cache: "no-store" }],
      );
    } else {
      await assert.rejects(
        search,
        failure === "network" ? /Failed to fetch/ : /HTTP 404/,
      );
      assert.ok(requests.length);
      for (const group of Object.values(Object.groupBy(requests, (r) => r.url)))
        assert.deepEqual(
          group.map((r) => r.cache),
          failure === "network" ? ["default", "no-store"] : ["default"],
        );
    }
  } finally {
    globalThis.fetch = original;
    engine.free();
  }
}
