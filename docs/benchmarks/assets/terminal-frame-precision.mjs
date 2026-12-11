import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

const [baseline, candidate, resources, contract = "historical"] = process.argv.slice(2);
assert(baseline && candidate && resources,
  "usage: node terminal-frame-precision.mjs BASELINE CANDIDATE RESOURCE_DIR [historical|same-contract]");
assert(["historical", "same-contract"].includes(contract));
const target = "특정했다";
const sentences = [
  "검사관이 장비에서 고장이 난 부위를 특정했다.",
  "장비가 언제부터 정상적으로 작동하지 않았는지 확인하기 위해 현장에 파견된 검사관이 여러 차례 시험을 거쳐 장비에서 고장이 난 부위를 특정했다.",
  "검사관은 담당자가 일주일 동안 현장에서 반복해서 작성한 보고서의 부록에 정리된 측정값을 확인하고, 소음이 언제부터 커졌는지를 설명한 동료의 진술 및 이전 검사에서 놓친 부분을 대조한 뒤 장비에서 고장이 난 부위를 특정했다.",
  "검사관은 담당자가 일주일 동안 현장에서 반복해서 작성한 보고서의 부록에 정리된 측정값을 확인하고, 현장 책임자가 “이상 소음은 야간 점검을 마치기 직전에 들렸습니다”라고 진술한 내용 및 이전 검사에서 놓친 부분을 대조한 뒤 고장이 난 부위를 특정했다.",
  "검사관은 동료가 전날 전달한 보고서와 팀장이 교대 근무자에게 설명한 점검 절차가 서로 달라 현장에서 직접 재현했던 고장과 정비 담당자가 여러 차례 검사했는데도 발견하지 못했다는 문제를 다시 확인하고, 마지막 점검 과정에서도 비슷한 현상이 반복되는지 확인한 뒤 시험 중 고장이 난 부위를 특정했다.",
];

function search(binary, query, input, recovery) {
  const options = ["--data-dir", resolve(resources), "--raw", "--precise", "--json",
    "--explain", "match"];
  if (recovery) options.push("--fuzzy");
  const result = spawnSync(resolve(binary), [...options, "--", query, "-"], {
    input,
    encoding: "utf8",
  });
  assert.ifError(result.error);
  assert([0, 1, 2].includes(result.status), result.stderr);
  const hits = result.stdout.trim().split("\n").filter(Boolean)
    .flatMap((line) => {
      const row = JSON.parse(line);
      return row.spans.map(({ core, token, surface }) => ({
        core: [row.absolute_byte_offset + core.start, row.absolute_byte_offset + core.end],
        token: [row.absolute_byte_offset + token.start, row.absolute_byte_offset + token.end],
        surface,
      }));
    });
  return { status: result.status, diagnostic: result.stderr.trim(), hits };
}

for (const sentence of sentences) {
  for (const normalization of ["NFC", "NFD"]) {
    const input = sentence.normalize(normalization);
    const surface = target.normalize(normalization);
    const offset = input.lastIndexOf(surface);
    const start = Buffer.byteLength(input.slice(0, offset));
    const end = start + Buffer.byteLength(surface);
    const coreEnd = start + Buffer.byteLength("특정했".normalize(normalization));
    for (const recovery of [false, true]) {
      for (const query of ["v:특정하다", "adj:특정하다"]) {
        const before = search(baseline, query, input, recovery);
        const after = search(candidate, query, input, recovery);
        const cases = [...sentence].length;
        const expected = query.startsWith("v:")
          ? [{ core: [start, coreEnd], token: [start, end], surface }]
          : [];
        if (contract === "same-contract" || cases <= 128) assert.deepEqual(before, after);
        else assert.match(before.diagnostic, /verification-limit/u);
        assert.equal(after.diagnostic, "");
        assert.deepEqual(after.hits, expected);
        console.log(JSON.stringify({ scalars: cases, normalization, recovery, query, before, after }));
      }
    }
  }
}
