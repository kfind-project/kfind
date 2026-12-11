import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [baseline, candidate, resources] = process.argv.slice(2);
assert(baseline && candidate && resources,
  "usage: node direct-particle-written-hosts.mjs BASELINE CANDIDATE RESOURCE_DIR");

// Mark the exact attached particle ranges. Unmarked spans are negative.
const gold = [
  ["j:는", "API‹는› 안정적이고 HTTP 은 확인했다."],
  ["j:는", "3‹은› 남기고 2‹는› 버렸다."],
  ["j:로", "foo_Bar‹로› pkg::Result‹로› 변환한다."],
  ["j:를", "HTTP‹를› 점검하고 100‹을› 요청했다."],
  ["j:에", "12.5kg‹에› 부품 무게를 더했다."],
  ["j:가", "v2‹가› 종료되고 버전3.0‹이› 남았다."],
  ["j:에서", "React‹에서› JSX를 사용한다."],
  ["j:는", "(API)‹는› 빠르고 “배”‹는› 달다."],
  ["j:를", '"HTTP"‹를› (자료)‹를› 점검했다.'],
  ["j:는", "데이터v2‹는› 남기고 API는Handler 로그를 치웠다."],
  ["j:는", "C++‹은› 지원하고 F#‹은› 검토했다."],
  ["j:는", "이 지표‹는› 3으로‹는› 설명하기 어렵다."],
  ["j:는", "권한는 (배)은 API 는 API)는 API는Handler"],
  ["j:는", "가상 또는 물리적 장치를 연결했다.", "lexical"],
  ["j:만", "하지만 친구‹만› 기억한다.", "lexical"],
];

function search(binary, profile, mode, query, text) {
  const args = ["--data-dir", resources, "--json", "--no-pager"];
  if (profile === "embedded") args.push("--embedded");
  if (mode !== "auto") args.push(`--${mode}`);
  const result = spawnSync(binary, [...args, "--", query, "-"], { input: text, encoding: "utf8" });
  assert.ifError(result.error);
  assert([0, 1].includes(result.status), result.stderr);
  return result.stdout.trim().split("\n").filter(Boolean)
    .flatMap((record) => JSON.parse(record).spans.map(({ core, token }) => [core, token]));
}

for (const profile of ["full-pos", "embedded"]) {
  for (const mode of ["raw", "auto", "text"]) {
    for (const normalization of ["NFC", "NFD"]) {
      for (const [query, marked, kind = "host"] of gold) {
        let text = "";
        const expected = [];
        for (const [index, value] of marked.normalize(normalization).split(/‹([^›]+)›/u).entries()) {
          if (index % 2) {
            const start = Buffer.byteLength(text);
            const range = { start, end: start + Buffer.byteLength(value) };
            expected.push([range, range]);
          }
          text += value;
        }
        const before = search(baseline, profile, mode, query, text);
        const after = search(candidate, profile, mode, query, text);
        if (kind === "host") assert.deepEqual(after, expected, `${query} ${text}`);
        console.log(JSON.stringify({ profile, mode, normalization, query, text, expected, before, after }));
      }
    }
  }
}
