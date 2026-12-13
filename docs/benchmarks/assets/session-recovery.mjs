import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [sdk, data, entry] = process.argv.slice(2);
const { createKfind } = await import(pathToFileURL(resolve(entry)));
const engine = await createKfind();
const samples = [
  ["때", "읽을때. 먹을만하다. 읽을 때. 않을때가 있다."],
  ["쇼핑백", "쇼핑배를 받았다. 쇼핑백을 받았다."],
  ["준호", "준호에께 편지를 썼다. 준호에게 말했다."],
  ["걷다", "길을 걸엇다. 걸을락\r\n말락 했다. 길을 걸었다."],
  ["(길|산) 걷다", "산을 걸엇다. 길을 걸었다."],
  ["알다", "아느니만큼 말했다. 아니만치 알았다."],
  ["울다", "울었네요ㅠㅠ최곱니다. 웃는 사람과 우는 사람. 웇는 아이."],
  ["읽다", "읽으셨느냐고요. 읽으시겠냐고 물었다. 읽어요ㅜㅜ"],
  ["어렵다", "어려웁니다. 어렵습니다."],
  ["걷다", "걷다보니까 보였다. 걷다가보니까 보였다. 걷다 보니까 보였다."],
];
let state = 20261213;
function width() {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return 1 + (state >>> 24);
}
let checked = 0;
try {
  for (const [query, sample] of samples) {
    const source = [
      "😀 " + sample,
      "**" + sample.normalize("NFD") + "**",
      "// " + sample,
      sample,
    ]
      .join("\r\n\r\n")
      .repeat(3);
    for (const precise of [false, true]) {
      const result = spawnSync(
        sdk,
        [data, query, precise ? "precise" : "fuzzy"],
        { input: source, encoding: "utf8" },
      );
      assert.ifError(result.error);
      assert.equal(result.status, 0, result.stderr);
      const matcher = await engine.compile(query, { fuzzy: true, precise });
      try {
        const rows = [];
        const byte = (n) => Buffer.byteLength(source.slice(0, n));
        const pair = ({ start, end }) => [byte(start), byte(end)];
        for (const scope of ["raw", "text", "auto"]) {
          const options = { scope, details: true };
          const full = matcher.search(source, options);
          assert.equal(full.progress.verification, "complete");
          assert.ok(full.matches.length);
          for (const match of full.matches) {
            rows.push(
              [
                scope,
                ...pair(match),
                ...match.atoms.flatMap((a) => [
                  ...pair(a.core),
                  ...pair(a.token),
                ]),
                ...(match.recoveries ?? []).flatMap((e) => [
                  e.rule,
                  e.cost,
                  e.corrected,
                  ...e.sourceEdits.flatMap(pair),
                ]),
              ].join("\t"),
            );
          }
          for (let run = 0; run < 8; run++) {
            const session = matcher.session(1024 * 1024, options);
            const matches = [];
            try {
              for (let start = 0; start < source.length;) {
                let end = Math.min(start + width(), source.length);
                if (source.codePointAt(end - 1) > 65535) end++;
                session.push(
                  source.slice(start, end),
                  false,
                  (m, surface, line, column) => {
                    const prefix = source.slice(0, m.start);
                    assert.equal(line, prefix.split("\n").length);
                    assert.equal(
                      column,
                      prefix.length - prefix.lastIndexOf("\n"),
                    );
                    assert.equal(surface, source.slice(m.start, m.end));
                    matches.push(m);
                  },
                );
                start = end;
              }
              const progress = session.push("", true, (m) => {
                matches.push(m);
              });
              assert.deepEqual({ matches, progress }, full);
              checked++;
            } finally {
              session.free();
            }
          }
        }
        assert.deepEqual(rows, result.stdout.trimEnd().split("\n"));
        console.log(
          JSON.stringify({ query, precise, checked, rows: rows.length }),
        );
      } finally {
        matcher.free();
      }
    }
  }
} finally {
  engine.free();
}
