import assert from "node:assert/strict";
import { Readable } from "node:stream";
import { readFileSync } from "node:fs";
import { createKfind, compileAsync } from "../../../../packages/kfind/node.js";

const rows = readFileSync(process.argv[2], "utf8")
  .trimEnd()
  .split("\n")
  .slice(1);
assert.equal(rows.length, 732);
const engine = await createKfind({ resourceProfile: "standard" });
const options = { scope: "raw", morphology: true };
function projected(matches, raw) {
  const cuts = new Map([[0, 0]]);
  for (let i = 1; i <= raw.length; i++) {
    const prefix = raw.slice(0, i).normalize("NFC");
    if (prefix + raw.slice(i).normalize("NFC") === raw.normalize("NFC"))
      cuts.set(prefix.length, i);
  }
  function map(v) {
    if (Array.isArray(v)) return v.map(map);
    if (!v || typeof v !== "object") return v;
    return Object.fromEntries(
      Object.entries(v).map(([k, x]) => {
        if (k !== "start" && k !== "end") return [k, map(x)];
        assert.ok(cuts.has(x));
        return [k, cuts.get(x)];
      }),
    );
  }
  return map(matches);
}
try {
  for (const row of rows) {
    const [, q, , text, gold] = row.split("\t");
    const m = await engine.compile("v:" + q);
    try {
      const actual = m.search(text, options);
      const ref = m.search(text.normalize("NFC"), options);
      assert.equal(actual.progress.verification, "complete");
      assert.deepEqual(actual.matches, projected(ref.matches, text), row);
      assert.deepEqual(
        actual.matches.map((h) => [
          Buffer.byteLength(text.slice(0, h.start)),
          Buffer.byteLength(text.slice(0, h.end)),
        ]),
        JSON.parse(gold.replaceAll("(", "[").replaceAll(")", "]")),
        row,
      );
    } finally {
      m.free();
    }
  }
  const m = await engine.compile("v:걷다");
  const asyncMatcher = await compileAsync("v:걷다");
  try {
    const text = "😀𐐀 x́ 걸으셨다\r\n걸었다 걸었다";
    const expected = m.search(text, options).matches;
    assert.equal(expected.length, 3);
    assert.deepEqual(
      expected,
      projected(m.search(text.normalize("NFC"), options).matches, text),
    );
    const b = Buffer.from(text);
    const flow = { workspaceBytes: 65536 };
    const check = async (chunks) => {
      const hits = [];
      const result = await asyncMatcher.visitByteStreamAsync(
        Readable.from(chunks),
        (h) => {
          hits.push(h);
        },
        options,
        flow,
      );
      assert.ok(result.inputExhausted);
      assert.deepEqual(hits, expected);
    };
    for (let i = 0; i <= b.length; i++)
      await check([b.subarray(0, i), b.subarray(i)]);
    await check(Array.from(b, (x) => Uint8Array.of(x)));
    for (let i = 0; i <= text.length; i++) {
      if (!text.slice(0, i).isWellFormed()) continue;
      const hits = [];
      await asyncMatcher.visitStreamAsync(
        Readable.from([text.slice(0, i), text.slice(i)]),
        (h) => {
          hits.push(h);
        },
        options,
        flow,
      );
      assert.deepEqual(hits, expected);
    }
    const batched = [];
    await asyncMatcher.visitBatchAsync(
      ["ᄀ", "ᅥᆯ었다", text],
      (i, h) => {
        batched.push([i, h]);
      },
      options,
      { inputCount: 3, inputBytes: 65536 },
    );
    assert.deepEqual(
      batched,
      expected.map((h) => [2, h]),
    );
    const regions = ["ᄀ", "ᅥᆯ었다", text].map((text, i) => ({
      text,
      location: {
        kind: "xml",
        story: "body",
        part: "word/document.xml",
        paragraph: i + 1,
        cells: [],
      },
    }));
    const hits = [];
    engine.visitDocument(
      { id: "test", format: "docx", pagesWithoutText: [], regions },
      m,
      ({ region, match: h }) => {
        hits.push([region, h.start, h.end]);
      },
    );
    assert.deepEqual(
      hits,
      expected.map((h) => [2, h.start, h.end]),
    );
    console.log(rows.length, b.length + 1, "byte splits, batch, document");
  } finally {
    m.free();
    asyncMatcher.free();
  }
} finally {
  engine.free();
}
