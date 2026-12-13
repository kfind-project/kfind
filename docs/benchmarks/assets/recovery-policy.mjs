import assert from "node:assert/strict";
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";

const [runner, resources, trace] = process.argv.slice(2);
const inputs = readFileSync(join(trace, "targets.jsonl"), "utf8").trim().split("\n")
  .map(JSON.parse).filter(row => row.id.endsWith("/original"));
const controls = [
  ["항상", "생산성 향상 계획"], ["다시", "도시 개발 계획"],
  ["지금", "지급 기한"], ["제일", "재일 동포"],
  ["현재", "현제는 어진 임금이다."],
].map(([query, text]) => ({ id: query, query, text, pos: "adverb", expected: false }));
const directory = mkdtempSync(join(tmpdir(), "competition-"));
try {
  const fixture = join(directory, "targets.jsonl");
  const output = join(directory, "result.json");
  const cases = inputs.concat(controls);
  writeFileSync(fixture, cases.map(row => JSON.stringify(row)).join("\n") + "\n");
  function scan(mode) {
    execFileSync(runner, ["robustness", "full-pos", "exploratory", fixture, output, mode], {
      env: { ...process.env, KFIND_FULL_POS_LEXICON: join(resources, "lexicon.bin"),
        KFIND_ENRICHED_PREDICATES: join(resources, "predicates.enriched.tsv"),
        KFIND_COMPONENT_RESOURCE: join(resources, "morphology-component-compact.kfc") },
    });
    const rows = JSON.parse(readFileSync(output, "utf8")).results;
    assert.deepEqual(rows.map(row => row.id), cases.map(row => row.id));
    return rows;
  }
  const standard = scan("trace");
  const relaxed = scan("ablate-source");
  for (const policy of ["default", "adverb", "all"]) {
    let hits = 0, extra = 0;
    const falsePositives = [];
    for (const [index, row] of cases.entries()) {
      const spans = new Set(standard[index].spans.map(s => s.byte_start + ":" + s.byte_end));
      for (const { span, edit_cost } of relaxed[index].recoveries) {
        if (policy === "all" || (policy === "adverb" && row.pos === "adverb"
          && row.query.length >= 2 && edit_cost === 1)) {
          spans.add(span.byte_start + ":" + span.byte_end);
        }
      }
      if (row.expected) {
        hits += Number(spans.delete(row.gold_byte_start + ":" + row.gold_byte_end));
        extra += spans.size;
      } else if (spans.size) falsePositives.push(row.query);
    }
    console.log({ policy, targets: inputs.length, hits, extra, falsePositives });
  }
} finally {
  rmSync(directory, { recursive: true, force: true });
}
