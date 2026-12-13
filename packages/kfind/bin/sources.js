import { randomUUID } from "node:crypto";
import {
  closeSync,
  openSync,
  opendirSync,
  readSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, sep } from "node:path";

const excluded = new Set([".git", "node_modules", "target"]);

// Both inputs are sorted by UTF-16 code units. Advance only the selected
// stream so search and output backpressure also bound traversal.
function* merge(left, right) {
  try {
    let a = left.next(),
      b = right.next();
    while (!a.done && !b.done) {
      if (a.value <= b.value) {
        yield a.value;
        a = left.next();
      } else {
        yield b.value;
        b = right.next();
      }
    }
    if (!a.done) {
      yield a.value;
      yield* left;
    }
    if (!b.done) {
      yield b.value;
      yield* right;
    }
  } finally {
    left.return?.();
    right.return?.();
  }
}

export function mergeSources(streams) {
  while (streams.length > 1) {
    const next = [];
    for (let i = 0; i < streams.length; i += 2) {
      next.push(
        i + 1 < streams.length ? merge(streams[i], streams[i + 1]) : streams[i],
      );
    }
    streams = next;
  }
  return streams[0] ?? [];
}

// NUL cannot occur in a file name. Keep UTF-16 code units across arbitrary
// read boundaries, including surrogate pairs and newlines in names.
function* readRun(fd) {
  const buffer = Buffer.allocUnsafe(65536);
  let at = 0,
    tail = "";
  for (;;) {
    const bytes = readSync(fd, buffer, 0, buffer.length, at);
    if (bytes === 0) break;
    if (bytes < 2) throw new Error("truncated directory run");
    at += bytes - (bytes % 2);
    const names = (
      tail + buffer.toString("utf16le", 0, bytes - (bytes % 2))
    ).split("\0");
    tail = names.pop();
    yield* names;
  }
  if (tail) throw new Error("truncated directory entry");
}

function spill(names, handles) {
  const path = join(tmpdir(), `kfind-${randomUUID()}`);
  const fd = openSync(path, "wx+", 0o600);
  handles.add(fd);
  unlinkSync(path);
  let batch = "";
  for (const name of names) {
    batch += name + "\0";
    if (batch.length >= 32768) {
      writeFileSync(fd, batch, "utf16le");
      batch = "";
    }
  }
  if (batch) writeFileSync(fd, batch, "utf16le");
  return fd;
}

function* entries(directory, root) {
  const handles = new Set();
  const runs = [];
  let names = [];
  let units = 0;
  try {
    const dir = opendirSync(directory, { bufferSize: 256 });
    try {
      for (let entry; (entry = dir.readSync());) {
        let name = entry.name;
        if (entry.isDirectory()) {
          if (
            excluded.has(name) ||
            (name === "build" && directory === join(root, "site"))
          )
            continue;
          name += sep;
        } else if (!entry.isFile()) continue;
        names.push(name);
        units += name.length;
        if (names.length < 32768 && units < 524288) continue;
        let fd = spill(names.sort(), handles);
        // Carry equal-sized runs into the next level, keeping one per level.
        for (let level = 0; ; level++) {
          const other = runs[level];
          if (other === undefined) {
            runs[level] = fd;
            break;
          }
          const merged = spill(merge(readRun(other), readRun(fd)), handles);
          for (const old of [other, fd]) {
            handles.delete(old);
            closeSync(old);
          }
          runs[level] = undefined;
          fd = merged;
        }
        names = [];
        units = 0;
      }
    } finally {
      dir.closeSync();
    }
    const streams = runs.filter((fd) => fd !== undefined).map(readRun);
    streams.push(names.sort().values());
    yield* mergeSources(streams);
  } finally {
    for (const fd of handles) closeSync(fd);
  }
}

export function* filesInOrder(directory, reportError, root = directory) {
  try {
    const prefix = directory.endsWith(sep) ? directory : directory + sep;
    for (const key of entries(directory, root)) {
      if (key.endsWith(sep)) {
        yield* filesInOrder(prefix + key.slice(0, -1), reportError, root);
      } else yield prefix + key;
    }
  } catch (error) {
    reportError(directory, error);
  }
}
