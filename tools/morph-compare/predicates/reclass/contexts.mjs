import { readFileSync } from "node:fs";
import { resolve } from "node:path";
const [base, candidate, file, corpus] = process.argv.slice(2);
const lines = (f) => readFileSync(f, "utf8").trimEnd().split("\n");
const texts = new Map(),
  gold = lines(file)
    .slice(1)
    .map((line) => line.split("\t"));
for (const name of new Set(gold.map((r) => r[0]))) {
  let id;
  for (const l of lines(resolve(corpus, name))) {
    if (l.startsWith("# sent_id = ")) id = l.slice(12);
    if (l.startsWith("# text = ")) texts.set(name + id, l.slice(9));
  }
}
for (const pkg of [base, candidate]) {
  const k = await (
    await import(resolve(pkg, "node.js"))
  ).createKfind({ resourceProfile: "standard" });
  try {
    for (const row of gold) {
      const [name, id, , , whole, first, token, expected] = row;
      const s = texts.get(name + id);
      if (
        Buffer.from(s)
          .subarray(...expected.split("-").map(Number))
          .toString() !== token
      )
        throw Error(id);
      const b = (i) => Buffer.byteLength(s.slice(0, i));
      for (const lemma of [first, whole]) {
        const r = await k.search(s, "v:" + lemma, {
          scope: "raw",
          details: true,
        });
        if (r.progress.verification !== "complete") throw Error(id);
        row.push(
          r.matches.map((m) => b(m.start) + "-" + b(m.end)).join(",") || "-",
        );
      }
    }
  } finally {
    k.free();
  }
}
for (const row of gold) console.log(row.join("\t"));
