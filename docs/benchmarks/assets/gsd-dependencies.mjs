import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";

const bytes = readFileSync(0);
const sha = createHash("sha1")
  .update("blob " + bytes.length + "\0")
  .update(bytes)
  .digest("hex");
assert.equal(sha, "4f5613abfa92e52f6224c39d4d7fcb20699ee386");
const rows = [];
for (const sentence of bytes.toString().trim().split(/\n\n+/)) {
  const id = sentence.match(/^# sent_id = (.*)$/m)[1];
  const text = sentence.match(/^# text = (.*)$/m)[1];
  const words = [];
  let from = 0;
  for (const line of sentence.split("\n")) {
    if (line.startsWith("#")) continue;
    const [index, surface, lemma, pos, tags, , head, rel] = line.split("\t");
    const at = text.indexOf(surface, from);
    if (at < 0) {
      words.length = 0;
      break;
    }
    from = at + surface.length;
    words.push({ index, at, end: from, surface, lemma, pos, tags, head, rel });
  }
  for (const left of words) {
    const kind =
      left.tags === "NNG+JKS" && left.rel === "nsubj"
        ? "subject"
        : left.tags === "NNG+JKO" && left.rel === "obj"
          ? "object"
          : null;
    if (!kind || !/^[가-힣]+$/.test(left.surface)) continue;
    const noun = left.lemma.split("+")[0];
    if (noun.length < 2 || !left.surface.startsWith(noun)) continue;
    for (const right of words) {
      if (
        right.at <= left.end ||
        right.pos !== "VERB" ||
        !/^(VV|NNG\+XSV)\+(EP\+)*(EF|EC|ETM)$/.test(right.tags)
      )
        continue;
      const verb =
        right.lemma
          .split("+")
          .slice(0, right.tags.startsWith("VV") ? 1 : 2)
          .join("") + "다";
      if (!/^[가-힣]+$/.test(verb)) continue;
      const span = {
        start: Buffer.byteLength(text.slice(0, left.at)),
        end: Buffer.byteLength(text.slice(0, right.end)),
      };
      rows.push({
        id: id + "-" + left.index + "-" + right.index,
        text,
        query: "n:" + noun + " v:" + verb,
        kind,
        span,
        expected: left.head === right.index,
      });
    }
  }
}
const [mode, bin, ...args] = process.argv.slice(2);
if (mode === "sdk") {
  const { createKfind } = await import("../../../packages/kfind/node.js");
  const engine = await createKfind();
  try {
    console.log(
      rows.length,
      createHash("sha256").update(JSON.stringify(rows)).digest("hex"),
    );
    for (const policy of ["confirmed", "possible"]) {
      const totals = {
        TP: 0,
        FP: 0,
        TN: 0,
        FN: 0,
        incompletePositive: 0,
        incompleteNegative: 0,
      };
      const started = performance.now();
      for (const { text, query, kind, span, expected } of rows) {
        const result = await engine.search(text, query, {
          relations: { links: [[0, 1, kind]], policy },
        });
        const hit = result.matches.some(
          (m) =>
            Buffer.byteLength(text.slice(0, m.start)) === span.start &&
            Buffer.byteLength(text.slice(0, m.end)) === span.end,
        );
        if (result.progress.verification !== "complete")
          totals[expected ? "incompletePositive" : "incompleteNegative"]++;
        totals[expected ? (hit ? "TP" : "FN") : hit ? "FP" : "TN"]++;
      }
      console.log(policy, totals, performance.now() - started);
    }
  } finally {
    engine.free();
  }
} else if (mode === "blind") {
  for (const { id, text, query, kind, span } of rows)
    console.log(
      JSON.stringify({
        id,
        text,
        query,
        kind,
        span,
        reviewer: null,
        judgment: null,
        uncertainty: null,
        evidence: null,
        agreement: null,
      }),
    );
} else {
  assert.ok(["evaluate", "review"].includes(mode));
  const input = rows
    .map(
      ({ id, text, query, kind }) =>
        JSON.stringify({
          id,
          text,
          query,
          dependencies: {
            links: [[0, 1, kind]],
            include_undetermined: true,
            workspace: 1048576,
            steps: 100000,
          },
        }) + "\n",
    )
    .join("");
  console.log(
    rows.length,
    new Set(rows.map((r) => r.text)).size,
    createHash("sha256").update(JSON.stringify(rows)).digest("hex"),
  );
  const proc = spawnSync(bin, args, {
    input,
    encoding: "utf8",
    maxBuffer: 64 << 20,
  });
  assert.equal(proc.status, 0, proc.stderr);
  const results = proc.stdout.trim().split("\n");
  assert.equal(results.length, rows.length);
  const totals = {};
  for (const [i, line] of results.entries()) {
    const row = rows[i],
      { id, relations } = JSON.parse(line);
    assert.equal(row.id, id);
    const hit = relations.find(
      ({ span }) => span.start === row.span.start && span.end === row.span.end,
    );
    const entry = (totals[row.kind] ??= {
      TP: 0,
      FP: 0,
      TN: 0,
      FN: 0,
      undetermined: 0,
      unresolvedPositive: 0,
      limits: 0,
    });
    if (hit?.judgment === "Undetermined") {
      entry.undetermined++;
      if (row.expected) entry.unresolvedPositive++;
      if (
        ["WorkspaceLimit", "GraphLimit", "MissingResource"].includes(hit.reason)
      )
        entry.limits++;
    }
    const positive = hit?.judgment === "Satisfied";
    if (mode === "review" && positive && !row.expected) {
      const phrase = Buffer.from(row.text)
        .subarray(row.span.start, row.span.end)
        .toString();
      console.log(JSON.stringify({ ...row, phrase }));
    }
    entry[row.expected ? (positive ? "TP" : "FN") : positive ? "FP" : "TN"]++;
  }
  console.log(totals);
}
