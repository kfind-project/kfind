// 각 |의 왼쪽은 core, 대괄호 안은 token이다. 한 행은 한 문서다.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { join } from "node:path";
import { sources } from "./phrase-source-cases.mjs";

const cases = [];
function add(kind, query, marked, expected) {
  const atoms = [];
  let text = "";
  let cursor = 0;
  for (const match of marked.matchAll(/\[([^|\]]+)\|([^\]]*)\]/gu)) {
    text += marked.slice(cursor, match.index);
    const start = Buffer.byteLength(text);
    const core = { start, end: start + Buffer.byteLength(match[1]) };
    text += match[1] + match[2];
    atoms.push({ core, token: { start, end: Buffer.byteLength(text) } });
    cursor = match.index + match[0].length;
  }
  text += marked.slice(cursor);
  assert.equal(atoms.length, query.split(" ").length);
  cases.push({ kind, query, text, atoms, expected });
}

// 음성은 두 atom이 서로 다른 독립 문장에 속한다.
function pair(kind, query, positive, negative) {
  add(kind, query, positive, true);
  add(kind, query, negative, false);
}
const events = "평가 접수 투표 조사 심사 신청 등록 모집 공모 예약".split(" ");
const documents =
  "문서 보고서 신청서 계획서 계약서 안내서 제안서 이력서 명세서 확인서".split(
    " ",
  );
