// 용언에서 부사로 확장한 출처만 어절 전체에 한정한다. 경쟁 분석은 따로 유지한다.
const assert = require("node:assert/strict");
const {readFileSync: read} = require("node:fs");
const {join, resolve} = require("node:path");
const [profile, resources, report] = process.argv.slice(2);
const {Kfind} = require(resolve(profile, "node/kfind.js"));
const load = name => read(join(resources, name));
const engine = Kfind.withResources({
  fullPos: load("lexicon.bin"),
  component: load("morphology-component-compact.kfc"),
  enrichedPredicates: load("predicates.enriched.tsv").toString(),
  predicateFrames: load("krdict.kfpf"),
});
const counts = new Map();
try {
  for (const row of read(report, "utf8").trimEnd().split("\n").slice(1)) {
    const [lemma, pos, , , surface, , , , , kind] = row.split("\t");
    if (!["dictionary-related-adverb", "dictionary-adverbial-i"].includes(kind)) continue;
    assert.ok(["VA", "VV"].includes(pos));
    const query = (pos === "VA" ? "adj:" : "v:") + lemma;
    for (const precise of [false, true]) for (const derived of [false, true]) {
      const matcher = engine.compileSearch(query, {precise, derived});
      try {
        // 뒤 어미와 보조사, 양쪽 숫자는 어절 내부의 파생 출처를 검출하기 위한 대조군이다.
        const words = [surface, ...["다", "도", "는", "고", "1"].map(t => surface + t), "1" + surface];
        for (const word of words) {
          for (const text of [word, word.normalize("NFD"), word[0] + word.slice(1).normalize("NFD")]) {
            const result = matcher.search(text, {scope: "raw", details: true, morphology: true});
            assert.equal(result.progress.verification, "complete");
            assert.equal(result.progress.enumeration, "complete");
            const spans = result.matches.filter(hit => hit.atoms.some(atom =>
              atom.origins.some(origin => origin.rulePath.includes("lexical." + kind))
            )).map(hit => [hit.start, hit.end]);
            const positive = word === surface && (derived || kind === "dictionary-adverbial-i");
            assert.deepEqual(spans, positive ? [[0, text.length]] : [],
              JSON.stringify({query, text, precise, derived, kind, spans}));
            const key = kind + (positive ? " 양성" : " 음성");
            counts.set(key, (counts.get(key) ?? 0) + 1);
          }
        }
      } finally {
        matcher.free();
      }
    }
  }
} finally {
  engine.free();
}
assert.equal(counts.size, 4);
console.log(Object.fromEntries(counts));
