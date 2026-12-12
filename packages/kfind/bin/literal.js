import { createReadStream } from "node:fs";
import { mkdtemp, open, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { streamInput } from "./encoding.js";

export async function searchLiteral(chunks, command, search, write, binary) {
  const overlap = command.query.length - 1;
  const needsEncoding = command.json && /^[\x00-\x7f]+$/u.test(command.query);
  let spoolDirectory;
  let spool;
  let asciiPrefix;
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

  async function consume(text, encoding) {
    if (text.includes("\0")) {
      binary();
      return false;
    }
    if (!encoding && needsEncoding) {
      // ASCII matches from an auto-detected prefix need the input's eventual
      // encoding in each JSON record. Keep that prefix on disk until selection.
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
    await visit(text, encoding);
    return true;
  }

  try {
    const encoding = await streamInput(chunks, command.encoding, consume);
    if (encoding) {
      await consume("", encoding);
      await visit("", encoding, true);
    }
    return total;
  } finally {
    try {
      if (spool) await spool.close();
    } finally {
      if (spoolDirectory)
        await rm(spoolDirectory, { recursive: true, force: true });
    }
  }
}
