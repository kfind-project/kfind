import { createReadStream, createWriteStream } from "node:fs";
import { once } from "node:events";
import assert from "node:assert/strict";

async function* lines(path) {
  let tail = "";
  for await (const chunk of createReadStream(path, { encoding: "utf8" })) {
    const parts = (tail + chunk).split("\n");
    tail = parts.pop();
    yield* parts;
  }
  if (tail) yield tail;
}

const [input, shortOutput, longOutput] = process.argv.slice(2);
assert(input && shortOutput && longOutput,
  "usage: node join-wikimedia-throughput.mjs WIKIMEDIA_JSONL WIKIMEDIA_100MIB WIKIMEDIA_1GIB");
const outputs = [[shortOutput, 100], [longOutput, 1024]].map(([path, mib]) => ({
  stream: createWriteStream(path), budget: mib * 1024 ** 2, size: 0, done: false,
}));
for await (const row of lines(input)) {
  const text = Buffer.from(JSON.parse(row).text + "\n");
  for (const item of outputs) {
    if (item.done) continue;
    if (item.size + text.length > item.budget) {
      item.stream.end();
      item.done = true;
      continue;
    }
    item.size += text.length;
    if (!item.stream.write(text)) await once(item.stream, "drain");
  }
  if (outputs.every(({ done }) => done)) break;
}
for (const item of outputs) if (!item.done) item.stream.end();
