import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [entry, execution = "lines"] = process.argv.slice(2);
const { createKfind } = await import(pathToFileURL(resolve(entry)));
const engine = await createKfind();
const matchers = new Map();
const positions = {
  noun: "n",
  verb: "v",
  adjective: "adj",
  particle: "j",
  adverb: "adv",
  copula: "cop",
  pronoun: "pro",
  determiner: "det",
  numeral: "num",
  interjection: "intj",
  bound_noun: "n",
};
const options = { scope: "raw", details: true };
let tested = 0;
let mismatch = 0;

function spans(result, offset) {
  return result.matches.map(({ start, end, atoms }) => [
    start + offset,
    end + offset,
    atoms.map(({ core, token }) => [
      core.start + offset,
      core.end + offset,
      token.start + offset,
      token.end + offset,
    ]),
  ]);
}

try {
  for (const file of ["morphology_cases.tsv", "ud_morphology_cases.tsv"]) {
    const [header, ...records] = readFileSync(`data/fixtures/${file}`, "utf8")
      .trimEnd()
      .split("\n");
    const columns = header.split("\t");
    for (const record of records) {
      const fields = record.split("\t");
      const kind = fields[columns.indexOf("pos")];
      const pos = positions[kind];
      const lemma = fields[columns.indexOf("query")];
      const text = fields[columns.indexOf("text")];
      if ((!pos && kind !== "literal") || !lemma || !text)
        throw new Error(`Invalid fixture in ${file}: ${record}`);
      // Literal fixture rows contain the complete query, including POS tags.
      const query = kind === "literal" ? lemma : `${pos}:${lemma}`;
      if (!matchers.has(query)) {
        matchers.set(query, await engine.compile(query));
      }
      const matcher = matchers.get(query);
      for (const { index } of text.matchAll(/ /gu)) {
        const head = `${text.slice(0, index)}\n`;
        const tail = text.slice(index + 1);
        const result = matcher.search(head + tail, options);
        let whole, split;
        if (execution === "session") {
          whole = result;
          const session = matcher.session(256 * 1024 * 1024, options);
          const matches = [];
          const collect = (match) => matches.push(match);
          try {
            session.push(head, false, collect);
            const progress = session.push(tail, true, collect);
            split = { matches, progress };
          } finally {
            session.free();
          }
        } else {
          whole = spans(result, 0);
          split = [
            ...spans(matcher.search(head, options), 0),
            ...spans(matcher.search(tail, options), head.length),
          ];
        }
        tested += 1;
        if (JSON.stringify(whole) !== JSON.stringify(split)) {
          mismatch += 1;
          console.log(
            JSON.stringify({ file, query, text: head + tail, whole, split }),
          );
        }
      }
    }
  }
  console.log(JSON.stringify({ tested, mismatch, queries: matchers.size }));
} finally {
  for (const matcher of matchers.values()) matcher?.free();
  engine.free();
}
