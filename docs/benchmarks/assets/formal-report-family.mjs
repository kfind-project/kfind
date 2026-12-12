import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [baseline, candidate, resources] = process.argv.slice(2).map((path) => resolve(path));
assert(baseline && candidate && resources, "usage: formal-report-family.mjs BASELINE CANDIDATE RESOURCES");
const common = ["--data-dir", resources, "--raw", "--threads", "1", "--no-pager"];
const configurations = Object.entries({ baseline, candidate });
const sha256 = (value) => createHash("sha256").update(value).digest("hex");
const detailedFixtures = [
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
    const [id, lemma, pos, , , , text] = line.split("\t");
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
        assert.deepEqual(results[1], results[0], `${id} ${normalization} ${flags}`);
        console.log(JSON.stringify({ id, query, normalization, flags, diagnostic, status,
          outputSha256: sha256(output) }));
      }
    }
  }
}

const lines = [
  ["reports", "읽는답니까? 책을 읽으셨답시고 불을 켰다. 읽었답니다. 읽으시겠답니까? 읽는답시고 늦었다.\n"],
  ["other-suffixes", "천천히 읽다가 쉬었다. 책을 읽으며 배웠다. 신문을 읽으려고 가져왔다. 읽고는 기다렸다.\n"],
];
const folder = mkdtempSync(join(tmpdir(), "kfind-report-family-"));
try {
  const path = join(folder, "input.txt");
  for (const [workload, line] of lines) {
    const data = line.repeat(131072);
    writeFileSync(path, data);
    for (const flags of [[], ["--broad"]]) {
      let expected;
      for (let run = 0; run < 6; run++) {
        const ordered = run % 2 ? configurations.toReversed() : configurations;
        for (const [tag, binary] of ordered) {
          const started = performance.now();
          const measured = spawnSync("/usr/bin/time", ["-l", binary, ...common, ...flags,
            "--count", "--", "v:읽다", path], { encoding: "utf8" });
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
