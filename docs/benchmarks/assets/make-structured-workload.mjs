import assert from "node:assert/strict";
import { closeSync, openSync, writeSync } from "node:fs";

const [kind, size, output] = process.argv.slice(2);
const bytes = Number(size);
assert(Number.isSafeInteger(bytes) && bytes > 0 && output,
  "usage: node make-structured-workload.mjs plain|long-paragraph|dense|references|comments BYTE_BUDGET OUTPUT");

const workloads = {
  plain: ["다시 걸었다.\n\n", "작업 순서와 필요한 자료를 확인합니다.\n\n", "마지막에도 다시 걸었다.\n"],
  "long-paragraph": ["다시 걸었다.\n", "작업 순서와 필요한 자료를 확인합니다.\n", "마지막에도 다시 걸었다.\n"],
  dense: ["", "다시 **걸**었다. 여기도 걸었다.\n\n", ""],
  references: ["[**걸**][route]었다.\n\n", "확정한 자료에는 [관련 목록][missing]을 남깁니다.\n\n", "[route]: /guide\n\n"],
  comments: ["", "let status = true;\n// 다시 **걸**었다.\n\n", ""],
};
assert(Object.hasOwn(workloads, kind), `unknown workload ${kind}`);
const [prefix, repeat, tail] = workloads[kind].map((part) => Buffer.from(part));
assert(bytes >= prefix.length + repeat.length + tail.length);
const copies = Math.floor((bytes - prefix.length - tail.length) / repeat.length);
const blockCopies = Math.max(1, Math.floor(1024 ** 2 / repeat.length));
const block = Buffer.from(repeat.toString().repeat(blockCopies));
const fd = openSync(output, "w");
try {
  writeSync(fd, prefix);
  let remaining = copies;
  while (remaining > 0) {
    const count = Math.min(remaining, blockCopies);
    writeSync(fd, block.subarray(0, count * repeat.length));
    remaining -= count;
  }
  writeSync(fd, tail);
} finally {
  closeSync(fd);
}
