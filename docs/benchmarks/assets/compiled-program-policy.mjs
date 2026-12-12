import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [baseline, candidate, resources] = process.argv.slice(2).map((path) => resolve(path));
assert(candidate && baseline && resources, "usage: compiled-program-policy.mjs BASELINE CANDIDATE RESOURCES");

const sha256 = (value) => createHash("sha256").update(value).digest("hex");
const variants = Object.entries({ baseline, candidate });
const cases = [
  { id: "smart-topic-object", query: "pro:나", policy: [] },
  { id: "broad-topic-object", query: "pro:나", policy: ["--broad"] },
  { id: "smart-attributive", query: "pro:우리", policy: [] },
  { id: "smart-possibility", query: "v:있다", policy: [] },
  { id: "smart-saisiot", query: "n:고기", policy: [] },
  { id: "startup", query: "pro:나", policy: [], empty: true },
];
const line = "난 집에 간다. 날 보고 웃는다. 울 학교다. 담임은 전화를 받았다. 넌 사진을 보니? 널 데려간다. 받을 수 있도록 정리한다. 그 자리에 있도록 하세요. 고깃값이 올랐다.\n";
const detailQueries = ["pro:나", "pro:너", "pro:저", "pro:우리", "있다", "adj:있다", "v:있다", "n:고기", "pro:나 v:보다"];
const workdir = mkdtempSync(join(tmpdir(), "kfind-program-policy-"));
const common = ["--data-dir", resources, "--raw", "--threads", "1", "--no-pager"];

try {
  for (const [tag, binary] of variants) {
    console.log(JSON.stringify({ tag, binarySha256: sha256(readFileSync(binary)) }));
  }
  for (const resource of ["lexicon.bin", "morphology-component-compact.kfc", "predicates.enriched.tsv"]) {
    console.log(JSON.stringify({ resource, sha256: sha256(readFileSync(join(resources, resource))) }));
  }

  for (const [normalization, input] of [["NFC", line.normalize("NFC")], ["NFD", line.normalize("NFD")]]) {
    for (const policy of [[], ["--broad"], ["--exact"]]) {
      for (const query of detailQueries) {
        const results = variants.map(([, binary]) => {
          const run = spawnSync(binary, [...common, ...policy, "--json", "--", query, "-"], { input });
          assert.ifError(run.error);
          assert([0, 1].includes(run.status), run.stderr.toString());
          return { status: run.status, detail: run.stdout.toString(), diagnostic: run.stderr.toString() };
        });
        assert.deepEqual(results[1], results[0], `${normalization} ${policy} ${query}`);
        const { status, detail, diagnostic } = results[0];
        const spans = detail.trim().split("\n").filter(Boolean)
          .reduce((count, row) => count + JSON.parse(row).spans.length, 0);
        console.log(JSON.stringify({ normalization, policy, query, status, spans, diagnostic,
          outputSha256: sha256(detail) }));
      }
    }
  }

  for (const test of cases) {
    const input = join(workdir, "input.txt");
    const content = test.empty ? "" : line.repeat(131072);
    writeFileSync(input, content);
    let expected;
    for (let run = 0; run < 6; run++) {
      const ordered = run % 2 ? variants.toReversed() : variants;
      for (const [tag, binary] of ordered) {
        const options = [binary, ...common, ...test.policy, "--count", "--", test.query, input];
        const started = performance.now();
        const measured = spawnSync("/usr/bin/time", ["-l", ...options], { encoding: "utf8" });
        const elapsedMs = performance.now() - started;
        assert.ifError(measured.error);
        assert.equal(measured.status, test.empty ? 1 : 0, measured.stderr);
        const peakRssBytes = Number(measured.stderr.match(/(\d+)\s+maximum resident set size/)[1]);
        const footprintBytes = Number(measured.stderr.match(/(\d+)\s+peak memory footprint/)[1]);
        const result = { status: measured.status, count: measured.stdout.trim() };
        expected ??= result;
        assert.deepEqual(result, expected, `${test.id} ${tag}`);
        console.log(JSON.stringify({ workload: test.id, query: test.query, policy: test.policy,
          inputBytes: Buffer.byteLength(content), inputSha256: sha256(content), tag, run, elapsedMs,
          peakRssBytes, footprintBytes, ...result }));
      }
    }
  }
} finally {
  rmSync(workdir, { recursive: true, force: true });
}
