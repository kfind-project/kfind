import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [binary, resources] = process.argv.slice(2);
assert(binary && resources, "usage: node particle-recovery.mjs KFIND RESOURCE_DIR");
const cases = [
  ["준호", "준호", "에께", [["준호에께", "준호에게"]]],
  ["과학자", "과학자", "에께", [["과학자에께", "과학자에게"]]],
  ["안내소", "안내소", "에셔", [["안내소에"], ["안내소에셔", "안내소에서"]]],
  ["쇼핑백", "쇼핑배", "를", [["쇼핑배를", "쇼핑백을"]]],
  ["노트북", "노트부", "는", [["노트부는", "노트북은"]]],
  ["자전거", "자전건", "은", [["자전건은", "자전거는"]]],
  ["도서관", "도서과", "를", [["도서과를", "도서관을"]]],
  ["사진", "사지", "는", []],
  ["나", "나", "에께", []],
  ["도서관", "도서과", "가", []],
  ["학교", "학교", "고", [["학교"]]],
  ["쇼핑백", "쇼핑백", "을", [["쇼핑백을"]]],
];
let observations = 0;
for (const [query, host, tail, expected] of cases) {
  for (const form of ["NFC", "NFD"]) {
    for (const options of [[], ["--precise"]]) {
      const prefix = "🙂 ";
      const input = (prefix + host + tail + ".").normalize(form);
      const result = spawnSync(binary, ["--raw", "--data-dir", resources, "--json", "--fuzzy",
        "--no-pager", ...options, "--", query, "-"], { input, encoding: "utf8" });
      assert.ifError(result.error);
      const label = [input, query, form, ...options].join(" ");
      assert.equal(result.status, expected.length ? 0 : 1, label);
      assert.equal(result.stderr, "", label);
      const actual = result.stdout.trim().split("\n").filter(Boolean).flatMap(line => {
        const { spans, absolute_byte_offset: offset } = JSON.parse(line);
        return spans.map(({ core, token, recoveries }) =>
          [offset + core.start, offset + core.end, offset + token.start, offset + token.end,
            recoveries?.[0]?.corrected]);
      });
      const start = Buffer.byteLength(prefix);
      const end = text => start + Buffer.byteLength(text.normalize(form));
      assert.deepEqual(actual, expected.map(([token, corrected]) =>
        [start, end(host), start, end(token), corrected]), label);
      observations++;
    }
  }
}
console.log(JSON.stringify({ observations }));
