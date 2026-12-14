import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  compileAsync,
  createKfind,
  postgresSearch,
  postgresSearchAsync,
} from "../../packages/kfind/node.js";

const [method, workload] = process.argv.slice(2);
assert.ok(["visitMatches", "page", "visitMatchesAsync"].includes(method));
assert.ok(["dense", "many"].includes(workload));
const asyncMode = method === "visitMatchesAsync";
const engine = asyncMode ? undefined : await createKfind();
const matcher = await (asyncMode ? compileAsync : engine.compile)("API", {
  mode: "literal",
});
try {
  const search = await (asyncMode ? postgresSearchAsync : postgresSearch)(
    matcher,
    ["body"],
    0,
    { scope: "raw" },
  );
  const rows =
    workload === "dense"
      ? [{ body: "API ".repeat(100001) }]
      : Array.from({ length: 1000 }, (_, i) => ({ body: "API 문서 " + i }));
  const digest = createHash("sha256");
  let first,
    bytes = 0,
    matches = 0;
  const start = performance.now();
  function collect(hit) {
    first ??= performance.now() - start;
    const data = JSON.stringify(hit);
    bytes += Buffer.byteLength(data);
    digest.update(data);
    matches++;
  }
  const page =
    method === "page"
      ? await search.page(rows, rows.length + 1, (_, fields) => {
          for (const field of fields)
            for (const hit of field.result.matches) collect(hit);
        })
      : await search[method](
          rows,
          rows.length + 1,
          (_, name, hit) => collect(hit),
          process.argv[4] === "batch"
            ? { inputCount: 64, inputBytes: 1048576 }
            : undefined,
        );
  const total = performance.now() - start;
  assert.equal(page.exhausted, true);
  assert.equal(page.documents, rows.length);
  assert.equal(matches, workload === "dense" ? 100001 : 1000);
  assert.deepEqual([...page.verification], ["complete"]);
  console.log(
    JSON.stringify({
      method,
      workload,
      matches,
      first,
      total,
      bytes,
      sha256: digest.digest("hex"),
      rssKiB: process.resourceUsage().maxRSS,
    }),
  );
} finally {
  matcher.free();
  engine?.free();
}
