import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import assert from "node:assert/strict";

const [pkg, out, corpus, profile = "standard"] = process.argv.slice(2);
const { createKfind } = await import(resolve(pkg, "node.js"));
const engine = await createKfind({ resourceProfile: profile });
const file = (name) => new URL("audit1335/" + name, import.meta.url);
function rows(path) {
  const [header, ...lines] = readFileSync(path, "utf8").trimEnd().split("\n");
  return lines.map((line) =>
    Object.fromEntries(
      line.split("\t").map((v, i) => [header.split("\t")[i], v]),
    ),
  );
}
const result = ["id\trole\tform\tquery\tinput\texpected\tactual\tauxiliary"];
async function probe(id, role, form, q, t, expected = "?", token = t) {
  const r = await engine.search(t, q, { scope: "raw", details: true });
  const byte = (i) => Buffer.byteLength(t.slice(0, i));
  const spans = r.matches.map((m) => byte(m.start) + "-" + byte(m.end));
  assert.equal(spans.length, new Set(spans).size, id);
  const start = t.indexOf(token);
  assert.ok(start >= 0);
  const gold =
    expected === "성립"
      ? byte(start) + "-" + byte(start + token.length)
      : expected === "불성립"
        ? "-"
        : "?";
  const aux = r.matches.some((m) =>
    m.atoms.some((a) =>
      a.origins.some((o) => o.rulePath.some((s) => s.includes("auxiliary"))),
    ),
  );
  result.push(
    [
      id,
      role,
      form,
      q,
      role === "natural" ? token : t,
      gold,
      (r.progress.verification === "complete" ? "" : "?") +
        (spans.join(",") || "-"),
      +aux,
    ].join("\t"),
  );
}
try {
  for (const name of ["review-1335.tsv", "missing-vv-98.tsv"]) {
    for (const r of rows(file(name))) {
      const stem = r.whole.slice(0, -1);
      const [, link, past, modifier] = r.form_evidence.split(",");
      const honorific =
        stem.replace(/[가-힣]$/, (s) => {
          const final = (s.charCodeAt(0) - 44032) % 28;
          if (r.classes === "DToL" && final === 7)
            return String.fromCharCode(s.charCodeAt(0) + 1) + "으";
          if (r.classes === "BToWo" && final === 17)
            return String.fromCharCode(s.charCodeAt(0) - 17) + "우";
          if (r.classes === "DropS" && final === 19)
            return String.fromCharCode(s.charCodeAt(0) - 19) + "으";
          return final === 8
            ? String.fromCharCode(s.charCodeAt(0) - 8)
            : s + (final ? "으" : "");
        }) + "셨다";
      for (const [form, text] of Object.entries({
        base: r.whole,
        link,
        past,
        modifier,
        go: stem + "고",
        honorific,
        attached: link && link + "봤다",
      })) {
        if (!text) continue;
        for (const role of ["first", "whole", "head"])
          await probe(
            r.id,
            role,
            form,
            "v:" + r[role],
            text,
            role === "whole"
              ? "성립"
              : role === "first" && r.label === "성립" && form !== "link"
                ? r.label
                : "?",
          );
      }
      if (name.startsWith("missing"))
        await probe(r.id, "noun", "base", "n:" + stem, r.whole);
    }
  }
  const labels = new Map();
  for (const line of readFileSync(file("independent.txt"), "utf8")
    .trim()
    .split("\n")) {
    const [lemma, ...words] = line.split(" ");
    for (const word of words)
      labels.set(word, [
        lemma.replace("!", ""),
        lemma.startsWith("!") ? "불성립" : "성립",
      ]);
  }
  const texts = new Map();
  let sid;
  for (const line of readFileSync(corpus, "utf8").split("\n")) {
    if (line.startsWith("# sent_id = ")) sid = line.slice(12);
    if (line.startsWith("# text = ")) texts.set(sid, line.slice(9));
  }
  for (const name of ["outside", "natural"]) {
    for (const r of rows(resolve(out, "../independent/" + name + ".tsv"))) {
      if (!labels.has(r.whole)) continue;
      const [lemma, label] = labels.get(r.whole);
      await probe(
        r.sid || r.whole,
        name,
        "base",
        "v:" + lemma,
        r.sid ? texts.get(r.sid) : r.whole,
        label,
        r.token || r.whole,
      );
    }
  }
  for (const r of rows(
    new URL("generalization/reserve.tsv", import.meta.url),
  )) {
    if (r.expected !== "?")
      await probe(
        r.whole,
        "reserve",
        "base",
        "v:" + r.first,
        r.whole,
        r.expected === "-" ? "불성립" : "성립",
      );
  }
  writeFileSync(out, result.join("\n") + "\n");
} finally {
  engine.free();
}
