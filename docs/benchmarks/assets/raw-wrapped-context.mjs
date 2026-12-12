import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

const [baseline, candidate, wasmModule, resources, corpus] = process.argv.slice(2).map((path) => resolve(path));
assert(corpus, "usage: raw-wrapped-context.mjs BASELINE CANDIDATE WASM_JS RESOURCES CORPUS");
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const configurations = Object.entries({ baseline, candidate });
const resource = (name) => readFileSync(join(resources, name));
const { Kfind } = createRequire(import.meta.url)(wasmModule);
const engine = Kfind.withFullPos(resource("lexicon.bin"), resource("morphology-component-compact.kfc"));
engine.installSearchResource("enrichedPredicates", resource("predicates.enriched.tsv"));
const common = ["--data-dir", resources, "--raw", "--threads", "1", "--no-pager"];
const suffixId = "ending.near-rieulrak";
const cases = [
  ["v:들리다", "파도가 들릴락"],
  ["v:녹다", "얼음이 녹을락"],
  ["v:녹다", "얼음이 녹았을락"],
  ["v:읽다", "선생님이 글을 읽으실락"],
  ["v:읽다", "선생님이 글을 읽으셨을락"],
];
const separators = [
  [" ", true], ["\n", true], ["\r\n", true], ["\n\t ", true],
  ["\n\n", false], ["\n \t\n", false], ["\r\n \t\r\n", false],
  ["\n" + " ".repeat(200), true], ["\n" + " ".repeat(260), false],
];
const data = mkdtempSync(join(tmpdir(), "kfind-raw-wrapped-context-"));

function cli(binary, query, input, path = "-") {
  const result = spawnSync(binary, [...common, "--json", "--", query, path], { input, encoding: "utf8" });
  assert.ifError(result.error);
  assert([0, 1].includes(result.status), result.stderr);
  const spans = result.stdout.trim().split("\n").filter(Boolean).flatMap((line) => {
    const { absolute_byte_offset: offset, spans } = JSON.parse(line);
    const coords = ({ start, end }) => [offset + start, offset + end];
    return spans.map(({ core, token, origins }) => ({ core: coords(core), token: coords(token), rules: origins.map((origin) => origin.rules) }));
  });
  return { spans, status: result.status, diagnostic: result.stderr };
}

function wasmSpans(input, query) {
  const result = engine.search(input, query, { scope: "raw", details: true });
  assert.equal(result.progress.verification, "complete");
  const coord = ({ start, end }) => [Buffer.byteLength(input.slice(0, start)), Buffer.byteLength(input.slice(0, end))];
  return result.matches.flatMap(({ atoms }) => atoms.map(({ core, token, origins }) => ({
    core: coord(core), token: coord(token), rules: origins.map((origin) => origin.rulePath),
  })));
}

