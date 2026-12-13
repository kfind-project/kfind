import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [binary, resources] = process.argv.slice(2);
assert(binary && resources, "usage: node spacing-competition.mjs KFIND RESOURCE_DIR");

const cases = [
  ...["않을", "먹을", "읽을", "맞을", "깊을", "깎을", "갈", "볼"].map(left =>
    ["때", left, "때", "때"]),
  ["때", "먹을", "때는", "때"],
  ["것", "읽을", "것을", "것"],
  ["때", "올", "때", "때"],
  ["것", "올", "것을", "것"],
  ["지", "읽을지도"],
  ["지", "깊을지는"],
  ["지", "있을지도"],
  ["지", "친절하지도"],
  ["만", "먹을만하고"],
  ["수", "먹을수록"],
  ["게", "적정하게"],
  ["적", "실질적인"],
  ["데", "필요한데"],
  ["때", "밥을때"],
  ["때", "먹을때쯔"],
];

let observations = 0;
for (const [query, left, right = "", core] of cases) {
  for (const form of ["NFC", "NFD"]) {
    for (const flags of [["--fuzzy"], ["--fuzzy", "--precise"]]) {
      const input = `🙂 ${left}${right}.`.normalize(form);
      const result = spawnSync(binary, ["--data-dir", resources, "--raw", "--json",
        "--no-pager", ...flags, "--", query, "-"], { input, encoding: "utf8" });
      assert.ifError(result.error);
      const label = [input, query, form, ...flags].join(" ");
      assert.equal(result.stderr, "", label);
      assert.equal(result.status, core ? 0 : 1, label);
      const spans = result.stdout.split("\n").filter(Boolean).flatMap(row => {
        const { absolute_byte_offset: offset, spans } = JSON.parse(row);
        return spans.map(span => [offset + span.core.start, offset + span.core.end,
          offset + span.token.start, offset + span.token.end, span.recoveries?.[0]?.rule]);
      });
      const at = Buffer.byteLength(`🙂 ${left}`.normalize(form));
      const expected = core ? [[at, at + Buffer.byteLength(core.normalize(form)),
        at, at + Buffer.byteLength(right.normalize(form)), "spacing-merge.insert-word-space"]] : [];
      assert.deepEqual(spans, expected, label);
      observations++;
    }
  }
}
console.log(JSON.stringify({ observations }));
