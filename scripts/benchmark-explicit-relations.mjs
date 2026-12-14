import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";

const events = "평가 접수 투표 조사 심사 신청 등록 모집 공모 예약".split(" ");
const docs =
  "문서 보고서 신청서 계획서 계약서 안내서 제안서 이력서 명세서 확인서".split(
    " ",
  );
const times =
  "오늘 어제 그제 아까 방금 오전에 오후에 새벽에 저녁에 아침에".split(" ");
const rows = [];
function pair(kind, query, yes, no) {
  for (const [expected, text] of [
    [true, yes],
    [false, no],
  ]) {
    rows.push({ id: String(rows.length), kind, query, expected, text });
  }
}
for (const t of times) {
  for (const n of events) {
    const final = (n.at(-1).charCodeAt(0) - 0xac00) % 28 !== 0;
    const subject = n + (final ? "이" : "가");
    const topic = n + (final ? "은" : "는");
    const object = n + (final ? "을" : "를");
    pair(
      "subject",
      "n:" + n + " v:마감되다",
      t + " " + subject + " 마감되었다.",
      t + " " + subject + " 끝났고 판매가 마감되었다.",
    );
    pair(
      "topic",
      "n:" + n + " v:마감되다",
      t + " " + topic + " 마감되지 않았다.",
      t + " " + topic + " 끝났고 판매는 마감되었다.",
    );
    pair(
      "modifier",
      "v:마감되다 n:" + n,
      t + " 마감된 " + object + " 확인했다.",
      t + " 마감된 판매를 " + n + (final ? "과" : "와") + " 비교했다.",
    );
  }
  for (const n of docs) {
    pair(
      "object",
      "n:" + n + " v:작성하다",
      t + " " + n + "를 작성했다.",
      t + " " + n + "를 읽고 일기를 작성했다.",
    );
    pair(
      "adverb",
      "adv:직접 v:작성하다",
      t + " " + n + "를 직접 작성했다.",
      t + " " + n + "를 직접 읽고 비서가 작성했다.",
    );
  }
}
console.log(
  rows.length,
  createHash("sha256").update(JSON.stringify(rows)).digest("hex"),
);
const totals = {};
for (const include_undetermined of [false, true]) {
  const input =
    rows
      .map(({ id, text, query, kind }) =>
        JSON.stringify({
          id,
          text,
          query,
          dependencies: {
            links: [[0, 1, kind]],
            include_undetermined,
            workspace: 1048576,
            steps: 100000,
          },
        }),
      )
      .join("\n") + "\n";
  const run = spawnSync(process.argv[2], process.argv.slice(3), {
    input,
    encoding: "utf8",
  });
  assert.equal(run.status, 0, run.stderr);
  const lines = run.stdout.trim().split("\n");
  assert.equal(lines.length, rows.length);
  for (const [i, line] of lines.entries()) {
    const { id, relations } = JSON.parse(line);
    const { kind, expected } = rows[i];
    assert.equal(id, String(i));
    const entry = (totals[
      kind + (include_undetermined ? " possible" : " confirmed")
    ] ??= { TP: 0, FP: 0, TN: 0, FN: 0, undetermined: 0 });
    const returned = relations.length > 0;
    entry[expected ? (returned ? "TP" : "FN") : returned ? "FP" : "TN"]++;
    if (relations.some((r) => r.judgment === "Undetermined"))
      entry.undetermined++;
  }
}
console.table(totals);
