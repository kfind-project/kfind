import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";

const [bin, data, corpus] = process.argv.slice(2);
const cases = [];
function add(
  group,
  query,
  text,
  expected = text,
  mode = "smart",
  edit = false,
) {
  cases.push({
    group,
    query: query.includes(":") ? query : "v:" + query,
    text,
    expected,
    mode,
    edit,
  });
}
for (const mode of ["smart", "exact"]) {
  for (const prefix of ["받아", "손", "악", "못", "", "힘", "애"]) {
    const q = prefix + "쓰다";
    for (const tail of ["써", "썼다", "썼고", "썼습니다", "썼던"])
      add("전체", q, prefix + tail, undefined, mode);
    for (const tail of ["쌌다", "쓰었다"])
      add("전체", q, prefix + tail, "", mode);
  }
  for (const pair of [
    "adj:바쁘다 바빴다",
    "adj:아프다 아팠다",
    "adj:기쁘다 기뻤다",
    "adj:크다 컸다",
    "동트다 동텄다",
    "싹트다 싹텄다",
    "본뜨다 본떴다",
    "adj:크나크다 크나컸다",
  ]) {
    const [q, t] = pair.split(" ");
    add("전체", q, t, t, mode);
  }
}
add("전체", "받아쓰다", "선생님의 말을 받아썼다.", "받아썼다");
for (const line of [
  "집다 집어넣다 집어넣었다 집어넣었고 집어넣었지만 집어넣었다가",
  "잡다 잡아먹다 잡아먹었다 잡아먹었고 잡아먹겠다",
  "걷다 걷어올리다 걷어올렸다 걷어올렸고",
  "뛰다 뛰어들다 뛰어들었다 뛰어들었고",
  "받다 받아들이다 받아들였다 받아들였고",
  "끌다 끌어안다 끌어안았다",
  "뜯다 뜯어먹다 뜯어먹었다",
  "밀다 밀어넣다 밀어넣었다",
  "걷다 걸어다니다 걸어다녔다",
  "끌다 끌어당기다 끌어당겼다",
  "뛰다 뛰어넘다 뛰어넘었다",
  "집다 집어던지다 집어던졌다",
  "잡다 잡아당기다 잡아당겼다",
  "뛰다 뛰어내리다 뛰어내렸다",
  "끌다 끌어내리다 끌어내렸다",
  "쓸다 쓸어내리다 쓸어내렸다",
  "깎다 깎아내리다 깎아내렸다",
]) {
  const [q, whole, ...past] = line.split(" ");
  for (const text of [whole, whole.slice(0, -1) + "고", ...past]) {
    add("성분", q, text);
    add("전체", whole, text);
  }
}
for (const [q, t, s] of [
  ["걷다", "팔을 걷어붙이고", "걷어붙이고"],
  ["걷다", "커튼까지 걷어붙였으며", "걷어붙였으며"],
  ["걷다", "걷어붙여봤다"],
  ["걷다", "걷어붙여 봤다", "걷어붙여"],
  ["걷어붙이다", "걷어붙여봤다"],
  ["붙이다", "걷어붙였다", "붙였다"],
  ["붙이다", "걷어붙여봤다", "붙여봤다"],
  ["걷다", "팔을 걷어붙이고 돈을 걸었다.", "걷어붙이고 걸었다"],
  ["듣다", "노래를 들어봤다", "들어봤다"],
  ["사다", "물건을 사두었다", "사두었다"],
  ["듣다", "들어갔다"],
  ["걸다", "걸어갔다"],
  ["듣다", "들어맞았다", ""],
  ["듣다", "들어차고", ""],
  ["듣다", "들어먹었다"],
  ["잊다", "잊어먹었다"],
  ["쓰다", "써먹었다"],
  ["부리다", "부려먹었다"],
  ["하다", "해먹었다"],
  ["들다", "들어앉았다"],
  ["듣다", "들어앉았다", ""],
])
  add("보조", q, t, s);
for (const t of [
  "길을 걸었다",
  "돈을 걸었다",
  "전화를 걸었다",
  "회비를 걷었다",
  "소매를 걷었다",
  "걸어갔다",
  "걸어왔다",
])
  add("독립", "걷다", t, t.split(" ").at(-1));
for (const t of ["돈을 걸다", "돈을 걸고"]) add("독립", "걷다", t, "");
for (const t of ["돈을 걸다", "돈을 걸었다", "길을 걸었다"])
  add("독립", "걸다", t, t.split(" ").at(-1));
