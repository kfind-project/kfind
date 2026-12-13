import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { extname, join, resolve } from "node:path";

const [baseline, candidate, resources, query, ...inputs] =
  process.argv.slice(2);
assert(
  inputs.length,
  "usage: structured-wasm-comparison.mjs BASE CANDIDATE RESOURCES QUERY INPUT...",
);
const require = createRequire(import.meta.url);
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const read = (name) => readFileSync(join(resources, name));
const fullPos = read("lexicon.bin");
const component = read("morphology-component-compact.kfc");
const predicates = read("predicates.enriched.tsv");
const builds = [baseline, candidate].map((root) => {
  const { Kfind } = require(resolve(root, "node/kfind.js"));
  const wasm = sha256(readFileSync(join(root, "generated/kfind_bg.wasm")));
  const engine = Kfind.withFullPos(fullPos, component);
  engine.installSearchResource("enrichedPredicates", predicates);
  return { wasm, engine, matcher: engine.compileSearch(query) };
});
try {
  for (const input of inputs) {
    const source = readFileSync(input, "utf8");
    const extension = extname(input).slice(1);
    for (const scope of ["raw", "auto", "text"]) {
      const options = { extension, scope, details: true };
      const runs = builds.map(({ wasm, matcher }) => ({
        wasm,
        matcher,
        samples: [],
      }));
      let expected;
      for (let round = 0; round <= 5; round++) {
        for (const run of round % 2 ? runs.toReversed() : runs) {
          const start = performance.now();
          const result = run.matcher.search(source, options);
          const ms = performance.now() - start;
          const actual = {
            hash: sha256(JSON.stringify(result)),
            matches: result.matches.length,
            progress: result.progress,
          };
          expected ??= actual;
          assert.deepEqual(actual, expected);
          if (round) run.samples.push(ms);
        }
      }
      console.log(
        JSON.stringify({
          input,
          bytes: Buffer.byteLength(source),
          sha256: sha256(source),
          query,
          scope,
          ...expected,
          runs: runs.map(({ wasm, samples }) => ({ wasm, samples })),
        }),
      );
    }
  }
} finally {
  for (const { matcher, engine } of builds) {
    matcher.free();
    engine.free();
  }
}
