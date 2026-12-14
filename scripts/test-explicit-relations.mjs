import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const tasks = [];
const expected = [];
function check(
  query,
  relation,
  before,
  span,
  after,
  judgment = "Satisfied",
  route = [0, 1],
  possible = false,
) {
  for (const form of ["NFC", "NFD"]) {
    const text = (before + span + after).normalize(form);
    const start = Buffer.byteLength(before.normalize(form));
    const end = start + Buffer.byteLength(span.normalize(form));
    tasks.push({
      id: String(tasks.length),
      query,
      text,
      dependencies: {
        links: typeof relation === "string" ? [[0, 1, relation]] : relation,
        include_undetermined: possible,
        workspace: 1048576,
        steps: 100000,
      },
    });
    expected.push(
      judgment === "Undetermined" && !possible
        ? []
        : [{ span: { start, end }, judgment, queryAtomIndices: route }],
    );
  }
}
const subject = "n:평가 v:마감되다";
for (const possible of [true, false]) {
  check(
    subject,
    "topic",
    "보낸 ",
    "평가는 마감된",
    " 평가 목록에서 확인 가능",
    "Undetermined",
    [0, 1],
    possible,
  );
  check(
    subject,
    "subject",
    "앞 문장. ".repeat(50),
    "평가가 마감되었다",
    ".",
    "Satisfied",
    [0, 1],
    possible,
  );
  check(
    subject,
    "topic",
    "",
    "평가는 마감되지",
    " 않았다.",
    "Satisfied",
    [0, 1],
    possible,
  );
  check(
    "v:작성하다 v:보다",
    "vowel-auxiliary",
    "문서를 ",
    "작성해 보았다",
    ".",
    "Satisfied",
    [0, 1],
    possible,
  );
  for (const text of ["작성했고 보았다", "작성해 영화를 보았다"])
    check(
      "v:작성하다 v:보다",
      "vowel-auxiliary",
      "문서를 ",
      text,
      ".",
      "Undetermined",
      [0, 1],
      possible,
    );
}
check(subject, "subject", "평가는 ", "평가가 마감되었다", ".");
check("v:읽다 v:보다", "vowel-auxiliary", "글을 ", "읽어 보았다", ".");
check("v:걷다 v:보다", "vowel-auxiliary", "길을 ", "걸어 보았다", ".");
check(
  "(n:신청|n:평가) v:마감되다",
  "subject",
  "",
  "평가가 마감되었다",
  ".",
  "Satisfied",
  [1, 2],
);
check(
  "n:사용자 n:문서 v:작성하다",
  [
    [0, 2, "subject"],
    [1, 2, "object"],
  ],
  "",
  "사용자가 문서를 작성했다",
  ".",
  "Satisfied",
  [0, 1, 2],
);
function run(rows) {
  return spawnSync(process.argv[2], process.argv.slice(3), {
    encoding: "utf8",
    input: rows.map((t) => JSON.stringify(t)).join("\n") + "\n",
  });
}
const result = run(tasks);
assert.equal(result.status, 0, result.stderr);
const lines = result.stdout.trim().split("\n");
assert.equal(lines.length, expected.length);
for (const [i, line] of lines.entries()) {
  const { id, relations } = JSON.parse(line);
  assert.equal(id, String(i));
  assert.deepEqual(
    relations.map(({ span, judgment, queryAtomIndices }) => ({
      span,
      judgment,
      queryAtomIndices,
    })),
    expected[i],
    JSON.stringify(tasks[i]),
  );
}
for (const [limits, reason] of [
  [{ steps: 0 }, /Verification/],
  [{ workspace: 0 }, /Workspace/],
  [{ links: [[1, 0, "subject"]] }, /InvalidDependency/],
]) {
  const failure = run([
    { ...tasks[0], dependencies: { ...tasks[0].dependencies, ...limits } },
  ]);
  assert.equal(failure.status, 1);
  assert.match(failure.stderr, reason);
}
