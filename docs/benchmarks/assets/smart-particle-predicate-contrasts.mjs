import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [baseline, candidate, resources] = process.argv.slice(2);
assert(resources, "usage: node smart-particle-predicate-contrasts.mjs BASELINE CANDIDATE RESOURCES");

const cases = [
  ["j:는", "같은 길을 걷는다."],
  ["j:는", "나오는 사람이 있다."],
  ["j:는", "먹‹은› 색이 진하다."],
  ["j:는", "‘같’‹은› 관형형의 앞부분이다."],
  ["j:는", "사람 또는 사물"],
  ["j:는", "‘또’‹는› 두 번째 항목의 제목이다."],
  ["j:는", "API‹는› 응답한다."],
  ["j:만", "하지만 곧 돌아왔다."],
  ["j:만", "‘하지만’‹만› 빼자."],
  ["j:만", "하지‹만› 유난히 차가웠다."],
  ["v:알다", "그는 집에 안 갔다."],
  ["v:알다", "그는 진실을 ‹안› 사람이다."],
  ["v:알다", "같은 실패를 안 하기 위해"],
  ["v:폐기하다", "어려운 상황이 오더라도 포기하지 않겠다고 말했다."],
  ["v:포기하다", "이름을 표기하지 말아 주세요."],
];

function run(binary, query, source, options) {
  const result = spawnSync(binary, ["--data-dir", resources, "--json", "--no-pager",
    ...options, "--", query, "-"], { input: source, encoding: "utf8" });
  assert.ifError(result.error);
  assert([0, 1].includes(result.status), result.stderr);
  assert.equal(result.stderr, "");
  return result.stdout.trim().split("\n").filter(Boolean).flatMap(line => {
    const { absolute_byte_offset: base, spans } = JSON.parse(line);
    return spans.map(({ core, token }) => ({
      core: [base + core.start, base + core.end],
      token: [base + token.start, base + token.end],
    }));
  });
}

for (const [query, marked] of cases) {
  for (const normalization of ["NFC", "NFD"]) {
    const parts = marked.normalize(normalization).split(/‹([^›]+)›/u);
    let offset = 0;
    const gold = [];
    for (const [index, part] of parts.entries()) {
      const end = offset + Buffer.byteLength(part);
      if (index % 2) gold.push([offset, end]);
      offset = end;
    }
    const source = parts.join("");
    for (const [profile, resourceOption] of [["full-pos", []], ["embedded", ["--embedded"]]]) {
      for (const [policy, policyOption] of [["smart", []], ["precise", ["--precise"]],
        ["fuzzy", ["--fuzzy"]], ["combined", ["--fuzzy", "--precise"]]]) {
        for (const [mode, scopeOption] of [["raw", ["--raw"]], ["auto", []], ["text", ["--text"]]]) {
          const options = [...resourceOption, ...policyOption, ...scopeOption];
          const before = run(baseline, query, source, options);
          const after = run(candidate, query, source, options);
          const cores = after.map(match => match.core);
          assert(gold.every(range => cores.some(core => core[0] === range[0] && core[1] === range[1])),
            `${query} lost an expected range in ${source}`);
          if (marked.startsWith("같은 길") || query === "v:폐기하다" || query === "v:포기하다") {
            assert.deepEqual(after, [], `${query} returned an excluded analysis in ${source}`);
          }
          console.log(JSON.stringify({ query, source, normalization, profile, policy, mode,
            gold, before, after }));
        }
      }
    }
  }
}
