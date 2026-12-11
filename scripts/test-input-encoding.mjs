import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { decodeInput, inputEncoding } from "../packages/kfind/bin/encoding.js";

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
  assert.equal(decodeInput(bytes, encoding).text, text);
  assert.equal(decodeInput(Buffer.concat([bom, bytes]), encoding).text, text);
  assert.equal(decodeInput(Buffer.concat([bom, bytes])).text, text);
}
for (const alias of ["cp949", "euc-kr", "windows-949"]) {
  assert.equal(decodeInput(legacy, inputEncoding(alias)).text, text);
}
assert.throws(() => inputEncoding("latin1"));
for (const [text, hex] of [
  ["타입을 검증했다.", "c5b8c0d4c0bb20b0cbc1f5c7dfb4d92e"],
  ["표준을 검증했다.", "c7a5c1d8c0bb20b0cbc1f5c7dfb4d92e"],
  ["캐시를 검증했다.", "c4b3bdc3b8a620b0cbc1f5c7dfb4d92e"],
  ["트리를 검증했다.", "c6aeb8aeb8a620b0cbc1f5c7dfb4d92e"],
]) {
  assert.equal(decodeInput(Buffer.from(hex, "hex")).text, text);
}
assert.equal(decodeInput(Buffer.from("¡")).text, "¡");
assert.equal(decodeInput(Buffer.from("ASCII")).text, "ASCII");
const ascii = "a".repeat(128 * 1024 + 7);
assert.equal(
  decodeInput(Buffer.concat([Buffer.from(ascii), legacy])).text,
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
    assert.deepEqual(decodeInput(original), {
      text: prefix + expected,
      encoding: "cp949",
    });
    assert.deepEqual(decodeInput(Buffer.from(prefix + expected)), {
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
assert.equal(decodeInput(overlappingPrefix).encoding, "utf-8");
assert.equal(
  decodeInput(Buffer.concat([overlappingPrefix, syllables])).encoding,
  "cp949",
);
const outsideProbe = Buffer.concat([overlappingPrefix, Buffer.from("  "), syllables]);
assert.throws(() => decodeInput(outsideProbe), /utf-8/u);
assert.match(decodeInput(outsideProbe, "cp949").text, /^靜　.*가각$/u);
const spaces = Buffer.alloc(8192 - symbol.length - 2, 0x20);
assert.deepEqual(decodeInput(Buffer.concat([symbol, spaces, syllables])), {
  text: "※" + " ".repeat(spaces.length) + "가각",
  encoding: "cp949",
});
for (const insufficient of [
  Buffer.concat([symbol, spaces, Buffer.from(" "), syllables]),
  Buffer.from("a1d8ff20b0a1", "hex"), // Malformed CP949 before the Hangul evidence.
  symbol,
]) {
  assert.throws(() => decodeInput(insufficient), /--encoding/u);
}
for (const [encoding, bytes] of [
  ["auto", Buffer.from([0xff, 0x20])],
  ["utf-8", Buffer.from([0xea, 0xb0])],
  ["utf-8", Buffer.from([0xff, 0xfe, 0x00, 0xac])],
  ["cp949", Buffer.from([0xb0])],
  ["utf-16le", Buffer.from([0x61])],
  ["auto", Buffer.concat([Buffer.from("가"), Buffer.from([0xff])])],
]) {
  assert.throws(() => decodeInput(bytes, encoding));
}
for (const encoding of ["utf-16le", "utf-16be"]) {
  // An emoji straddles the decoder's chunk boundary after a BOM and ASCII.
  const filler = "a".repeat(8 * 1024 * 1024 - 2);
  const expected = filler + "🙂\r\n검증";
  const encoded = Buffer.from("\ufeff" + expected, "utf16le");
  if (encoding === "utf-16be") encoded.swap16();
  assert.deepEqual(decodeInput(encoded), { text: expected, encoding });
  // Truncating just after the leading surrogate must fail on the final flush.
  const truncated = encoded.subarray(0, 16 * 1024 * 1024);
  assert.throws(() => decodeInput(truncated), new RegExp(encoding, "u"));
  const afterBoundary = encoded.subarray(0, 16 * 1024 * 1024 + 1);
  assert.throws(() => decodeInput(afterBoundary), new RegExp(encoding, "u"));
}
const decoder = globalThis.TextDecoder;
const capacityError = Object.assign(new Error("Cannot create a longer string"), {
  code: "ERR_STRING_TOO_LONG",
});
try {
  // Reproduce the runtime error without allocating a maximum-length string in CI.
  globalThis.TextDecoder = class extends decoder {
    decode() {
      throw capacityError;
    }
  };
  assert.throws(
    () => decodeInput(Buffer.from("UTF-8"), "utf-8"),
    (error) => error === capacityError,
  );
} finally {
  globalThis.TextDecoder = decoder;
}
assert.throws(
  () => decodeInput(Buffer.from([0x80]), "utf-8"),
  /올바르지 않은 utf-8/u,
);
console.log("입력 인코딩 검증 통과");
