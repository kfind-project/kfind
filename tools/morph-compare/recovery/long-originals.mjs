import assert from "node:assert/strict";
import { createHash } from "node:crypto";

const community = "kocohub/korean-hate-speech/f8d05dce2b22007bb149e5139c0060c68ad8f94b/labeled/dev.tsv";
const documents = [
  ["business", "woowacourse/woowacourse-docs/e41603d1f0cf930e4dc3d67ed1c1487609843f33/reviewer/be-lv2/roomescape-payment.md",
    0, [["결제", "결제"], ["승인", null], ["결재", null]]],
  ["technical", "javascript-tutorial/ko.javascript.info/2489814d15d09791bf6edfe00774ce0171e3bd1e/1-js/02-first-steps/04-variables/article.md",
    0, [["상자", "상자"], ["상수", "상수"], ["상주", null]]],
  ["community", community, 128, [["드라마", "드라마"], ["지상파", "지상파"], ["실패", null]]],
  ["community", community, 146, [["걷다", "걷다"], ["가게", "가게"], ["찾다", "찾아서"]]],
  ["community", community, 268, [["영화", "영화"], ["이해", "이해"], ["감독", null]]],
  ["typo", community, 406, [["하다", "햇으면", "하는데"], ["군복무", "군복무"], ["군인", "군인"]]],
];
const cache = new Map();
for (const [genre, path, line, targets] of documents) {
  const source = "https://raw.githubusercontent.com/" + path;
  if (!cache.has(source)) {
    const response = await fetch(source);
    assert(response.ok, source);
    cache.set(source, await response.text());
  }
  const file = cache.get(source);
  const text = line ? file.split(/\r?\n/u)[line - 1].split("\t")[0] : file;
  assert(text && !/[‹›]/u.test(text));
  const sha256 = createHash("sha256").update(text).digest("hex");
  for (const [query, ...forms] of targets) {
    let marked = text;
    for (const form of forms) {
      if (form === null) {
        assert(!text.normalize("NFC").includes(query));
      } else {
        assert(text.includes(form), form);
        marked = marked.replaceAll(form, "‹" + form + "›");
        const nfd = form.normalize("NFD");
        if (process.argv.includes("--canonical-gold") && nfd !== form) {
          marked = marked.replaceAll(nfd, "‹" + nfd + "›");
        }
      }
    }
    const scope = query.endsWith("다") ? "token" : "core";
    console.log(JSON.stringify({ id: [genre, line, query].join("/"), genre, source, line,
      sha256, query, scope, marked }));
  }
}
