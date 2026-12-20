// 빌드된 WASM 프로필에서 같은 질의의 매처를 연속 재사용한다.
const {readFileSync: read} = require("node:fs");
const {resolve, join} = require("node:path");
const {createHash} = require("node:crypto");
const assert = require("node:assert/strict");
const [profile, resources, operation] = process.argv.slice(2);
const {Kfind} = require(resolve(profile, "node/kfind.js"));
const rows = read(0, "utf8").trimEnd().split("\n").map(JSON.parse);
const load = name => read(join(resources, name));
const bundle = {
  fullPos: load("lexicon.bin"),
  component: load("morphology-component-compact.kfc"),
  enrichedPredicates: load("predicates.enriched.tsv").toString(),
  predicateFrames: load("krdict.kfpf"),
};
const start = performance.now();
const engine = Kfind.withResources(bundle);
const initialization = performance.now() - start;
function run(precise, mode) {
  const detail = mode === "details";
  const options = {scope:"raw", details:detail};
  let matcher, previous, elapsed = 0, total = 0;
  const digest = createHash("sha256");
  try {
    for (const {query, text, index} of rows) {
      const compile = mode === "new";
      const started = compile ? performance.now() : 0;
      if (compile || query !== previous) {
        matcher?.free();
        matcher = undefined;
        previous = query;
        try {
          matcher = engine.compileSearch(query, {precise});
        } catch (error) {
          if (operation !== "verify" || !precise || !/require a morphological query atom/.test(String(error))) {
            throw error;
          }
        }
      }
      if (!matcher) {
        console.log(JSON.stringify([index, precise, "RequiresMorphology"]));
        continue;
      }
      const begin = compile ? started : performance.now();
      let result, n = 0;
      if (mode === "count") {
        matcher.visitMatches(text, () => { n++; return true; }, options);
      } else {
        result = mode === "first" ? matcher.searchFirst(text, options) : matcher.search(text, options);
        n = result.matches.length;
      }
      elapsed += performance.now() - begin;
      total += n;
      if (operation === "verify") {
        const hits = result.matches;
        assert.deepEqual(matcher.searchFirst(text, options).matches.map(h => [h.start,h.end]),
                         hits.slice(0,1).map(h => [h.start,h.end]));
        let visited = 0;
        matcher.visitMatches(text, () => { visited++; return true; }, options);
        assert.equal(visited, hits.length);
        const bytes = i => Buffer.byteLength(text.slice(0,i));
        console.log(JSON.stringify([index, precise, hits.map(h => [bytes(h.start),bytes(h.end)])]));
      } else {
        digest.update(JSON.stringify([index, result ?? n]) + "\n");
      }
    }
  } finally {
    matcher?.free();
  }
  if (operation !== "verify") {
    console.log(JSON.stringify({precise, mode, total, ns:Math.round(elapsed*1e6),
                                initialization, sha256:digest.digest("hex")}));
  }
}
try {
  if (operation === "reject") {
    // 자동 문자열 전용 질의는 Precise의 형태 원자 조건을 위반해야 한다.
    const begin = performance.now();
    for (const {query} of rows) {
      assert.throws(() => engine.compileSearch(query, {precise:true}),
                    /require a morphological query atom/);
    }
    console.log(rows.length, Math.round((performance.now()-begin)*1e6));
  } else for (const precise of [false,true]) {
    for (const mode of operation === "verify" ? ["details"] : ["details","matches","first","count","new"]) {
      run(precise,mode);
    }
  }
} finally {
  engine.free();
}
