import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { once } from "node:events";
import assert from "node:assert/strict";
const [before, after, data, corpus, comparison] = process.argv.slice(2);
const cumulative = comparison === "cumulative";
const scaling = comparison === "scale" || cumulative;
const directory = mkdtempSync(join(tmpdir(), "kfind-predicates-"));
const file = join(directory, "input.txt");
const hash = () => createHash("sha256");
async function run(bin, args, partial, mode) {
  const start = performance.now();
  const p = spawn("/usr/bin/time", [
    "-l",
    bin,
    "--raw",
    "--data-dir",
    data,
    "--threads",
    "1",
    ...mode,
    ...args,
    file,
  ]);
  let first,
    stderr = "",
    lines = 0;
  const digest = hash();
  const chunks = [];
  p.stdout.on("data", (chunk) => {
    first ??= performance.now() - start;
    for (const b of chunk) if (b === 10) lines++;
    digest.update(chunk);
    chunks.push(chunk);
  });
  p.stderr.on("data", (s) => (stderr += s));
  const [code] = await once(p, "close");
  if (partial) assert.match(stderr, /input.txt: partial\n/);
  const elapsed = performance.now() - start;
  const output = Buffer.concat(chunks).toString().trimEnd();
  const hits = !lines
    ? 0
    : mode.includes("--json")
      ? output
          .split("\n")
          .reduce((n, line) => n + JSON.parse(line).spans.length, 0)
      : mode.includes("--count")
        ? Number(output.split(":").at(-1))
        : lines;
  assert.equal(code, partial ? 2 : hits ? 0 : 1, stderr);
  return [
    first ?? null,
    elapsed,
    +stderr.match(/(\d+)\s+maximum resident set size/)[1] / 2 ** 20,
    lines,
    digest.digest("hex"),
    hits,
  ];
}
try {
  for (const [label, args, line, n, mode = ["--json"]] of [
    ...(cumulative
      ? [
          ["후행", ["v:앉다"], "일어앉아봤다 걸어앉았다 앉았다\n", 2000],
          ["관형", ["v:사다"], "사과를 사는 사람\n", 2000],
          ["관형행", ["v:사다"], "사과를 사는 사람\n", 2000, ["--count"]],
          ["파생", ["v:기다"], "옮기면서 끊기고 기어\n", 2000],
          [
            "과거복구",
            ["--fuzzy", "v:보다"],
            "봣으나 봤으나 봣는데 보다\n",
            200,
          ],
        ]
      : []),
    ...(scaling
      ? [
          [
            "집중",
            ["v:끌다"],
            "끌어내렸다 끌어올렸다 끌어안았다 끌어모았다\n",
            2000,
          ],
          [
            "재분류",
            ["v:날다"],
            "날아돌았다 날아돌고 날아돈다 날아돌았다\n",
            2000,
          ],
          [
            "재분류행",
            ["v:날다"],
            "날아돌았다 날아돌고 날아돈다 날아돌았다\n",
            2000,
            ["--count"],
          ],
          [
            "추가",
            ["v:내리다"],
            "내려받았다 내려받고 내려받는다 내려받으셨다\n",
            2000,
          ],
          [
            "추가행",
            ["v:내리다"],
            "내려받았다 내려받고 내려받는다 내려받으셨다\n",
            2000,
            ["--count"],
          ],
        ]
      : []),
    [
      "일반",
      ["v:걷다"],
      "길을 걸었다. 오늘은 바람이 불고 비가 내렸다.\n",
      4000,
    ],
    ["밀집", ["v:집다"], "집어넣고 집어넣었다 집어넣겠지만 집어던졌다\n", 2000],
    [
      "밀집동일범위",
      ["v:집다"],
      "집어넣고 집어넣지만 집어먹고 집어들고\n",
      2000,
    ],
    ["신규", ["v:갈다"], "갈았다 갈아입었다 갈아탔다 갈아엎었다\n", 2000],
    ["신규행", ["v:갈다"], "갈았다 갈아입었다 갈아탔다 갈아엎었다\n", 2000, []],
    [
      "신규count",
      ["v:갈다"],
      "갈았다 갈아입었다 갈아탔다 갈아엎었다\n",
      2000,
      ["--count"],
    ],
    [
      "탈락",
      ["v:갈다"],
      "갈았다 갈아입었 갈아탔 갈아엎었 갈아입었다힣\n",
      2000,
    ],
    ["미등록", ["v:집다"], "집었다 " + "힣".repeat(1000) + "\n", 500],
    ...(corpus
      ? [
          ["없음", ["v:갈다"], "오늘은 바람이 불고 비가 내렸다.\n", 4000],
          ["한행", ["v:갈다"], "갈아입었다 ".repeat(2000) + "\n", 1],
          [
            "서로다름",
            ["v:갈다"],
            Array.from(
              { length: 2000 },
              (_, i) => "갈아입었다" + i + "\n",
            ).join(""),
            1,
          ],
          [
            "앞",
            ["v:갈다"],
            "갈았다 갈아입었다 갈아탔다 갈아엎었다\n",
            2000,
            ["--count"],
          ],
          [
            "뒤",
            ["v:갈다"],
            "오늘은 비가 왔다 갈아입었다\n",
            2000,
            ["--count"],
          ],
          [
            "자연",
            ["v:가다"],
            readFileSync(corpus, "utf8")
              .split("\n")
              .filter((x) => x.startsWith("# text = "))
              .map((x) => x.slice(9))
              .join("\n") + "\n",
            1,
          ],
        ]
      : []),
    ["부분검증", ["v:집다"], "집었다 집어" + "힣".repeat(1000) + "\n", 500],
    ["복구", ["--fuzzy", "v:걷다"], "걸어봣다 돈을 걸다 길을 걸었다\n", 200],
    [
      "대용량",
      ["v:걷다"],
      "걸었다\n" + "오늘도 바람이 불고 비가 내렸다.\n".repeat(1024),
      2500,
    ],
  ]) {
    if (
      scaling &&
      !(
        cumulative &&
        [
          "후행",
          "과거복구",
          "밀집동일범위",
          "관형",
          "관형행",
          "파생",
          "부분검증",
        ].includes(label)
      ) &&
      ![
        "집중",
        "재분류",
        "재분류행",
        "추가",
        "추가행",
        "일반",
        "신규",
        "신규count",
        "탈락",
        "자연",
        "미등록",
        "복구",
      ].includes(label)
    )
      continue;
    const input = line.repeat(n);
    writeFileSync(file, input);
    console.log(
      label,
      Buffer.byteLength(input),
      hash().update(input).digest("hex"),
    );
    const all = [[], []];
    for (let i = 0; i < 8; i++)
      for (const j of i % 2 ? [1, 0] : [0, 1]) {
        const r = await run(
          [before, after][j],
          args,
          label === "부분검증",
          mode,
        );
        if (i) {
          all[j].push(r);
          if (corpus) console.log(JSON.stringify([label, i, j, ...r]));
        }
      }
    for (const rows of all) {
      assert.ok(rows.every((r) => r[4] === rows[0][4]));
      console.log(
        rows[0][3],
        rows[0][5],
        ...[0, 1, 2].map((k) => {
          const v = rows.map((r) => r[k]).sort((a, b) => a - b);
          return [v[3], v[0], v[6]].map((x) => x?.toFixed(2) ?? "—").join("/");
        }),
      );
    }
    if (!scaling && (corpus || !["밀집", "신규"].includes(label)))
      assert.equal(all[0][0][4], all[1][0][4]);
    if (scaling) console.log("동일", all[0][0][4] === all[1][0][4]);
  }
} finally {
  rmSync(directory, { recursive: true });
}
