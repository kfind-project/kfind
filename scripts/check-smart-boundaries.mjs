import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [cli, data] = process.argv.slice(2);
// '건'의 선행 관형형 검증은 이웃의 정규화 길이에 따라 완료 여부를 결정한다.
for (const length of [28, 29, 64, 65]) {
  for (const form of ["NFC", "NFD"]) {
    const input = "각".repeat(length).normalize(form) + " 건 좋다.";
    const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, "n:것"], {
      input, encoding: "utf8",
    });
    assert.equal(result.stdout, "");
    assert.equal(result.status, length > 64 ? 2 : 1, form + length);
    if (length > 64) assert.match(result.stderr, /: partial\s*$/);
  }
}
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
  ["v:보다", "영화를 봤을 때 웃었다.", [[10, 16]]],
  ["v:오다", "집에 왔을 때 비가 내렸다.", [[7, 13]]],
  ["v:보다", "사과를 먹어 봤는데 맛있었다.", [[17, 26]]],
  ["v:보다", "책을 읽어 봤는데 재미있었다.", [[14, 23]]],
  ["adj:낫다", "병이 낫게 하려면 쉬어야 한다.", [[7, 13]]],
  ["v:하다", "나는 할 수 있다.", [[7, 10]]],
  ["adj:있다", "나는 할 수 있다.", [[15, 21]]],
  ["v:먹다", "저도 먹을 수 있어요.", [[7, 13]]],
  ["adj:있다", "저도 먹을 수 있어요.", [[18, 27]]],
  ["n:분야", "어느 분야에서든 배울 수 있다.", [[7, 22]]],
  ["n:학교", "학교에서든지 집에서든지 공부한다.", [[0, 18]]],
  ["n:집", "학교에서든지 집에서든지 공부한다.", [[19, 34]]],
  ["v:들다", "짐을 든 사람이 학교에서든 집에서든 쉬었다.", [[7, 10]]],
  ["n:역사", "역사까지를 다뤘다.", [[0, 15]]],
  ["n:선택", "선택까지를 기록했다.", [[0, 15]]],
  ["n:중반", "중반까지가 중요하다.", [[0, 15]]],
  ["n:고통", "고통만큼이나 큰 고통을 겪었다.", [[0, 18], [23, 32]]],
  ["n:열정", "열정만큼이나 노력이 중요하다.", [[0, 18]]],
  ["n:원작", "원작만큼의 감동을 받았다.", [[0, 15]]],
  ["v:관하다", "그 일에 관해선 아는 게 없다.", [[11, 20]]],
  ["v:받다", "받아선 안 된다.", [[0, 9]]],
  ["v:따라가다", "따라가자니 힘들다.", [[0, 15]]],
  ["따라가다", "따라가자니 힘들다.", [[0, 15]]],
  ["v:읽다", "읽자니 읽자니까", [[0, 9], [10, 22]]],
  ["v:먹다", "먹자니".normalize("NFD"), [[0, 21]]],
  ["v:먹다", "먹" + "자니".normalize("NFD"), [[0, 15]]],
  ["adj:작다", "작자니", []],
  ["n:노동자", "노동자니까", [[0, 9]]],
  ["pro:나", "나와선 안 된다.", []],
  ["pro:나", "나와선 안 된다.".normalize("NFD"), []],
  ["pro:나", "나와" + "선".normalize("NFD") + " 안 된다.", []],
  ["n:나", "나와선 안 된다.", []],
  ["n:돌아", "돌아와선 안 된다.", []],
  ["v:나오다", "나와선 안 된다.", [[0, 9]]],
  ["v:돌아오다", "돌아와선 안 된다.", [[0, 12]]],
  ["pro:나", "나와 선을 그었다.", [[0, 6]]],
  ["pro:나", "나와는 다르다.", [[0, 9]]],
  ["v:걷다", "걸어선 안 된다.", [[0, 9]]],
  ["v:먹다", "먹선으로 그렸다. 먹어선 안 된다.", [[24, 33]]],
  ["v:서다", "앞에 나선 사람을 봤다.", [[10, 13]]],
  ["v:나서다", "앞에 나선 사람을 봤다.", [[7, 13]]],
  ["n:나선", "나선 구조를 봤다.", [[0, 6]]],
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
