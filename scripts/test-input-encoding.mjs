import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  decodeInput as decodeBuffered,
  streamInput,
  inputEncoding,
} from "../packages/kfind/bin/encoding.js";

function* chunks(bytes, width) {
  for (let start = 0; start < bytes.length; start += width) {
    yield bytes.subarray(start, start + width);
  }
}

async function decodeInput(bytes, encoding = "auto", width = 64 * 1024) {
  const parts = [];
  const selected = await streamInput(chunks(bytes, width), encoding, (part) => {
    parts.push(part);
    return true;
  });
  const streamed = { text: parts.join(""), encoding: selected };
  assert.deepEqual(streamed, decodeBuffered(bytes, encoding));
  return streamed;
}

const text = "뷁 똠 길을 걸었다.\r\n사용자가 검증했다.\n";
const legacy = Buffer.from(
  "94ee208c6320b1e6c0bb20b0c9befab4d92e0d0abbe7bfebc0dab0a120b0cbc1f5c7dfb4d92e0a",
  "hex",
);
const utf8 = Buffer.from(text);
const le = Buffer.from(text, "utf16le");
const be = Buffer.from(le).swap16();
for (const [encoding, bytes, bom] of [
  ["utf-8", utf8, Buffer.from([0xef, 0xbb, 0xbf])],
  ["utf-16le", le, Buffer.from([0xff, 0xfe])],
  ["utf-16be", be, Buffer.from([0xfe, 0xff])],
  ["cp949", legacy, Buffer.alloc(0)],
]) {
  for (const width of [1, 2, 3, 7]) {
    assert.equal((await decodeInput(bytes, encoding, width)).text, text);
    assert.equal(
      (await decodeInput(Buffer.concat([bom, bytes]), encoding, width)).text,
      text,
    );
    assert.equal(
      (await decodeInput(Buffer.concat([bom, bytes]), "auto", width)).text,
      text,
    );
  }
}
for (const encoding of ["utf-8", "utf-16le", "utf-16be"]) {
  const expected = "🙂\ufeff검증";
  const bytes = Buffer.from(
    "\ufeff" + expected,
    encoding === "utf-8" ? "utf8" : "utf16le",
  );
  if (encoding === "utf-16be") bytes.swap16();
  assert.deepEqual(await decodeInput(bytes, "auto", 1), {
    text: expected,
    encoding,
  });
}
const interiorBom = "ascii\ufeff🙂";
assert.equal(
  (await decodeInput(Buffer.from(interiorBom), "auto", 1)).text,
  interiorBom,
);
for (const alias of ["cp949", "euc-kr", "windows-949"]) {
  assert.equal((await decodeInput(legacy, inputEncoding(alias))).text, text);
}
assert.throws(() => inputEncoding("latin1"));
for (const [text, hex] of [
  ["타입을 검증했다.", "c5b8c0d4c0bb20b0cbc1f5c7dfb4d92e"],
  ["표준을 검증했다.", "c7a5c1d8c0bb20b0cbc1f5c7dfb4d92e"],
  ["캐시를 검증했다.", "c4b3bdc3b8a620b0cbc1f5c7dfb4d92e"],
  ["트리를 검증했다.", "c6aeb8aeb8a620b0cbc1f5c7dfb4d92e"],
]) {
  assert.equal((await decodeInput(Buffer.from(hex, "hex"))).text, text);
}
assert.equal((await decodeInput(Buffer.from("¡"))).text, "¡");
assert.equal((await decodeInput(Buffer.from("ASCII"))).text, "ASCII");
const ascii = "a".repeat(128 * 1024 + 7);
assert.equal(
  (await decodeInput(Buffer.concat([Buffer.from(ascii), legacy]))).text,
  ascii + text,
);
const fixture = new URL(
  "../data/fixtures/input-encoding-cp949.tsv",
  import.meta.url,
);
for (const line of readFileSync(fixture, "utf8").trimEnd().split("\n")) {
  const [expected, hex] = line.split("\t");
  for (const prefix of ["", ascii]) {
    const original = Buffer.concat([
      Buffer.from(prefix),
      Buffer.from(hex, "hex"),
    ]);
    assert.deepEqual(await decodeInput(original), {
      text: prefix + expected,
      encoding: "cp949",
    });
    assert.deepEqual(await decodeInput(Buffer.from(prefix + expected)), {
      text: prefix + expected,
      encoding: "utf-8",
    });
  }
}
const symbol = Buffer.from("a1d8", "hex");
const syllables = Buffer.from("b0a1b0a2", "hex");
const overlappingLead = Buffer.from("f0a1a1a1", "hex");
const overlappingPrefix = Buffer.concat([
  overlappingLead,
  Buffer.alloc(8192 - overlappingLead.length - 2, 0x20),
]);
assert.equal((await decodeInput(overlappingPrefix)).encoding, "utf-8");
assert.equal(
  (await decodeInput(Buffer.concat([overlappingPrefix, syllables]), "auto", 3))
    .encoding,
  "cp949",
);
const outsideProbe = Buffer.concat([
  overlappingPrefix,
  Buffer.from("  "),
  syllables,
]);
await assert.rejects(decodeInput(outsideProbe), /utf-8/u);
assert.match((await decodeInput(outsideProbe, "cp949")).text, /^靜　.*가각$/u);
const spaces = Buffer.alloc(8192 - symbol.length - 2, 0x20);
assert.deepEqual(
  await decodeInput(Buffer.concat([symbol, spaces, syllables])),
  {
    text: "※" + " ".repeat(spaces.length) + "가각",
    encoding: "cp949",
  },
);
for (const insufficient of [
  Buffer.concat([symbol, spaces, Buffer.from(" "), syllables]),
  Buffer.from("a1d8ff20b0a1", "hex"), // Malformed CP949 before the Hangul evidence.
  symbol,
]) {
  await assert.rejects(decodeInput(insufficient), /--encoding/u);
}
for (const [encoding, bytes] of [
  ["auto", Buffer.from([0xff, 0x20])],
  ["utf-8", Buffer.from([0xea, 0xb0])],
  ["utf-8", Buffer.from([0xff, 0xfe, 0x00, 0xac])],
  ["cp949", Buffer.from([0xb0])],
  ["utf-16le", Buffer.from([0x61])],
  ["auto", Buffer.concat([Buffer.from("가"), Buffer.from([0xff])])],
]) {
  await assert.rejects(decodeInput(bytes, encoding, 1));
  assert.throws(() => decodeBuffered(bytes, encoding));
}
for (const encoding of ["utf-16le", "utf-16be"]) {
  // An emoji straddles the decoder's chunk boundary after a BOM and ASCII.
  const filler = "a".repeat(8 * 1024 * 1024 - 2);
  const expected = filler + "🙂\r\n검증";
  const encoded = Buffer.from("\ufeff" + expected, "utf16le");
  if (encoding === "utf-16be") encoded.swap16();
  assert.deepEqual(await decodeInput(encoded), { text: expected, encoding });
  // Truncating just after the leading surrogate must fail on the final flush.
  const truncated = encoded.subarray(0, 16 * 1024 * 1024);
  await assert.rejects(decodeInput(truncated), new RegExp(encoding, "u"));
  const afterBoundary = encoded.subarray(0, 16 * 1024 * 1024 + 1);
  await assert.rejects(decodeInput(afterBoundary), new RegExp(encoding, "u"));
}
const decoder = globalThis.TextDecoder;
const capacityError = Object.assign(
  new Error("Cannot create a longer string"),
  {
    code: "ERR_STRING_TOO_LONG",
  },
);
try {
  // Reproduce the runtime error without allocating a maximum-length string in CI.
  globalThis.TextDecoder = class extends decoder {
    decode() {
      throw capacityError;
    }
  };
  await assert.rejects(
    decodeInput(Buffer.from("UTF-8"), "utf-8"),
    (error) => error === capacityError,
  );
} finally {
  globalThis.TextDecoder = decoder;
}
await assert.rejects(
  decodeInput(Buffer.from([0x80]), "utf-8"),
  /올바르지 않은 utf-8/u,
);
console.log("입력 인코딩 검증 통과");
