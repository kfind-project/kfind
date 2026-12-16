import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
const [dir, before, after, corpus] = process.argv.slice(2);
const raw = (path) => readFileSync(path, "utf8").trimEnd().split("\n");
const candidates = raw(resolve(dir, "candidates.tsv"));
const gold = ["compound-gold.tsv", "compound-nouns.tsv"].flatMap((name) =>
  raw(new URL(name, import.meta.url)).slice(1),
);
const tests = [];
for (const line of gold) {
  const [split, w, f, , , input, expected, source] = line.split("\t");
  tests.push([split, w, f, input, expected, source]);
  // 과거 선어말 어미에서 끊긴 어절의 전체 범위는 유효하지 않다.
  if (expected !== "-")
    tests.push([split + "-partial", w, f, input.slice(0, -1), "-", source]);
}
const texts = new Map();
let id;
for (const line of raw(corpus)) {
  if (line.startsWith("# sent_id = ")) id = line.slice(12);
  if (line.startsWith("# text = ")) texts.set(id, line.slice(9));
}
for (const [sid, q, w] of [
  ["MH2_0010-s398", "끼다", "끼어들었다"],
  ["MH2_0180-s156", "알다", "알아차렸다고"],
  ["MH2_0180-s231", "알다", "알아차릴"],
  ["MH2_0180-s264", "알다", "알아차린다는"],
  ["MH2_0010-s94", "알다", "알아"],
]) {
  const t = texts.get(sid);
  assert.ok(t.includes(w));
  tests.push(["KAIST", w, q, t, w, sid]);
  if (sid === "MH2_0010-s94")
    tests.push([
      "spacing",
      w,
      q,
      t.replace("알아 듣는", "알아듣는"),
      "알아듣는",
      sid,
    ]);
}
const results = [];
for (const pkg of [before, after]) {
  const { createKfind } = await import(resolve(pkg, "node.js"));
  const e = await createKfind({ resourceProfile: "standard" });
  try {
    const search = async (q, t) => {
      const r = await e.search(t, "v:" + q, { scope: "raw", details: true });
      const spans =
        r.matches
          .map((m) =>
            [
              Buffer.byteLength(t.slice(0, m.start)),
              Buffer.byteLength(t.slice(0, m.end)),
            ].join("-"),
          )
          .join(",") || "-";
      return r.progress.verification === "complete" ? spans : "?" + spans;
    };
    const probes = [];
    for (const row of candidates.slice(1)) {
      const [w, f, , , , , , , , , , past] = row.split("\t");
      probes.push(
        (
          await Promise.all(
            [w, w.slice(0, -1) + "고", ...past.split(",").filter(Boolean)].map(
              (t) => search(f, t),
            ),
          )
        ).join("/"),
      );
    }
    const actual = [];
    for (const [, , q, t] of tests) actual.push(await search(q, t));
    results.push({ probes, actual });
  } finally {
    e.free();
  }
}
const save = (name, rows) =>
  writeFileSync(
    resolve(dir, name + ".tsv"),
    rows.map((a) => a.join("\t")).join("\n") + "\n",
  );
save(
  "returns",
  candidates.map((line, i) =>
    i
      ? [line, ...results.map((r) => r.probes[i - 1])]
      : [line, "before", "after"],
  ),
);
save("evaluation", [
  [
    "split",
    "whole",
    "first",
    "input",
    "expected",
    "source",
    "before",
    "after",
    "error",
  ],
  ...tests.map(([split, w, q, t, s, source], i) => {
    const start = Buffer.byteLength(t.slice(0, t.indexOf(s)));
    const expected =
      s === "-" ? "-" : start + "-" + (start + Buffer.byteLength(s));
    const [a, b] = results.map((r) => r.actual[i]);
    return [
      split,
      w,
      q,
      t,
      expected,
      source,
      a,
      b,
      b === expected
        ? "ok"
        : expected === "-"
          ? "FP"
          : b === "-"
            ? "FN"
            : "range",
    ];
  }),
]);
