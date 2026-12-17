import { resolve } from "node:path";
import assert from "node:assert/strict";
const modules = await Promise.all(
  process.argv.slice(2).map((path) => import(resolve(path, "node.js"))),
);
const text = "😀 걸으셨다.\n";
for (const options of [{ details: true }, { morphology: true }]) {
  for (let i = 0; i <= 21; i++)
    for (const j of i % 2 ? [0, 1] : [1, 0]) {
      const start = performance.now();
      const matcher = await modules[j].compileAsync("v:걷다", {});
      try {
        const ready = performance.now();
        let count = 0;
        const consume = (hit) => {
          const m = hit.atoms[0].origins[0].morphology;
          if (options.morphology)
            assert.deepEqual(m.prefinals, ["-시-", "-었-"]);
          if (j === 1 && options.morphology)
            assert.equal(m.coordinates.prefinals[0].status, "shared");
          count++;
        };
        await matcher.visitBatchAsync(
          Array(100).fill(text),
          (_, hit) => consume(hit),
          options,
          { inputCount: 100, inputBytes: 65536 },
        );
        assert.equal(count, 100);
        const batch = performance.now();
        async function* chunks() {
          for (let k = 0; k < 100; k++) yield text.repeat(100);
        }
        await matcher.visitStreamAsync(
          chunks(),
          consume,
          { scope: "raw", ...options },
          { workspaceBytes: 65536 },
        );
        assert.equal(count, 10100);
        if (i)
          console.log(
            JSON.stringify([
              options,
              i,
              j,
              ready - start,
              batch - ready,
              performance.now() - batch,
              process.resourceUsage().maxRSS,
            ]),
          );
      } finally {
        matcher.free();
      }
    }
}
