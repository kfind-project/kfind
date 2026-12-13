import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [baseline, candidate, resources] = process.argv.slice(2, 5).map((path) => resolve(path));
const causal = process.argv[5] === "--causal";
assert(baseline && candidate && resources, "usage: formal-report-family.mjs BASELINE CANDIDATE RESOURCES [--causal] [--verify-only]");
const common = ["--data-dir", resources, "--raw", "--threads", "1", "--no-pager"];
const configurations = Object.entries({ baseline, candidate });
const sha256 = (value) => createHash("sha256").update(value).digest("hex");
const detailedFixtures = causal ? [
  ["data/fixtures/ud_morphology_cases.tsv", "regression.causal-nimankeum."],
] : [
  ["data/fixtures/casual_prefinal_span_cases.tsv", "formal-dap-"],
  ["data/fixtures/ud_morphology_cases.tsv", "regression.connective-dapsigo."],
];

for (const [tag, binary] of configurations) {
  console.log(JSON.stringify({ tag, binarySha256: sha256(readFileSync(binary)) }));
}
for (const resource of ["lexicon.bin", "morphology-component-compact.kfc", "predicates.enriched.tsv"]) {
  console.log(JSON.stringify({ resource, sha256: sha256(readFileSync(join(resources, resource))) }));
}
for (const [path, prefix] of detailedFixtures) {
  const fixture = readFileSync(path, "utf8");
  console.log(JSON.stringify({ fixture: path, sha256: sha256(fixture) }));
  for (const line of fixture.trimEnd().split("\n").filter((row) => row.startsWith(prefix))) {
    const [id, lemma, pos, , start, end, text] = line.split("\t");
    const query = `${pos === "adjective" ? "adj" : "v"}:${lemma}`;
    for (const normalization of ["NFC", "NFD"]) {
      for (const flags of [[], ["--broad"], ["--exact"]]) {
        const results = configurations.map(([, binary]) => {
          const run = spawnSync(binary, [...common, ...flags, "--json", "--", query, "-"], {
            input: text.normalize(normalization), encoding: "utf8",
          });
          assert.ifError(run.error);
          assert([0, 1].includes(run.status), run.stderr);
          return { output: run.stdout, diagnostic: run.stderr, status: run.status };
        });
        const { output, diagnostic, status } = results[0];
        const target = Buffer.from(text).subarray(Number(start), Number(end)).toString();
        if (causal && pos === "verb" && /느니만[큼치]$/.test(target) &&
            (lemma.charCodeAt(lemma.length - 2) - 0xac00) % 28 === 8) {
          const bytes = value => Buffer.byteLength(value.normalize(normalization));
          const offset = bytes(Buffer.from(text).subarray(0, Number(start)).toString());
          const core = { start: offset, end: offset + bytes(target.slice(0, -4)) };
          assert.equal(results[1].status, 0);
          assert.equal(results[1].diagnostic, "");
          const spans = JSON.parse(results[1].output).spans;
          assert.deepEqual(spans.map(span => [span.core, span.token]),
            [[core, { start: offset, end: offset + bytes(target) }]], id);
          assert(spans[0].origins.some(origin => origin.rules.includes("ending.causal-nimankeum")));
          assert.notDeepEqual(results[1], results[0], id);
        } else {
          assert.deepEqual(results[1], results[0], `${id} ${normalization} ${flags}`);
        }
        console.log(JSON.stringify({ id, query, normalization, flags, diagnostic, status,
          outputSha256: sha256(output), candidateOutputSha256: sha256(results[1].output) }));
      }
    }
  }
}

if (causal) {
  const lemmas = new Set();
  for (const path of ["data/lexicon/predicates.tsv", "data/enriched/predicates.tsv"]) {
    const fixture = readFileSync(path, "utf8");
    console.log(JSON.stringify({ fixture: path, sha256: sha256(fixture) }));
    for (const row of fixture.trimEnd().split("\n").slice(1)) {
      const [lemma, pos] = row.split("\t");
      if (pos === "VV" && (lemma.charCodeAt(lemma.length - 2) - 0xac00) % 28 === 8) {
        lemmas.add(lemma);
      }
    }
  }
  for (const lemma of lemmas) {
    const stem = lemma.slice(0, -2) + String.fromCharCode(lemma.charCodeAt(lemma.length - 2) - 8);
    const forms = ["느니만큼", "느니만치", "니만큼", "니만치", "느니만"].map(suffix => stem + suffix);
    const input = forms.map(form => form + ".\n").join("");
    const rows = configurations.map(([, binary]) => {
      const result = spawnSync(binary, [...common, "--json", "--", lemma, "-"], { input, encoding: "utf8" });
      assert.ifError(result.error);
      assert.equal(result.status, 0, result.stderr);
      assert.equal(result.stderr, "");
      const records = forms.map(() => []);
      for (const row of result.stdout.trimEnd().split("\n")) {
        const record = JSON.parse(row);
        records[record.line - 1].push(...record.spans);
      }
      return records;
    });
    const lengths = rows.map(records => records.map(spans => spans.map(span =>
      [span.core.start, span.core.end, span.token.start, span.token.end])));
    assert.deepEqual(lengths[1], forms.map(form =>
      [[0, Buffer.byteLength(stem), 0, Buffer.byteLength(form)]]), lemma);
    assert.deepEqual(lengths[1].slice(2), lengths[0].slice(2), lemma);
    console.log(JSON.stringify({ lemma, lengths }));
  }
}

if (process.argv.includes("--verify-only")) process.exit(0);
const lines = causal ? [
  ["causal", "잘 아느니만큼 신중하자. 잘 아니만치 말을 아꼈다. 이미 알았으니만큼 준비하자.\n"],
  ["other-suffixes", "잘 알아서 준비했다. 이미 알고 있었다. 알면 알려 줘.\n"],
] : [
  ["reports", "읽는답니까? 책을 읽으셨답시고 불을 켰다. 읽었답니다. 읽으시겠답니까? 읽는답시고 늦었다.\n"],
  ["other-suffixes", "천천히 읽다가 쉬었다. 책을 읽으며 배웠다. 신문을 읽으려고 가져왔다. 읽고는 기다렸다.\n"],
];
const folder = mkdtempSync(join(tmpdir(), "kfind-report-family-"));
try {
  const path = join(folder, "input.txt");
  for (const [workload, line] of lines) {
    const data = line.repeat(causal ? 8192 : 131072);
    writeFileSync(path, data);
    for (const flags of [[], ["--broad"]]) {
      let expected;
      for (let run = 0; run < 6; run++) {
        const ordered = run % 2 ? configurations.toReversed() : configurations;
        for (const [tag, binary] of ordered) {
          const started = performance.now();
          const measured = spawnSync("/usr/bin/time", ["-l", binary, ...common, ...flags,
            "--count", "--", causal ? "v:알다" : "v:읽다", path], { encoding: "utf8" });
          const elapsedMs = performance.now() - started;
          assert.ifError(measured.error);
          assert.equal(measured.status, 0, measured.stderr);
          expected ??= measured.stdout;
          assert.equal(measured.stdout, expected, `${workload} ${flags} ${tag}`);
          const peakRssBytes = Number(measured.stderr.match(/(\d+)\s+maximum resident set size/)[1]);
          console.log(JSON.stringify({ workload, tag, flags, run, elapsedMs, peakRssBytes,
            status: measured.status, count: Number(expected), inputBytes: Buffer.byteLength(data),
            inputSha256: sha256(data) }));
        }
      }
    }
  }
} finally {
  rmSync(folder, { recursive: true, force: true });
}