try {
  for (const [tag, path] of [...configurations, ["wasm", join(dirname(wasmModule), "kfind_bg.wasm")]]) {
    const bytes = readFileSync(path);
    console.log(JSON.stringify({ artifact: tag, bytes: bytes.length, sha256: hash(bytes) }));
  }
  for (const [query, first] of cases) {
    for (const [separator, accepts] of separators) {
      for (const normalization of ["NFC", "NFD"]) {
        const input = `${first}${separator}말락 했다.\n`.normalize(normalization);
        const name = join(data, "small.txt");
        writeFileSync(name, input);
        const old = cli(baseline, query, input);
        const native = cli(candidate, query, input);
        assert.deepEqual(native, cli(candidate, query, undefined, name));
        const present = native.spans.some((span) => span.rules.some((rules) => rules.includes(suffixId)));
        assert.equal(present, accepts, [query, first, separator, normalization].join("|"));
        assert.deepEqual(native.spans, wasmSpans(input, query), [query, first, separator, normalization].join("|"));
        console.log(JSON.stringify({ query, first, separator, normalization, old, native }));
      }
    }
  }
  for (const normalization of ["NFC", "NFD"]) {
    const query = "n:파도 (v:들리다|n:소리)";
    const input = "파도가 들릴락\r\n말락 했다.\n파도의 소리를 들었다.\n파도가\n들릴락\n말락 했다.".normalize(normalization);
    const old = cli(baseline, query, input);
    const native = cli(candidate, query, input);
    assert.deepEqual(native.spans, wasmSpans(input, query));
    assert.equal(native.spans.length, 4);
    assert.deepEqual(native.spans.slice(2), old.spans);
    assert(native.spans[1].rules.some((rules) => rules.includes(suffixId)));
    console.log(JSON.stringify({ query, normalization, fixture: "grouped-cross-line-control", old, native }));
  }
  for (const normalization of ["NFC", "NFD"]) {
    for (const separator of [" ", "\n", "\r\n"]) {
      const padding = 256 - Buffer.byteLength(`락${separator}말락`.normalize(normalization));
      for (const [tail, expected] of [[" 했다.", true], ["하라고 말했다.", false]]) {
        const query = "v:들리다";
        const input = `파도가 들릴락${separator}${" ".repeat(padding)}말락${tail}`.normalize(normalization);
        const old = cli(baseline, query, input);
        const native = cli(candidate, query, input);
        assert.deepEqual(native.spans, wasmSpans(input, query));
        assert.equal(native.spans.some((span) => span.rules.some((rules) => rules.includes(suffixId))), expected);
        console.log(JSON.stringify({ query, normalization, separator, tail, padding,
          fixture: "bounded-morpheme-word-boundary", old, native }));
      }
    }
  }
  const fixture = readFileSync("data/fixtures/ud_morphology_cases.tsv", "utf8");
  const rows = fixture.trimEnd().split("\n").filter((row) => /^regression\.(alternating-rak|near-rieulrak)\./.test(row));
  for (const row of rows) {
    const [id, lemma, pos, , , , source] = row.split("\t");
    const query = `${pos === "verb" ? "v" : "n"}:${lemma}`;
    const old = cli(baseline, query, source);
    const next = cli(candidate, query, source);
    assert.deepEqual(next, old, id);
    console.log(JSON.stringify({ fixture: id, query, spans: next.spans, status: next.status,
      inputSha256: hash(source) }));
  }

  const dense = join(data, "dense.txt");
  writeFileSync(dense, "나는 길을 걸었다. 길을 걸었다.\n".repeat(262144));
  const denseLine = join(data, "dense-line.txt");
  writeFileSync(denseLine, ("길을 걸었다. ".repeat(16) + "\n").repeat(8192));
  const giant = join(data, "giant.txt");
  writeFileSync(giant, "나는 길을 걸었다. " + "일반 설명 ".repeat(1_000_000));
  const workloads = [
    ["natural", corpus, "v:걷다"],
    ["dense", dense, "v:걷다"],
    ["dense-line", denseLine, "v:걷다"],
    ["giant", giant, "v:걷다"],
  ];
  for (const [workload, path, query] of workloads) {
    const bytes = readFileSync(path);
    const inputSha256 = hash(bytes);
    let expected;
    for (let run = 0; run < 6; run++) {
      const ordered = run % 2 ? configurations.toReversed() : configurations;
      for (const [tag, binary] of ordered) {
        const start = performance.now();
        const measured = spawnSync("/usr/bin/time", ["-l", binary, ...common, "--count", "--", query, path], { encoding: "utf8" });
        const ms = performance.now() - start;
        assert.ifError(measured.error);
        assert.equal(measured.status, 0, measured.stderr);
        const count = Number(measured.stdout.trim());
        expected ??= count;
        assert.equal(count, expected, workload);
        const peakRssBytes = Number(measured.stderr.match(/(\d+)\s+maximum resident set size/)[1]);
        console.log(JSON.stringify({ workload, inputBytes: bytes.length, inputSha256, tag, run, ms, peakRssBytes, count }));
      }
    }
  }
} finally {
  engine.free();
  rmSync(data, { recursive: true, force: true });
}
