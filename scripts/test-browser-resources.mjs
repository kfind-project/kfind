import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { browserEngine } from "../packages/kfind/bin/browser-engine.js";
import * as bindings from "../packages/kfind/node/kfind.js";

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
