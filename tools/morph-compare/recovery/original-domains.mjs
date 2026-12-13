import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const comments = "kocohub/korean-hate-speech/f8d05dce2b22007bb149e5139c0060c68ad8f94b";
const course = "woowacourse/woowacourse-docs/e41603d1f0cf930e4dc3d67ed1c1487609843f33";
const sources = {
  news: comments,
  community: comments,
  spoken: "songys/Chatbot_data/4cf20d13fc46f5037fd1c531cd566e2dd9f72974",
  technical: "javascript-tutorial/ko.javascript.info/2489814d15d09791bf6edfe00774ce0171e3bd1e/1-js",
  comment: "gilbutITbook/080228/452ef40583e765c86c3827d825d8f23bbf7ae2bf/deeplearning/deeplearning_class/py",
  business: course,
  mixed: course,
  learner: "soyoung97/Standard_Korean_GEC/dfe0af9db60078edf9e35400d1a9e96148846050/KAGAS/scripts/spellchecker/example_output",
};

function excerpt(genre, row, corrected) {
  if (genre === "news" && row.startsWith('"')) {
    assert(row.endsWith('"'));
    return row.slice(1, -1).replaceAll('""', '"');
  }
  if (genre === "community") return row.split("\t")[0];
  if (genre === "spoken") {
    // 선정한 질문은 인용·쉼표가 없는 CSV 첫 필드다.
    assert.match(row, /^[^",]+,[^,]+,\d+$/u);
    return row.split(",")[0];
  }
  if (genre === "learner") {
    assert(row.startsWith(corrected ? "tgt: " : "src: "));
    return row.slice(5);
  }
  return row;
}

const manifest = new URL("original-domains.tsv", import.meta.url);
const rows = readFileSync(manifest, "utf8").trimEnd().split("\n").slice(1);
const files = new Map();
const documents = new Set();
for (const row of rows) {
  const [genre, file, number, core, token, negative] = row.split("\t");
  const source = `https://raw.githubusercontent.com/${sources[genre]}/${file}`;
  if (!files.has(source)) {
    const response = await fetch(source);
    assert(response.ok, `${source}: ${response.status}`);
    files.set(source, (await response.text()).split(/\r?\n/u));
  }
  for (const corrected of genre === "learner" ? [false, true] : [false]) {
    const line = Number(number) + Number(corrected);
    const text = excerpt(genre, files.get(source)[line - 1], corrected);
    assert(text && !/[‹›]/u.test(text) && !documents.has(text), row);
    documents.add(text);
    const sha256 = createHash("sha256").update(text).digest("hex");
    const group = corrected ? "corrected" : genre;
    for (const [scope, item] of [["core", core], ["token", token], ["negative", negative]]) {
      if (item === "-") continue;
      const [query, original = query, correction] = item.split("=");
      const surface = corrected ? correction : original;
      const control = scope === "negative";
      assert(control ? !text.includes(query) : surface && text.includes(surface), row);
      const marked = control ? text : text.replaceAll(surface, `‹${surface}›`);
      const id = [group, file, line, query].join("/");
      console.log(JSON.stringify({ id, genre: group, source, line, sha256, query,
        scope: control ? "token" : scope, marked }));
    }
  }
}
