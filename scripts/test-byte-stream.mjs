import assert from "node:assert/strict";
import { Readable } from "node:stream";
import { compileAsync, createAsyncKfind } from "../packages/kfind/node.js";

const source = { scope: "raw" };
const flow = { workspaceBytes: 4096 };
const matcher = await compileAsync("평가", { mode: "literal" });
const split = (bytes) => Readable.from([...bytes].map((b) => Uint8Array.of(b)));
try {
  const text = "😀한".normalize("NFD") + "평가";
  const wide = Buffer.from("\ufeff" + text, "utf16le");
  for (const bytes of [
    Buffer.from(text),
    Buffer.from("\ufeff" + text),
    wide,
    Buffer.from(wide).swap16(),
  ]) {
    const found = [];
    const result = await matcher.visitByteStreamAsync(
      split(bytes),
      (h) => found.push([h.start, h.end]),
      source,
      flow,
    );
    assert.deepEqual(found, [[text.length - 2, text.length]]);
    assert.ok(result.inputExhausted);
  }
  for (const bytes of [[], [65]]) {
    assert.equal(
      (
        await matcher.visitByteStreamAsync(
          split(bytes),
          assert.fail,
          source,
          flow,
        )
      ).consumed,
      0,
    );
  }
} finally {
  matcher.free();
}

const pool = await createAsyncKfind({
  workers: 1,
  maxPendingRequests: 2,
  maxPendingBytes: 1024,
});
try {
  for (const encoding of ["cp949", "euc-kr"]) {
    const m = await pool.compile("갂", { mode: "literal" });
    try {
      const result = await m.visitByteStreamAsync(
        split([0x81, 0x41]),
        () => {},
        source,
        { ...flow, encoding },
      );
      assert.equal(result.consumed, 1);
    } finally {
      m.free();
    }
  }
  for (const bytes of [
    [0xff],
    [0xe1, 0x80],
    [0x41, 0],
    Buffer.from("%PDF-1.7\n"),
  ]) {
    const m = await pool.compile("x", { mode: "literal" });
    try {
      await assert.rejects(
        m.visitByteStreamAsync(split(bytes), assert.fail, source, flow),
        /binary input|encoded data|encoding/i,
      );
    } finally {
      m.free();
    }
  }
} finally {
  await pool.free();
}

const blocks = [
  "[걸][권한]었다.\n\n",
  ...Array(20).fill("x".repeat(1022) + "\n\n"),
  "[권한]: /docs\n\n",
];
for (const replayBytes of [1, 65536]) {
  const m = await compileAsync("v:걷다");
  try {
    const options = { scope: "text", extension: "md", details: true };
    const expected = [],
      actual = [];
    await m.visitMatchesAsync(
      blocks.join(""),
      (hit) => expected.push(hit),
      options,
    );
    assert.ok(expected.length);
    const run = m.visitStreamAsync(
      Readable.from(blocks),
      (hit) => actual.push(hit),
      options,
      { ...flow, replayBytes },
    );
    if (replayBytes === 1) await assert.rejects(run, /replayBytes/);
    else {
      assert.equal((await run).inputExhausted, true);
      assert.deepEqual(actual, expected);
    }
  } finally {
    m.free();
  }
}
