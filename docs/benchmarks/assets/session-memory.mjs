import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { snapshot } from "./wasm-memory-probe.mjs";

const { createKfind } = await import(pathToFileURL(resolve(process.argv[2])));
const engine = await createKfind();
const matcher = await engine.compile("v:걷다");
const session = matcher.session(256 * 1024 * 1024, {
  scope: "raw",
  details: true,
});
const block = Buffer.alloc(1024 * 1024);
block.fill(Buffer.from(" ", "utf16le"));
const header = Buffer.from("그는 길을 걸었다.\n", "utf16le");
const line = Buffer.from("오늘 일정이 있습니다.\n", "utf16le");
header.copy(block);
for (let i = header.length; i + line.length <= block.length; i += line.length) {
  line.copy(block, i);
}
const decoder = new TextDecoder("utf-16le", { fatal: true });
const peak = { linear: 0, heapUsed: 0, external: 0, pending: 0, window: 0 };
let matches = 0;
function emit(match, surface) {
  assert.equal(surface, "걸었다");
  assert.equal(match.start, matches * (block.length / 2) + 6);
  matches++;
}
try {
  for (let i = 1; i <= 2048; i++) {
    for (let start = 0; start < block.length; start += 65536) {
      const text = decoder.decode(block.subarray(start, start + 65536), {
        stream: true,
      });
      peak.window = Math.max(
        peak.window,
        session.pendingBytes + Buffer.byteLength(text),
      );
      session.push(text, false, emit);
      peak.pending = Math.max(peak.pending, session.pendingBytes);
      const memory = snapshot();
      for (const field of ["linear", "heapUsed", "external"]) {
        peak[field] = Math.max(peak[field], memory[field]);
      }
    }
    if ([1, 16, 100, 256, 1024, 2048].includes(i)) {
      console.log(JSON.stringify({ MiB: i, matches, ...peak }));
    }
  }
  assert.equal(
    session.push(decoder.decode(), true, emit).verification,
    "complete",
  );
  assert.equal(matches, 2048);
} finally {
  session.free();
  matcher.free();
  engine.free();
}
