import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
const sdk = await import(pathToFileURL(resolve(process.argv[2])));
const engine = await sdk.createKfind();
const matcher = await engine.compile("n:영화", { fuzzy: true });
try {
  const input = "영화 를 봤다.\n".repeat(10000);
  const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const start = performance.now();
  const { matches } = matcher.search(input, { scope: "raw", details: true });
  const search = performance.now() - start;
  assert.equal(matches.length, 20000);
  const before = performance.now();
  const groups = sdk.matchOccurrences?.(matches);
  const grouping = performance.now() - before;
  if (groups) {
    assert.equal(groups.length, 10000);
    for (const [i, g] of groups.entries()) {
      assert.equal(g.primaryIndex, i * 2);
      assert.deepEqual(g.alternativeIndices, [i * 2 + 1]);
      assert.ok(matches[i * 2 + 1].recoveries.length);
    }
  }
  const output = JSON.stringify(matches);
  console.log(
    JSON.stringify({
      input: hash(input),
      search,
      grouping: groups && grouping,
      output: hash(output),
      bytes: Buffer.byteLength(output),
      indexBytes: groups && Buffer.byteLength(JSON.stringify(groups)),
    }),
  );
} finally {
  matcher.free();
  engine.free();
}
