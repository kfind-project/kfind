import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import assert from "node:assert/strict";
const [base, candidate, corpus, output] = process.argv.slice(2);
const lines = (path) => readFileSync(path, "utf8").trimEnd().split("\n");
function rows(name) {
  const [header, ...content] = lines(new URL(name + ".tsv", import.meta.url));
  const keys = header.split("\t");
  return content.map((line) =>
    Object.fromEntries(line.split("\t").map((v, i) => [keys[i], v])),
  );
}
const contexts = new Map();
let sid;
for (const line of lines(corpus)) {
  if (line.startsWith("# sent_id = ")) sid = line.slice(12);
  if (line.startsWith("# text = ")) contexts.set(sid, line.slice(9));
}
const tests = [];
function probe(id, role, lemma, input, token = input, kind = "generated") {
  const offset = token ? input.indexOf(token) : 0;
  assert.ok(offset >= 0, input);
  const byte = (i) => Buffer.byteLength(input.slice(0, i));
  const gold =
    token === null
      ? "?"
      : token
        ? byte(offset) + "-" + byte(offset + token.length)
        : "-";
  tests.push({ id, role, query: "v:" + lemma, input, token, kind, gold });
}
for (const r of rows("holdout")) {
  const natural = r.group === "natural";
  probe(
    r.id,
    r.group,
    r.lemma,
    natural ? contexts.get(r.id) : r.surface,
    r.surface,
    natural ? "corpus" : "dictionary",
  );
}
for (const r of [...rows("reclassification"), ...rows("additional")]) {
  const [base, link, past, mod, go] = r.forms.split(",");
  if (r.label !== "성립" && r.group === "A") continue;
  const stem = base.slice(0, -1);
  const end = stem.charCodeAt(stem.length - 1);
  const jong = (end - 44032) % 28;
  const honor =
    stem.slice(0, -1) +
    (r.alternation === "DToL"
      ? String.fromCharCode(end + 1) + "으"
      : r.alternation === "BToWo"
        ? String.fromCharCode(end - 17) + "우"
        : r.alternation === "DropS"
          ? String.fromCharCode(end - 19) + "으"
          : jong === 8
            ? String.fromCharCode(end - 8)
            : stem.at(-1) + (jong ? "으" : "")) +
    "셨다";
  const forms = {
    base,
    link,
    past,
    mod,
    go,
    negative: stem + "지 않았다",
    honor,
    attached: link + "봤다",
  };
  if (link === "-") {
    delete forms.attached;
    delete forms.honor;
  }
  for (const [name, input] of Object.entries(forms)) {
    if (input === "-") continue;
    const token = input.split(" ")[0];
    probe(r.id, "whole-" + name, base, input, token);
    probe(
      r.id,
      "first-" + name,
      r.first,
      input,
      r.label === "성립" ? token : null,
    );
  }
  probe(r.id, "tail", r.first, base + "힣", "");
  if (past !== "-") probe(r.id, "partial", r.first, past.slice(0, -1), null);
}
for (const [q, s, gold] of [
  ["덮쳐누르다", "덮쳐눌렀다"],
  ["누르다", "덮쳐눌러봤다", "눌러봤다"],
  ["덮치다", "덮쳐눌러봤다"],
  ["파묻다", "파물었다"],
  ["파묻다", "파묻었다"],
  ["파다", "파물었다", ""],
  ["받아쓰다", "받아썼다"],
  ["받아쓰다", "받아쌌다", ""],
  ["묻다", "물어뜯었다", ""],
  ["듣다", "들어맞았다", ""],
  ["사다", "사하라", ""],
  ["주다", "주어하다", ""],
  ["내다", "내면화했습니다", ""],
  ["사다", "사기횡령하다", ""],
  ["내면화하다", "내면화했습니다"],
  ["사기횡령하다", "사기횡령했다"],
  ["주어하다", "주어했다"],
  ["내다", "내면 좋다", "내면"],
  ["사다", "사기 전에", "사기"],
  ["주다", "주어 보았다", "주어"],
  ["걷다", "돈을 걸다", ""],
  ["붙이다", "걷어붙여봤다", "붙여봤다"],
  ["걷다", "걸어다녔다"],
  ["집다", "집어넣었다"],
  ["갈다", "갈아입었다"],
  ["알다", "알아들었다"],
  ["질러가다", "질러갔다"],
  ["지르다", "질러왔다"],
  ["닫다", "문을 닫았다", "닫았다"],
  ["지르다", "지르갔다", ""],
  ["날다", "날아돌았힣", ""],
  ["되잡아묻다", "되잡아묻었다", ""],
  ["짜깁다", "짜깁었다", ""],
  ["쥐이다", "쥐여지냈다"],
  ["모으다", "모아썼다"],
])
  probe(s, "control", q, s, gold, "constructed");
for (const pkg of [base, candidate]) {
  const { createKfind } = await import(resolve(pkg, "node.js"));
  const k = await createKfind({ resourceProfile: "standard" });
  try {
    for (const t of tests) {
      const r = await k.search(t.input, t.query, {
        scope: "raw",
        details: true,
      });
      const b = (i) => Buffer.byteLength(t.input.slice(0, i));
      const hits = r.matches.map((m) => b(m.start) + "-" + b(m.end));
      assert.equal(hits.length, new Set(hits).size);
      const value =
        (r.progress.verification === "complete" ? "" : "?") +
        (hits.join(",") || "-");
      if (pkg === base) t.before = value;
      else t.after = value;
    }
  } finally {
    k.free();
  }
}
const result = ["id\trole\tquery\tinput\tkind\texpected\tbefore\tafter"];
for (const t of tests) {
  result.push(
    [
      t.id,
      t.role,
      t.query,
      t.kind === "corpus" ? t.token : t.input,
      t.kind,
      t.gold,
      t.before,
      t.after,
    ].join("\t"),
  );
}
writeFileSync(output, result.join("\n") + "\n");
