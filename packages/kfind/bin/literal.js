import { randomUUID } from "node:crypto";
import { open, unlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { streamInput } from "./encoding.js";

export async function replayStore() {
  const path = join(tmpdir(), `kfind-${randomUUID()}`);
  const file = await open(path, "wx+", 0o600);
  // Request deletion before writing any source. Windows can defer removal
  // until the last handle closes, including on process termination.
  try {
    await unlink(path);
  } catch (error) {
    await file.close();
    throw error;
  }
  return {
    write: (text) => file.writeFile(text),
    read: (highWaterMark) =>
      file.createReadStream({
        start: 0,
        encoding: "utf8",
        autoClose: false,
        highWaterMark,
      }),
    close: () => file.close(),
  };
}

export async function searchLiteral(
  chunks,
  command,
  search,
  write,
  binary,
  sourceKind,
) {
  const overlap = command.query.length - 1;
  let pending = "";
  let total = 0;
  const position = { offset: 0, line: 1, lineStart: 0, consumed: 0 };

  async function visit(text, encoding, final = false) {
    const source = pending + text;
    let frontier = final ? source.length : source.length - overlap;
    if (frontier <= 0) {
      pending = source;
      return;
    }
    // Every returned literal consumes its entire, nonoverlapping source span.
    // Literal compilation uses the physical substring without normalization.
    // A window without that substring needs no WASM input or result allocation.
    const matches = source.includes(command.query) ? search(source) : [];
    frontier = Math.max(frontier, matches.at(-1)?.end ?? 0);
    // The retained window starts at a Unicode scalar boundary.
    const boundary = source.charCodeAt(frontier);
    if (boundary >= 0xdc00 && boundary <= 0xdfff) frontier -= 1;
    position.consumed = frontier;
    total += await write(source, matches, encoding, position);
    pending = source.slice(frontier);
  }

  await streamSource(
    chunks,
    command.encoding,
    visit,
    (early) => binary(total, early),
    sourceKind,
  );
  return total;
}

export async function streamSession(
  chunks,
  requested,
  session,
  visit,
  binary,
  sourceKind,
) {
  let store;
  async function consume(text, encoding, eof) {
    if (!store) {
      visit(text, encoding, eof);
      const pending = session.takeReplayPrefix();
      if (pending === undefined) return;
      store = await replayStore();
      await store.write(pending);
      return;
    }
    if (!eof) {
      await store.write(text);
      return;
    }
    for await (const part of store.read()) session.scanReferences(part, false);
    session.scanReferences("", true);
    for await (const part of store.read()) {
      visit(part, encoding);
    }
    visit("", encoding, true);
  }
  try {
    await streamSource(chunks, requested, consume, binary, sourceKind);
  } finally {
    await store?.close();
  }
}

export async function streamSource(
  chunks,
  requested,
  visit,
  binary,
  sourceKind,
) {
  let spool;
  let asciiPrefix;
  async function consume(text, encoding) {
    if (text.includes("\0")) {
      binary(false);
      return false;
    }
    if (!encoding) {
      // Delay the ASCII prefix until the decoder has selected an encoding.
      if (!spool) {
        if (asciiPrefix === undefined) {
          asciiPrefix = text;
          return true;
        }
        spool = await replayStore();
        await spool.write(asciiPrefix);
        asciiPrefix = undefined;
      }
      await spool.write(text);
      return true;
    }
    if (spool) {
      for await (const ascii of spool.read()) {
        await visit(ascii, encoding);
      }
      await spool.close();
      spool = undefined;
    }
    if (asciiPrefix !== undefined) {
      await visit(asciiPrefix, encoding);
      asciiPrefix = undefined;
    }
    if (text) await visit(text, encoding);
    return true;
  }

  try {
    const encoding = await streamInput(
      chunks,
      requested,
      consume,
      () => binary(true),
      sourceKind,
    );
    if (encoding) {
      await consume("", encoding);
      await visit("", encoding, true);
    }
  } finally {
    await spool?.close();
  }
}
