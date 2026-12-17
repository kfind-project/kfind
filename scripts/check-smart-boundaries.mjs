import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [cli, data] = process.argv.slice(2);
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