add("독립", "걸다", "길을 걷는다", "");
add("독립", "사다", "사하라", "");
add("성분", "걸다", "걸어다녔다", "");
add("성분", "듣다", "들어올렸다", "");
add("성분", "v:집다 v:잡다", "집어넣었다 잡아먹었다");
add("성분", "v:잡다 v:집다", "잡아먹었다 집어넣었다");
cases.push({
  group: "성분",
  query: "집다",
  text: "집어넣었다",
  expected: "집어넣었다",
  mode: "smart",
  edit: false,
});
for (const [q, t, s, edit] of [
  ["걷다", "돈을 걸다", "", true],
  ["걷다", "걸어봣다", "걸어봣다", true],
  ["걷어붙이다", "걷어부치고", "걷어부치고", true],
  ["받아쓰다", "받아썼다", "받아썼다", false],
  ["걷다", "돈을 걸었다", "걸었다", false],
  ["걷다", "사하라", "", false],
])
  add("복구", q, t, s, "fuzzy", edit);
add("미등록", "구름톡하다", "구름톡했다");
add("미등록", "구름톡하다", "구름톡한다");
add("미등록", "구름톡하다", "구름톡방", "");
if (corpus) {
  const texts = new Map(
    [
      ...readFileSync(corpus, "utf8").matchAll(
        /# sent_id = train-s(\d+)\n# text = (.*)/g,
      ),
    ].map((m) => [+m[1], m[2]]),
  );
  for (const [id, g, q, s] of [
    [2337, "전체", "받아들이다", "받아들였다"],
    [3456, "전체", "뛰어들다", "뛰어들고"],
    [1003, "전체", "받아쓰다", ""],
    [2337, "성분", "받다", "받아들였다"],
    [3456, "성분", "뛰다", "뛰어들고"],
    [3312, "성분", "집다", ""],
    [1003, "독립", "쓰다", "썼다"],
    [3463, "독립", "걷다", "걸었다"],
    [1110, "독립", "걷다", ""],
    [249, "보조", "가다", "가봤는데"],
    [3312, "보조", "듣다", "들어갔다"],
    [429, "보조", "사다", ""],
    [429, "미등록", "강추하다", "강추합니다"],
    [2394, "미등록", "클릭하다", "클릭하면"],
    [249, "미등록", "클릭하다", ""],
    [3829, "복구", "보다", "봣으나"],
    [455, "복구", "호강하다", "호강햇어요"],
    [429, "복구", "걷다", ""],
  ])
    add(
      "GSD-" + g,
      q,
      texts.get(id),
      s,
      g === "복구" ? "fuzzy" : "smart",
      g === "복구" && !!s,
    );
}
const scores = {};
let errors = 0;
for (const { group, query, text, expected, mode, edit } of cases) {
  const result = spawnSync(
    bin,
    [
      "--data-dir",
      data,
      "--raw",
      "--json",
      ...(mode === "smart" ? [] : ["--" + mode]),
      query,
    ],
    { input: text, encoding: "utf8" },
  );
  assert.ok([0, 1].includes(result.status), result.stderr);
  const got = result.stdout
    .trim()
    .split("\n")
    .filter(Boolean)
    .flatMap((line) => JSON.parse(line).spans);
  const bytes = Buffer.from(text);
  let start = 0;
  const wanted = expected
    ? expected.split(" ").map((s) => {
        const i = bytes.indexOf(s, start);
        assert.ok(i >= 0);
        start = i + Buffer.byteLength(s);
        return i + "-" + start;
      })
    : [];
  const spans = got.map(({ token }) => token.start + "-" + token.end);
  const counts = (scores[group] ??= [0, 0, 0, 0]);
  const tp = wanted.filter((s) => spans.includes(s)).length;
  counts[0] += tp;
  counts[1] += spans.length - tp;
  counts[2] += wanted.length - tp;
  counts[3] += Number(!wanted.length && !spans.length);
  if (group === "복구" && text === "돈을 걸다") {
    assert.deepEqual(spans, ["7-13"]);
    assert.ok(
      got[0].recoveries.some(
        (r) => r.cost === 1 && r.rule === "hangul-typo.replace-jamo",
      ),
    );
  } else if (
    wanted.join() !== spans.join() ||
    got.some((s) => !!s.recovered !== edit)
  ) {
    console.log(
      group,
      mode,
      query,
      text,
      wanted,
      spans,
      got.map((s) => [s.surface, s.recovered]),
    );
    if (group !== "GSD-복구") errors++;
  }
}
console.log(cases.length, scores);
assert.equal(errors, 0);