for (const event of events) {
  const consonant = (event.at(-1).charCodeAt(0) - 0xac00) % 28 !== 0;
  const subject = "[" + event + "|" + (consonant ? "이" : "가") + "]";
  const topic = "[" + event + "|" + (consonant ? "은" : "는") + "]";
  const noun = "[" + event + "|]";
  const query = "n:" + event + " v:마감되다";
  for (const [time, end] of [
    ["오늘", "끝났다"],
    ["어제", "있었다"],
  ]) {
    const other = subject + " " + end + ". 판매가 ";
    pair(
      "주어",
      query,
      subject + " " + time + " [마감되|었다].",
      other + time + " [마감되|었다].",
    );
    pair(
      "조건절",
      query,
      time + " " + subject + " [마감되|면] 알린다.",
      time + " " + other + "[마감되|면] 알린다.",
    );
    pair(
      "관형절 내부",
      query,
      time + " " + subject + " [마감된|] 사실을 알았다.",
      time + " " + other + "[마감된|] 사실을 알았다.",
    );
    pair(
      "관형 수식",
      "v:마감되다 n:" + event,
      time + " [마감된|] " + noun + " 목록이다.",
      time + " [마감된|] 판매가 있다. " + noun + " 목록이다.",
    );
    pair(
      "명사구",
      "n:" + event + " n:결과",
      time + " " + noun + " [결과|를] 확인했다.",
      time + " " + subject + " " + end + ". 다른 [결과|를] 확인했다.",
    );
    pair(
      "생략 구어",
      query,
      time + " " + noun + " [마감되|었나요]?",
      time + " " + other + "[마감되|었나요]?",
    );
    pair(
      "주제 부정",
      query,
      time + " " + topic + " [마감되|지] 않았다.",
      time + " " + topic + " " + end + ". 판매는 [마감되|지] 않았다.",
    );
    pair(
      "병렬",
      query,
      time + " 판매는 끝났고 " + topic + " [마감되|었다].",
      time + " " + topic + " " + end + ". 판매는 [마감되|었다].",
    );
    pair(
      "부사",
      "adv:이미 v:마감되다",
      time + " " + subject.replace(/[\[\]|]/g, "") + " [이미|] [마감되|었다].",
      time +
        " " +
        subject.replace(/[\[\]|]/g, "") +
        " [이미|] 끝났다. 판매가 [마감되|었다].",
    );
    pair(
      "인용",
      "v:마감되다 v:말하다",
      time + " " + event + " 기간이 [마감되|었다고] [말했|다].",
      time + " " + event + " 기간이 [마감되|었다]. 다음 사람이 [말했|다].",
    );
  }
}
for (const doc of documents) {
  const object = "[" + doc + "|를]";
  for (const who of ["사용자", "관리자"]) {
    const agent = "[" + who + "|가] ";
    pair(
      "목적어",
      "n:" + doc + " v:작성하다",
      who + "가 " + object + " [작성했|다].",
      who + "가 " + object + " 보았다. 글을 [작성했|다].",
    );
    pair(
      "보조용언",
      "v:작성하다 v:보다",
      who + "가 " + doc + "를 [작성해|] [보|았다].",
      who + "가 " + doc + "를 [작성했|다]. 영화를 [보|았다].",
    );
    pair(
      "세 성분",
      "n:" + who + " n:" + doc + " v:작성하다",
      agent + object + " [작성했|다].",
      agent + "있다. 내가 " + object + " [작성했|다].",
    );
  }
}
assert.equal(
  new Set(cases.map((row) => row.query + "\n" + row.text)).size,
  cases.length,
);
console.log(
  cases.length,
  createHash("sha256").update(JSON.stringify(cases)).digest("hex"),
);
if (process.argv[2] === "--relations") {
  const kinds = new Map([
    ["주어", "subject"],
    ["조건절", "subject"],
    ["관형절 내부", "subject"],
    ["관형 수식", "modifier"],
    ["주제 부정", "topic"],
    ["병렬", "topic"],
    ["부사", "adverb"],
    ["목적어", "object"],
    ["보조용언", "vowel-auxiliary"],
  ]);
  const counts = {};
  const requests = [];
  for (const [i, row] of cases.entries()) {
    const entry = (counts[row.kind] ??= {
      TP: 0,
      FP: 0,
      TN: 0,
      FN: 0,
      unsupported: 0,
    });
    const kind = kinds.get(row.kind);
    const links =
      row.kind === "세 성분"
        ? [
            [0, 2, "subject"],
            [1, 2, "object"],
          ]
        : kind
          ? [[0, 1, kind]]
          : null;
    if (!links) {
      entry.unsupported++;
      continue;
    }
    requests.push(
      JSON.stringify({
        id: String(i),
        query: row.query,
        text: row.text,
        dependencies: {
          links,
          include_undetermined: true,
          workspace: 1048576,
          steps: 100000,
        },
      }),
    );
  }
  const run = spawnSync(process.argv[3], process.argv.slice(4), {
    encoding: "utf8",
    input: requests.join("\n") + "\n",
  });
  assert.equal(run.status, 0, run.stderr);
  const lines = run.stdout.trim().split("\n");
  assert.equal(lines.length, requests.length);
  for (const [i, line] of lines.entries()) {
    const { id, relations } = JSON.parse(line);
    assert.equal(id, JSON.parse(requests[i]).id);
    const row = cases[Number(id)];
    const found = relations.some((r) => r.judgment === "Satisfied");
    const entry = counts[row.kind];
    entry[row.expected ? (found ? "TP" : "FN") : found ? "FP" : "TN"]++;
    if (row.expected) {
      assert.deepEqual(
        relations.map((r) => r.span),
        [{ start: row.atoms[0].token.start, end: row.atoms.at(-1).token.end }],
      );
    }
  }
  console.table(counts);
  process.exit(0);
}
if (process.argv[2] === "--evidence") {
  const dir = process.env.KFIND_DATA_DIR;
  const files = [
    "lexicon.bin",
    "morphology-component-compact.kfc",
    "krdict.kfpf",
  ];
  const counts = {};
  const probe = spawnSync(
    process.argv[3],
    files.map((file) => join(dir, file)),
    {
      encoding: "utf8",
      input: [
        "보낸 평가는 마감된 평가 목록에서 확인 가능",
        "평가가 마감된 이후에 확인한다.",
        "평가가 끝났다. 접수가 마감되었다.",
      ]
        .flatMap((text) =>
          ["NFC", "NFD"].map(
            (form) =>
              JSON.stringify({
                id: form,
                query: "n:평가 v:마감되다",
                text: text.normalize(form),
              }) + "\n",
          ),
        )
        .join(""),
    },
  );
  assert.equal(probe.status, 0, probe.stderr);
  const probes = probe.stdout
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line).positional.matches[0]);
  for (const [index, form] of ["NFC", "NFD"].entries()) {
    const size = (text) => Buffer.byteLength(text.normalize(form));
    const topic = probes[index];
    assert.equal(topic.judgment, "Undetermined");
    assert.ok(
      topic.relativeClauses.some(
        (c) =>
          c.predicate.start === size("보낸 평가는 ") &&
          c.head.start === size("보낸 평가는 마감된 "),
      ),
    );
    const relative = probes[index + 2];
    assert.equal(relative.judgment, "Satisfied");
    assert.equal(
      relative.relations[relative.proof.relationIndices[0]].relation,
      "NominativePredicate",
    );
    assert.equal(probes[index + 4].proof.stop, size("평가가 끝났다"));
  }
  for (const [query, rows] of Map.groupBy(cases, (row) => row.query)) {
    const run = spawnSync(
      process.argv[3],
      files.map((file) => join(dir, file)),
      {
        encoding: "utf8",
        input: rows
          .map(
            ({ text }, i) =>
              JSON.stringify({ id: String(i), text, query }) + "\n",
          )
          .join(""),
      },
    );
    assert.equal(run.status, 0, run.stderr);
    const lines = run.stdout.trim().split("\n");
    assert.equal(lines.length, rows.length);
    lines.forEach((line, i) => {
      const { id, positional } = JSON.parse(line);
      const { kind, expected, atoms } = rows[i];
      assert.equal(id, String(i));
      assert.equal(positional.structuralLimit, false);
      assert.equal(positional.matches.length, 1);
      const [hit] = positional.matches;
      assert.equal(hit.boundaryVerification, "complete");
      assert.equal(hit.judgment === "Violated", !expected);
      if (expected) {
        assert.deepEqual(
          hit.atoms.map(({ core, token }) => ({ core, token })),
          atoms,
        );
      }
      const entry = (counts[kind] ??= {
        Satisfied: 0,
        Violated: 0,
        Undetermined: 0,
      });
      entry[hit.judgment]++;
    });
  }
  console.table(counts);
  process.exit(0);
}
for (const bin of process.argv.slice(2)) {
  const original = { positive: [], negative: [], ambiguous: [] };
  for (const row of sources) {
    for (const kind of Object.keys(original)) {
      for (const query of row[kind] ?? []) {
        const run = spawnSync(bin, ["--precise", "--json", query], {
          input: row.text + "\n",
          encoding: "utf8",
        });
        assert.ok([0, 1].includes(run.status), run.stderr);
        if (run.status === 0) original[kind].push([row.id, query]);
      }
    }
  }
  console.log("원문 일치", original);
  const results = new Map();
  let exact = 0;
  let tokens = 0;
  let cores = 0;
  let goldAtoms = 0;
  for (const [query, rows] of Map.groupBy(cases, (row) => row.query)) {
    const run = spawnSync(bin, ["--precise", "--json", query], {
      encoding: "utf8",
      input: rows.map((row) => row.text + "\n").join(""),
    });
    assert.ok([0, 1].includes(run.status), run.stderr);
    const hits = new Map();
    for (const line of run.stdout.trim().split("\n").filter(Boolean)) {
      const hit = JSON.parse(line);
      assert.equal(hit.text, rows[hit.line - 1].text);
      hits.set(hit.line, hit.spans);
    }
    rows.forEach(({ kind, expected, atoms }, index) => {
      const spans = hits.get(index + 1);
      const counts = results.get(kind) ?? [0, 0, 0, 0];
      counts[expected ? (spans ? 0 : 3) : spans ? 1 : 2]++;
      results.set(kind, counts);
      if (!expected) return;
      goldAtoms += atoms.length;
      if (!spans) return;
      const same = (a, b) => a.start === b.start && a.end === b.end;
      exact += Number(
        spans[0].token.start === atoms[0].token.start &&
          spans.at(-1).token.end === atoms.at(-1).token.end,
      );
      atoms.forEach((atom, i) => {
        tokens += Number(same(atom.token, spans[i].token));
        cores += Number(same(atom.core, spans[i].core));
      });
    });
  }
  console.log(bin, Object.fromEntries(results), {
    exact,
    tokens,
    cores,
    goldAtoms,
  });
}
