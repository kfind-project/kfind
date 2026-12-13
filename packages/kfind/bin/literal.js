import { createReadStream } from "node:fs";
import { mkdtemp, open, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { streamInput } from "./encoding.js";

export async function searchLiteral(chunks, command, search, write, binary) {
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

  await streamSource(chunks, command.encoding, visit, () => binary(total));
  return total;
}

export async function streamSession(chunks, requested, session, visit, binary) {
  let directory;
  let store;
  async function consume(text, encoding, eof) {
    if (!store) {
      visit(text, encoding, eof);
      const pending = session.takeReplayPrefix();
      if (pending === undefined) return;
      directory = await mkdtemp(join(tmpdir(), "kfind-presentation-"));
      store = await open(join(directory, "source"), "wx");
      await store.writeFile(pending);
      return;
    }
    if (!eof) {
      await store.writeFile(text);
      return;
    }
    await store.close();
    store = undefined;
    const replay = () =>
      createReadStream(join(directory, "source"), { encoding: "utf8" });
    for await (const part of replay()) session.scanReferences(part, false);
    session.scanReferences("", true);
    for await (const part of replay()) {
      visit(part, encoding);
    }
    visit("", encoding, true);
  }
  try {
    await streamSource(chunks, requested, consume, binary);
  } finally {
    try {
      if (store) await store.close();
    } finally {
      if (directory) await rm(directory, { recursive: true, force: true });
    }
  }
}

export async function streamSource(chunks, requested, visit, binary) {
  let spoolDirectory;
  let spool;
  let asciiPrefix;
  async function consume(text, encoding) {
    if (text.includes("\0")) {
      binary();
      return false;
    }
    if (!encoding) {
      // Delay the ASCII prefix until the decoder has selected an encoding.
      if (!spool) {
        if (asciiPrefix === undefined) {
          asciiPrefix = text;
          return true;
        }
        spoolDirectory = await mkdtemp(join(tmpdir(), "kfind-ascii-"));
        spool = await open(join(spoolDirectory, "source"), "wx");
        await spool.writeFile(asciiPrefix, "latin1");
        asciiPrefix = undefined;
      }
      await spool.writeFile(text, "latin1");
      return true;
    }
    if (spool) {
      await spool.close();
      spool = undefined;
      for await (const ascii of createReadStream(
        join(spoolDirectory, "source"),
        { encoding: "latin1" },
      )) {
        await visit(ascii, encoding);
      }
    }
    if (asciiPrefix !== undefined) {
      await visit(asciiPrefix, encoding);
      asciiPrefix = undefined;
    }
    if (text) await visit(text, encoding);
    return true;
  }

  try {
    const encoding = await streamInput(chunks, requested, consume);
    if (encoding) {
      await consume("", encoding);
      await visit("", encoding, true);
    }
  } finally {
    try {
      if (spool) await spool.close();
    } finally {
      if (spoolDirectory)
        await rm(spoolDirectory, { recursive: true, force: true });
    }
  }
}
