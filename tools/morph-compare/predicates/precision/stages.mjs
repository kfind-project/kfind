import { resolve } from "node:path";
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const paths = process.argv.slice(2);
if (paths.length > 1) {
  for (let run = 0; run <= 7; run++)
    for (const index of run % 2 ? [...paths.keys()].reverse() : paths.keys()) {
      const result = spawnSync(
        process.execPath,
        [fileURLToPath(import.meta.url), paths[index]],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      if (run) console.log(run, index, result.stdout.trim());
    }
} else {
  const path = paths[0];
  const t = performance.now();
  const { Kfind, SearchPreparation } = await import(
    resolve(path, "node/kfind.js")
  );
  const engine = new Kfind();
  const ready = performance.now();
  const files = {
    component: "morphology-component-compact.kfc",
    enrichedPredicates: "predicates.enriched.tsv",
    fullPos: "full-pos.bin",
    predicateFrames: "krdict.kfpf",
  };
  const resources = ["fullPos", "enrichedPredicates", "component"];
  for (const name of resources)
    engine.installSearchResource(
      name,
      readFileSync(resolve(path, "assets", files[name])),
    );
  const installed = performance.now();
  const samples = [];
  for (const [q, row] of [
    ["걷다", "길을 걸었다. 오늘은 바람이 불고 비가 내렸다."],
    ["앉다", "일어앉아봤다 걸어앉았다 앉았다"],
  ]) {
    const start = performance.now();
    const prep = new SearchPreparation("v:" + q, undefined, false);
    prep.plan(engine);
    const matcher = prep.compile(engine);
    const compiled = performance.now();
    try {
      const input = (row + "\n").repeat(100);
      const times = [];
      for (const details of [false, true]) {
        let result;
        const elapsed = [];
        for (let i = 0; i < 31; i++) {
          const before = performance.now();
          result = matcher.search(input, { scope: "raw", details });
          if (i) elapsed.push(performance.now() - before);
          assert.equal(result.progress.verification, "complete");
        }
        const convert = performance.now();
        const raw = JSON.stringify(result.matches);
        const ms = performance.now() - convert;
        elapsed.sort((a, b) => a - b);
        times.push([
          result.matches.length,
          elapsed[15],
          elapsed[28],
          ms,
          createHash("sha256").update(raw).digest("hex"),
        ]);
      }
      samples.push([q, compiled - start, times]);
    } finally {
      matcher.free();
    }
  }
  engine.free();
  console.log(
    JSON.stringify([
      ready - t,
      installed - ready,
      process.resourceUsage().maxRSS / 1024,
      samples,
    ]),
  );
}
