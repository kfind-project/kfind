import assert from "node:assert/strict";
import { createKfind } from "../packages/kfind/node.js";
import { spawnSync } from "node:child_process";
import { Kfind } from "../packages/kfind/node/kfind.js";
import { readFileSync } from "node:fs";

const [data] = process.argv.slice(2);
const bytes = (name) => readFileSync(data + "/" + name);
const engine = Kfind.withResources({
  fullPos: bytes("lexicon.bin"),
  enrichedPredicates: bytes("predicates.enriched.tsv").toString(),
  component: bytes("morphology-component-compact.kfc"),
});
const cases = [
  ["v:걷다", "걸어갔다", "걸어갔다"],
  ["v:읽다", "읽어봤다", "읽어봤다"],
  ["v:지다", "가져왔는데요", "져왔는데요"],
  ["v:하다", "공부를 했다", "했다"],
  ["v:하다", "공부했다", null],
  ["v:하다", "행복했다", null],
  ["v:하다", "가려고 했다", "했다"],
  ["걷다", "걷고", "걷고"],
  ["v:걷다", "길을 걸었다", "걸었다"],
  ["v:걷다", "😀 걸으셨다", "걸으셨다"],
  ["v:걷다", "어제 걸은 길", "걸은"],
  ["v:걷다", "돈을 걸었다", "걸었다"],
  ["v:걷다", "돈을 걸다", null],
  ["v:걷다", "걷어붙였다", "걷어붙였다"],
  ["v:걷어붙이다", "걷어붙였다", "걷어붙였다"],
  ...["모다", "모으다", "모아쓰다"].map((q) => [
    "v:" + q,
    "모아쓰다",
    "모아쓰다",
  ]),
  ["v:걷다", "😀 걷고 있었다", "걷고", "precise"],
  ["v:걷다", "걷지 않았다", "걷지", "precise"],
  ["v:걷다", "걷고 뛰지 않았다", "걷고", "precise"],
  ["v:걷다", "걸엇다", "걸엇다", "fuzzy"],
  ["(v:먹다|v:걷다)", "걸었다", "걸었다"],
  ["(v:걷다|v:걸다)", "걸었다", "걸었다"],
  ["v:가다", "가기도", "가기도"],
  ["v:가다", "가기에는", "가기에는"],
];
const clean = (value) =>
  JSON.parse(
    JSON.stringify(value, (k, v) => (k === "morphology" ? undefined : v)),
  );
let count = 0;
try {
  for (const [q, raw, expected, mode] of cases) {
    const matcher = engine.compileSearch(q, mode ? { [mode]: true } : {});
    try {
      for (const form of ["NFC", "NFD"]) {
        const text = raw.normalize(form);
        const opts = { scope: "raw", morphology: true };
        const result = matcher.search(text, opts);
        assert.deepEqual(
          clean(result),
          clean(matcher.search(text, { scope: "raw", details: true })),
        );
        const session = matcher.session(65536, opts);
        const hits = [];
        try {
          for (const ch of text)
            session.pushOutput(
              ch,
              false,
              (hit) => {
                hits.push(hit);
              },
              true,
            );
          session.pushOutput(
            "",
            true,
            (hit) => {
              hits.push(hit);
            },
            true,
          );
          assert.deepEqual(hits, result.matches);
        } finally {
          session.free();
        }
        const cli = spawnSync(
          "target/release/kfind",
          [
            "--data-dir",
            data,
            "--raw",
            "--json",
            "--morphology",
            ...(mode ? ["--" + mode] : []),
            q,
          ],
          { input: text, encoding: "utf8" },
        );
        assert.ok([0, 1].includes(cli.status), cli.stderr);
        const spans = cli.stdout ? JSON.parse(cli.stdout).spans : [];
        assert.equal(spans.length, result.matches.length);
        const surfaces = result.matches.map((hit) =>
          text.slice(hit.start, hit.end),
        );
        assert.deepEqual(
          surfaces,
          expected ? [expected.normalize(form)] : [],
          q + " " + raw,
        );
        count++;
        if (!expected) continue;
        const views = result.matches[0].atoms[0].origins.map(
          (o) => o.morphology,
        );
        for (const [i, view] of views.entries()) {
          const native = spans[0].origins[i].morphology;
          for (const link of native.auxiliaries) {
            for (const field of ["host", "auxiliary"]) {
              for (const key of ["start", "end"]) {
                link[field][key] = Buffer.from(text)
                  .subarray(0, link[field][key])
                  .toString().length;
              }
            }
          }
          assert.deepEqual(
            JSON.parse(JSON.stringify(view)),
            JSON.parse(JSON.stringify(native, (_, v) => v ?? undefined)),
          );
        }
        if (raw.includes("걸으셨다")) {
          assert.deepEqual(views[0].appliedChanges, ["d-to-l"]);
          assert.deepEqual(views[0].prefinals, ["-시-", "-었-"]);
          assert.equal(views[0].ending.canonical, "-다");
        }
        if (raw === "걷고") assert.deepEqual(views[0].appliedChanges, []);
        if (q === "v:하다")
          assert.ok(views.every((v) => v.auxiliaries.length === 0));
        if (raw.includes("걸은"))
          assert.equal(views[0].ending.category, "adnominal");
        if (
          expected === "걸은" ||
          ["걸어갔다", "읽어봤다", "져왔는데요"].includes(expected) ||
          expected === "걷고" ||
          expected === "걷지" ||
          (q === "v:걷다" && expected === "걷어붙였다")
        )
          assert.ok(views.every((v) => !v.prefinals.includes("-었-")));
        if (mode === "fuzzy")
          assert.ok(views.every((v) => v.basis === "corrected"));
        if (mode === "precise") {
          const links = views.flatMap((v) => v.auxiliaries);
          if (raw.includes("뛰지")) assert.deepEqual(links, []);
          else {
            assert.ok(links.length);
            for (const link of links) {
              assert.equal(
                text.slice(link.host.start, link.host.end),
                expected.normalize(form),
              );
              assert.equal(
                text.slice(link.auxiliary.start, link.auxiliary.end),
                raw.split(" ").at(-1).normalize(form),
              );
            }
          }
        }
        if (expected === "모아쓰다" || expected === "걷어붙였다") {
          const compounds = views.flatMap((v) => v.compound);
          assert.ok(compounds.length);
          assert.ok(
            compounds.every(
              (c) =>
                c.lemma === (expected === "모아쓰다" ? expected : "걷어붙이다"),
            ),
          );
          if (q === "v:모아쓰다")
            assert.deepEqual(
              new Set(compounds.map((c) => c.first)),
              new Set(["모다", "모으다"]),
            );
        }
      }
    } finally {
      matcher.free();
    }
  }
} finally {
  engine.free();
}
const bundled = await createKfind({ resourceProfile: "standard" });
try {
  const result = await bundled.search("😀 **걸으셨다**", "v:걷다", {
    extension: "md",
    morphology: true,
  });
  assert.deepEqual(result.matches[0].atoms[0].origins[0].morphology.prefinals, [
    "-시-",
    "-었-",
  ]);
} finally {
  bundled.free();
}
console.log(count, "cases and Markdown passed");
