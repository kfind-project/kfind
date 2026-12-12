import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

const [baseline, candidate, wasmModule, resources] = process.argv.slice(2).map((path) => resolve(path));
assert(resources, "usage: dependent-contraction-completeness.mjs BASELINE CANDIDATE WASM_JS RESOURCES");
const sha256 = (value) => createHash("sha256").update(value).digest("hex");
const natives = Object.entries({ baseline, candidate });
const readResource = (name) => readFileSync(join(resources, name));
const fullPos = readResource("lexicon.bin");
const component = readResource("morphology-component-compact.kfc");
const enriched = readResource("predicates.enriched.tsv");
const { Kfind } = createRequire(import.meta.url)(wasmModule);
const engine = Kfind.withFullPos(fullPos, component);
engine.installSearchResource("enrichedPredicates", enriched);
const cliOptions = ["--data-dir", resources, "--raw", "--threads", "1", "--no-pager"];
for (const [tag, path] of [...natives, ["wasm", join(dirname(wasmModule), "kfind_bg.wasm")]]) {
  console.log(JSON.stringify({ artifact: tag, sha256: sha256(readFileSync(path)) }));
}

function nativeSearch(binary, input, query) {
  const run = spawnSync(binary, [...cliOptions, "--json", "--", query, "-"], { input, encoding: "utf8" });
  assert.ifError(run.error);
  const spans = run.stdout.trim().split("\n").filter(Boolean).flatMap((line) => {
    const { absolute_byte_offset: offset, spans } = JSON.parse(line);
    return spans.map(({ core, token, origins }) => ({
      core: [offset + core.start, offset + core.end],
      token: [offset + token.start, offset + token.end],
      rules: origins.map((origin) => origin.rules),
    }));
  });
  return { spans, status: run.status, diagnostic: run.stderr };
}

const cases = [
  ["regular", (clause) => `읽은 ${clause}`, 1, false],
  ["long-gap", (clause) => `읽은${" ".repeat(300)}${clause}`, 0, true],
  ["long-token", (clause) => `${"가".repeat(512)}는 ${clause}`, 0, true],
  ["sentence-boundary", (clause) => `읽은. ${clause}`, 0, false],
  ["retained-match", (clause) => `읽은${" ".repeat(300)}${clause}\n읽은 ${clause}`, 1, true],
];
for (const query of ["n:것", "n:거"]) {
  const matcher = engine.compile(query, { normalization: "canonical" });
  for (const clause of ["건 맞다.", "걸 보았다."]) {
    for (const normalization of ["NFC", "NFD"]) {
      for (const [id, makeInput, count, partial] of cases) {
        const input = makeInput(clause).normalize(normalization);
        const a = nativeSearch(baseline, input, query);
        const b = nativeSearch(candidate, input, query);
        assert.equal(a.status, count ? 0 : 1, id);
        assert.equal(b.status, partial ? 2 : a.status, id);
        assert.equal(b.diagnostic.includes("partial"), partial, id);
        assert.deepEqual(b.spans, a.spans, id);
        assert.equal(b.spans.length, count, id);

        const raw = matcher.findAllWithDiagnostics(input);
        const detailed = engine.search(input, query, { scope: "raw", details: true });
        assert.equal(raw.structuralVerificationIncomplete, partial, id);
        assert.equal(detailed.progress.verification, partial ? "partial" : "complete", id);
        const byteOffset = (offset) => Buffer.byteLength(input.slice(0, offset));
        const coordinates = ({ start, end }) => [byteOffset(start), byteOffset(end)];
        for (const result of [raw, detailed]) {
          const spans = result.matches.flatMap(({ atoms }) => atoms.map(({ core, token, origins }) => ({
            core: coordinates(core), token: coordinates(token), rules: origins.map((origin) => origin.rulePath),
          })));
          assert.deepEqual(spans, b.spans, id);
        }
        console.log(JSON.stringify({ id, query, normalization, clause, spans: b.spans,
          baselineStatus: a.status, candidateStatus: b.status, wasmPartial: partial }));
      }
    }
  }
  matcher.free();
}
engine.free();

const folder = mkdtempSync(join(tmpdir(), "kfind-dependent-contraction-"));
try {
  const content = "읽은 건 맞고 걸 보았다. 쓴 건 읽었다.\n".repeat(131072);
  const input = join(folder, "input.txt");
  writeFileSync(input, content);
  for (let run = 0; run < 6; run++) {
    for (const [tag, binary] of run % 2 ? natives.toReversed() : natives) {
      const started = performance.now();
      const measured = spawnSync("/usr/bin/time", ["-l", binary, ...cliOptions, "--count", "--", "n:것", input], { encoding: "utf8" });
      const elapsedMs = performance.now() - started;
      assert.ifError(measured.error);
      assert.equal(measured.status, 0, measured.stderr);
      assert.equal(measured.stdout.trim(), "131072");
      const peakRssBytes = Number(measured.stderr.match(/(\d+)\s+maximum resident set size/)[1]);
      console.log(JSON.stringify({ tag, run, elapsedMs, peakRssBytes, count: 131072,
        inputBytes: Buffer.byteLength(content), inputSha256: sha256(content) }));
    }
  }
} finally {
  rmSync(folder, { recursive: true, force: true });
}
