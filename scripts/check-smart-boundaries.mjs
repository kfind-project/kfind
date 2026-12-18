import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [cli, data] = process.argv.slice(2);
// 완성형과 자모 분해형의 어절 전체가 같은 정규화 예산에 들어간다.
for (const form of ["NFC", "NFD"]) {
  for (const length of [39, 64, 65]) {
    const text = ("각".repeat(length - 5) + "복지가족부").normalize(form);
    const result = spawnSync(
      cli,
      ["--raw", "--json", "--data-dir", data, "v:가다"],
      {
        input: text,
        encoding: "utf8",
      },
    );
    assert.equal(result.stdout, "");
    assert.equal(result.status, length > 64 ? 2 : 1, form + length);
    if (length > 64) assert.match(result.stderr, /: partial\s*$/);
  }
}
for (const [query, text, expected] of [
  ["v:하다", "공부를 했다", [[10, 16]]],
  ["v:하다", "공부했다", []],
  ["v:하다", "행복했다", []],
  [
    "n:숙제 v:하다",
    "숙제를 했다",
    [
      [0, 9],
      [10, 16],
    ],
  ],
  ["v:걷다", "돈을 걸었다", [[7, 16]]],
  ["v:걷다", "길을 걸었다", [[7, 16]]],
  ["v:걷다", "돈을 걸다", []],
  ["v:나다", "나는 학생이다", [[0, 6]]],
  ["v:날다", "나는 학생이다", [[0, 6]]],
  ["v:나다", "나는 새다", [[0, 6]]],
  ["v:날다", "나는 듯하다", [[0, 6]]],
  ["v:대다", "대가리 하나", [[0, 9]]],
  ["v:가다", "대가리 하나", [[3, 9]]],
  [
    "v:살다",
    "고단한 삶을 살았다",
    [
      [10, 16],
      [17, 26],
    ],
  ],
  ["v:세다", "주세요", []],
  ["n:세", "내세우는", []],
  ["n:기", "자기를", []],
  ["v:나다", "나는 듯하다", [[0, 6]]],
  ["v:날다", "나는 새다", [[0, 6]]],
  ["v:하다", "한 거잖아요", [[0, 3]]],
  ["v:되다", "의사가 됐다", [[10, 16]]],
  ["v:되다", "승인됐다", []],
]) {
  const result = spawnSync(
    cli,
    ["--raw", "--json", "--data-dir", data, query],
    { input: text, encoding: "utf8" },
  );
  assert.equal(result.status, expected.length ? 0 : 1, text + result.stderr);
  const spans = result.stdout
    .trim()
    .split("\n")
    .filter(Boolean)
    .flatMap((line) =>
      JSON.parse(line).spans.map(({ token }) => [token.start, token.end]),
    );
  assert.deepEqual(spans, expected, query + " " + text);
}

const fuzzy = spawnSync(
  cli,
  ["--raw", "--json", "--data-dir", data, "--fuzzy", "v:걷다"],
  { input: "돈을 걸다\n돈을 걸었다", encoding: "utf8" },
);
assert.equal(fuzzy.status, 0, fuzzy.stderr);
const [edited, original] = fuzzy.stdout.trim().split("\n").map(JSON.parse);
assert.deepEqual(
  edited.spans.map((s) => s.token),
  [{ start: 7, end: 13 }],
);
const [edit] = edited.spans[0].recoveries;
assert.equal(edit.corrected, "걷다");
assert.equal(edit.rule, "hangul-typo.replace-jamo");
assert.deepEqual(edit.absolute_source_edits, [{ start: 7, end: 10 }]);
assert.deepEqual(
  original.spans.map((s) => s.token),
  [{ start: 7, end: 16 }],
);
assert.equal(original.spans[0].recoveries?.length ?? 0, 0);

for (const [query, source, start, observed, corrected] of [
  ["v:보다", "봣을때", 0, "봣을", "봤을"],
  ["v:오다", "왓을때", 0, "왓을", "왔을"],
  ["v:보다", "먹어봣는데", 6, "봣는데", "봤는데"],
  ["v:보다", "읽어봣는데", 6, "봣는데", "봤는데"],
]) {
  for (const mode of ["--fuzzy", "--fuzzy-recall"]) {
    for (const form of ["NFC", "NFD"]) {
      const prefix = Buffer.from(source)
        .subarray(0, start)
        .toString()
        .normalize(form);
      const at = Buffer.byteLength(prefix);
      const result = spawnSync(
        cli,
        ["--raw", "--json", "--data-dir", data, mode, query],
        {
          input: source.normalize(form),
          encoding: "utf8",
        },
      );
      assert.equal(result.status, 0, source + result.stderr);
      const { spans } = JSON.parse(result.stdout);
      assert.deepEqual(
        spans.map((s) => s.token),
        [{ start: at, end: at + Buffer.byteLength(observed.normalize(form)) }],
      );
      const [repair] = spans[0].recoveries;
      assert.equal(repair.corrected, corrected);
      assert.deepEqual(repair.absolute_source_edits, [
        { start: at, end: at + Buffer.byteLength(observed[0].normalize(form)) },
      ]);
    }
  }
}

for (const mode of ["--fuzzy", "--fuzzy-recall"]) {
  const result = spawnSync(
    cli,
    ["--raw", "--json", "--data-dir", data, mode, "v:보다"],
    {
      input: "X봣는데 봣을X 봣을사람",
      encoding: "utf8",
    },
  );
  assert.equal(result.status, 1, result.stdout + result.stderr);
}
