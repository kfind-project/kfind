import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";

const [native, data, cli, file] = process.argv.slice(2);
function run(program, args) {
  const child = spawnSync(program, args, {
    encoding: "utf8",
    maxBuffer: 128 * 1024 * 1024,
  });
  if (child.error) throw child.error;
  assert.equal(child.status, 0, child.stderr);
  assert.equal(child.stderr, "");
  return child.stdout.trim().split("\n").map(JSON.parse);
}
for (const flags of [[], ["--text"], ["--raw"]]) {
  const args = [...flags, "--json", "걷다", file];
  const rows = run(native, ["--data-dir", data, ...args]);
  const actual = run(process.execPath, [cli, ...args]).flatMap((hit) =>
    hit.atoms.map((atom) => [
      atom.core.start,
      atom.core.end,
      atom.token.start,
      atom.token.end,
      atom.origins.map((o) => o.rulePath),
    ]),
  );
  const expected = rows.flatMap(({ absolute_byte_offset: b, spans }) =>
    spans.map(({ core, token, origins }) => [
      b + core.start,
      b + core.end,
      b + token.start,
      b + token.end,
      origins.map((o) => o.rules),
    ]),
  );
  const offsets = [...new Set(expected.flatMap((row) => row.slice(0, 4)))].sort(
    (a, b) => a - b,
  );
  const positions = new Map();
  const hash = createHash("sha256");
  let index = 0,
    bytes = 0,
    units = 0;
  const decoder = new TextDecoder("utf8", { fatal: true, ignoreBOM: true });
  for await (const buffer of createReadStream(file)) {
    hash.update(buffer);
    let at = 0;
    while (index < offsets.length && offsets[index] <= bytes + buffer.length) {
      const offset = offsets[index++];
      units += decoder.decode(buffer.subarray(at, offset - bytes), {
        stream: true,
      }).length;
      positions.set(offset, units);
      at = offset - bytes;
    }
    units += decoder.decode(buffer.subarray(at), { stream: true }).length;
    bytes += buffer.length;
  }
  decoder.decode();
  assert.equal(expected.length, actual.length);
  for (const [i, row] of expected.entries()) {
    const ranges = row.slice(0, 4).map((n) => positions.get(n));
    assert.deepEqual(
      actual[i],
      [...ranges, row[4]],
      `atom ${i} at byte ${row[0]}`,
    );
  }
  console.log(
    JSON.stringify({
      file,
      bytes,
      flags,
      atoms: actual.length,
      source: hash.digest("hex"),
      results: createHash("sha256")
        .update(JSON.stringify(actual))
        .digest("hex"),
    }),
  );
}
