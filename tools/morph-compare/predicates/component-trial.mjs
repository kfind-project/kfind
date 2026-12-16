import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
const [base, relations, isolated, data, extended] = process.argv.slice(2);
const groups = [
  [
    "갈기다",
    "갈겨쓰다",
    ["갈겨쓰다", "갈겨쓰고", "갈겨썼다"],
    ["갈겨썼", "갈겨쌌다"],
    "갈겨써봤다",
  ],
  [
    "내리다",
    "내려받다",
    ["내려받다", "내려받고", "내려받았다"],
    ["내려받았", "내려받았다힣"],
    "내려받아봤다",
  ],
  [
    "쏘다",
    "쏴붙이다",
    ["쏴붙이다", "쏴붙이고", "쏴붙였다"],
    ["쏴붙였", "쏴붙였다힣"],
    "쏴붙여봤다",
  ],
  [
    "굽다",
    "굽어살피다",
    ["굽어살피다", "굽어살피고", "굽어살폈다", "굽어살피었다"],
    ["굽어살폈", "굽어살피었다힣"],
  ],
  [
    "놓다",
    "놓아기르다",
    ["놓아기르다", "놓아기르고", "놓아길렀다"],
    ["놓아기렀다", "놓아길렀", "놓아길렀다힣"],
  ],
];
for (const [experiment, bin, dir] of [
  ["A", base, data],
  ["E", isolated, data],
  ["B", relations, data],
  ["C", base, extended],
  ["D", relations, extended],
]) {
  for (const profile of dir === extended
    ? ["custom"]
    : ["minimal", "standard", "full", "custom"]) {
    for (const [first, word, positive, negative, attached] of groups) {
      const forms = [
        ...positive,
        ...negative,
        word.slice(0, -1) + "는",
        positive[2] + ".",
        positive[2] + "고",
        attached ?? (word === "놓아기르다" ? "놓아길러봤다" : "굽어살펴봤다"),
      ];
      for (const query of [
        "v:" + first,
        "v:" + word,
        "n:" + word.slice(0, -1),
      ]) {
        const child = spawnSync(
          bin,
          [
            "--raw",
            "--threads",
            "1",
            "--json",
            ...(profile === "custom" ? [] : ["--resource-profile", profile]),
            "--data-dir",
            dir,
            query,
          ],
          { encoding: "utf8", input: forms.join("\n") },
        );
        if (profile === "minimal" && query.startsWith("n:")) {
          assert.equal(child.status, 2);
          assert.match(child.stderr, /component requires --resource-profile/);
          continue;
        }
        assert.ok([0, 1].includes(child.status), child.stderr);
        const hits = child.stdout
          .trim()
          .split("\n")
          .filter(Boolean)
          .flatMap((line) => JSON.parse(line).spans.map((m) => m.surface));
        console.log(
          [experiment, profile, query, hits.join(",") || "-"].join("\t"),
        );
      }
    }
  }
}
