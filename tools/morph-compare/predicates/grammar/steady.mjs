import { resolve } from "node:path";
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
const [data, ...packages] = process.argv.slice(2);
if (packages.length > 1) {
  for (let i = 0; i <= 21; i++) {
    const order = packages.map((_, j) => j);
    for (const j of i % 2 ? order.reverse() : order) {
      const p = spawnSync(
        process.execPath,
        [process.argv[1], data, packages[j]],
        { encoding: "utf8" },
      );
      assert.equal(p.status, 0, p.stderr);
      if (i) console.log(JSON.stringify([i, j, JSON.parse(p.stdout)]));
    }
  }
} else {
  const { Kfind } = await import(resolve(packages[0], "node/kfind.js"));
  const get = (f) => readFileSync(resolve(data, f));
  const engine = Kfind.withResources({
    fullPos: get("lexicon.bin"),
    enrichedPredicates: get("predicates.enriched.tsv").toString(),
    component: get("morphology-component-compact.kfc"),
  });
  const m = engine.compileSearch("v:걷다", {});
  const text = "걸었다 걷고 있었다 걷지 않았다 걷어붙였다 걸으셨다";
  const results = {};
  for (const [name, options, n] of [
    ["basic", {}, 100],
    ["details", { details: true }, 3000],
    ["short", { details: true }, 100],
    ["active", { morphology: true }, 100],
  ]) {
    if (
      name === "active" &&
      !readFileSync(resolve(packages[0], "node/kfind.d.ts"), "utf8").includes(
        "morphology?:",
      )
    )
      continue;
    const sample = m.search(text, options);
    const json = JSON.stringify(sample);
    const time = (fn) => {
      const start = performance.now();
      for (let j = 0; j < n; j++) fn();
      return performance.now() - start;
    };
    let count = 0;
    const run = () => {
      count += m.search(text, options).matches.length;
    };
    time(run);
    const ms = time(run);
    assert.equal(count, n * 10);
    results[name] = [
      ms,
      Buffer.byteLength(json),
      time(() => JSON.stringify(sample)),
      time(() => JSON.parse(json)),
    ];
  }
  m.free();
  engine.free();
  console.log(JSON.stringify(results));
}
