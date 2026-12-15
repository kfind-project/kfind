import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
const [base, candidate] = process.argv.slice(2);
if (base !== "child") {
  const configs = [base, candidate].flatMap((dir) =>
    ["auto", "minimal", "standard", "full", "manual"].map((mode) => [
      dir,
      mode,
    ]),
  );
  for (let i = 0; i < 11; i++) {
    for (const [dir, mode] of configs) {
      const result = spawnSync(
        process.execPath,
        [process.argv[1], "child", dir, mode],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      console.log(
        JSON.stringify({ i, dir, mode, ...JSON.parse(result.stdout) }),
      );
    }
    configs.reverse();
  }
} else {
  const mode = process.argv[4];
  const root = pathToFileURL(
    resolve(candidate, "node_modules/@kfind/kfind") + "/",
  );
  const start = performance.now();
  const { createKfind } = await import(new URL("node.js", root));
  const imported = performance.now();
  const engine = await createKfind({
    resourceProfile: ["auto", "manual"].includes(mode) ? undefined : mode,
  });
  const created = performance.now();
  const text = "길을 걸었다. 매일 걷고 있다.";
  const times = [];
  for (let i = 0; i < 2; i++) {
    const t = performance.now();
    const result = await engine.search(text, "걷다");
    times.push(performance.now() - t);
    assert.equal(result.matches.length, 2);
  }
  const installed = engine.resourceStatus().installed;
  engine.free();
  const rss = process.resourceUsage().maxRSS * 1024;
  const detail = [];
  if (mode === "manual") {
    const { Kfind, SearchPreparation } = await import(
      new URL("node/kfind.js", root)
    );
    const raw = new Kfind();
    const files = {
      fullPos: "full-pos.bin",
      enrichedPredicates: "predicates.enriched.tsv",
      component: "morphology-component-compact.kfc",
    };
    const preparation = new SearchPreparation("걷다", undefined, false);
    for (const name of ["fullPos", "enrichedPredicates", "component"]) {
      const t = performance.now();
      const bytes = await readFile(new URL("assets/" + files[name], root));
      const read = performance.now();
      const sha = createHash("sha256").update(bytes).digest("hex");
      const hashed = performance.now();
      raw.installSearchResource(name, bytes);
      detail.push({
        name,
        sha,
        size: bytes.length,
        read: read - t,
        hash: hashed - read,
        install: performance.now() - hashed,
      });
      if (name === "enrichedPredicates") preparation.plan(raw);
    }
    const t = performance.now();
    const matcher = preparation.compile(raw);
    const compiled = performance.now();
    let first;
    matcher.visitMatches(text, () => {
      first ??= performance.now();
    });
    detail.push({
      compile: compiled - t,
      first: first - compiled,
      search: performance.now() - compiled,
    });
    matcher.free();
    raw.free();
  }
  console.log(
    JSON.stringify({
      imported: imported - start,
      creation: created - imported,
      times,
      rss,
      installed,
      detail,
    }),
  );
}
