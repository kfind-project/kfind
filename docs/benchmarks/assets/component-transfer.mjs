import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const [url, bindings, encoding] = process.argv.slice(2);
const digest = readFileSync(new URL("../../../data/generated/morphology-component-compact.sha256",
  import.meta.url), "utf8").trim();
const sha256 = bytes => createHash("sha256").update(bytes).digest("hex");
const cases = ["identity", "gzip, deflate, br, zstd"];
if (encoding === undefined) {
  let reference;
  for (let round = 0; round <= 5; round++) {
    for (const header of round % 2 ? cases.toReversed() : cases) {
      const run = spawnSync(process.execPath, [process.argv[1], url, bindings, header], { encoding: "utf8" });
      assert.ifError(run.error);
      assert.equal(run.status, 0, run.stderr);
      const result = JSON.parse(run.stdout);
      reference ??= result.hash;
      assert.equal(result.hash, reference);
      console.log(JSON.stringify({ round, ...result }));
    }
  }
} else {
  const { Kfind } = createRequire(import.meta.url)(resolve(bindings, "node/kfind.js"));
  const engine = new Kfind();
  const request = new URL("/api/component-resource", url);
  request.searchParams.set("resource", digest);
  const start = performance.now();
  const response = await fetch(request, { headers: { "Accept-Encoding": encoding } });
  assert.equal(response.status, 200);
  const data = new Uint8Array(await response.arrayBuffer());
  const readMs = performance.now() - start;
  const compressed = encoding === cases[1];
  assert.equal(response.headers.get("content-encoding"), compressed ? "br" : null);
  assert.match(response.headers.get("vary"), /accept-encoding/iu);
  assert.equal(sha256(data), digest);
  const transferred = Number(response.headers.get("content-length"));
  assert(transferred > 0 && (compressed ? transferred < data.length : transferred === data.length));
  const load = performance.now();
  engine.loadComponentResource(data);
  const loadMs = performance.now() - load;
  const text = "학교에서 걸었다. 도서관으로 걸어가다가 걸었어요. 사과를 먹고 싶다.";
  const queries = [["n:학교", {}], ["v:걷다", {}], ["v:걷다", { precise: true }],
    ["v:걷다", { fuzzy: true }], ["n:사과 v:먹다", {}], ["n:도서관", {}]];
  const search = () => queries.map(([query, options]) =>
    engine.search(text, query, { scope: "raw", details: true, ...options }));
  const first = performance.now();
  const results = search();
  const firstMs = performance.now() - first;
  const repeat = performance.now();
  const repeated = search();
  const repeatMs = performance.now() - repeat;
  assert.deepEqual(repeated, results);
  assert(results.every(result => result.matches.length && result.progress.verification === "complete"));
  engine.free();
  console.log(JSON.stringify({ encoding, transferred, readMs, loadMs, firstMs, repeatMs,
    peakKiB: process.resourceUsage().maxRSS, hash: sha256(JSON.stringify(results)) }));
}
