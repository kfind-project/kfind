import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [baseline, candidate, resources] = process.argv.slice(2);
assert(resources, "usage: node short-recovery-competitors.mjs BASELINE CANDIDATE RESOURCES");

const cases = [
  ["n:때", "먼지 떼가 창가에 붙을 ‹때› 창문을 닫는다."],
  ["n:때", "새 떼가 지나가는 것을 보았다."],
  ["n:때", "촬영용 대를 옆에 설치했다."],
  ["adv:좀", "짐을 ‹좀› 옮겨 주세요."],
  ["adv:좀", "점 세 개를 종이에 찍었다."],
  ["adv:좀", "잠이 깨면 먼저 얘기하자."],
  ["det:옛", "엿을 만드는 ‹옛› 방법을 배웠다."],
  ["det:옛", "옆 길로 빠지면 옷 가게가 보인다."],
  ["v:선택하다", "선택권이 있어서 두 번째 방법을 ‹선택했다›."],
  ["v:선택하다", "원고를 검토한 뒤 수정본을 채택했다."],
  ["v:없어지다", "눈이 녹자 자국이 ‹없어졌다›."],
  ["v:없어지다", "기온이 내려가 물웅덩이가 얼어붙었다."],
  ["n:치즈덮밥", "‹치즈덮밥을› 주문하고 치즈밥은 남겼다."],
  ["n:치즈덮밥", "치즈밥과 덮밥을 따로 주문했다."],
];

function goldAndSource(marked) {
  const parts = marked.split(/‹([^›]+)›/u);
  const gold = [];
  let offset = 0;
  for (const [index, part] of parts.entries()) {
    const end = offset + Buffer.byteLength(part);
    if (index % 2) gold.push([offset, end]);
    offset = end;
  }
  return { source: parts.join(""), gold };
}

function observed(binary, query, source) {
  const result = spawnSync(binary, ["--data-dir", resources, "--fuzzy", "--raw", "--json",
    "--no-pager", "--", query, "-"], { input: source, encoding: "utf8" });
  assert.ifError(result.error);
  assert([0, 1].includes(result.status), result.stderr);
  assert.equal(result.stderr, "");
  const lines = result.stdout.trim().split("\n").filter(Boolean).map(line => JSON.parse(line));
  return lines.flatMap(({ absolute_byte_offset: base, spans }) =>
    spans.map(({ token }) => [base + token.start, base + token.end]));
}

for (const [query, marked] of cases) {
  for (const normalization of ["NFC", "NFD"]) {
    const { source, gold } = goldAndSource(marked.normalize(normalization));
    const before = observed(baseline, query, source);
    const after = observed(candidate, query, source);
    console.log(JSON.stringify({ query, normalization, source, gold, before, after }));
  }
}
