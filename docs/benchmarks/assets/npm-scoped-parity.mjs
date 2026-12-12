import { spawnSync } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [native, resources, nodeCli] = process.argv
  .slice(2)
  .map((path) => resolve(path));
const document =
  "사용자가 입력을 실제로 검증했다.\n\n사용자가 **입력**을 검증**했다**.\n\n자료를 확인했다.\n\n";
const section = document + "새 페이지를 열었습니다.\n\n".repeat(20_000);
const source = Buffer.from(section.repeat(4));
const folder = await mkdtemp(join(tmpdir(), "kfind-scope-parity-"));
const path = join(folder, "test.md");
await writeFile(path, source);

function run(bin, args, input) {
  const r = spawnSync(bin, args, {
    encoding: "utf8",
    input,
    maxBuffer: 16 * 1024 * 1024,
  });
  return {
    status: r.status,
    diagnostic: r.stderr.trim(),
    records: r.stdout.trim().split("\n").filter(Boolean).map(JSON.parse),
  };
}

function coordinates(spans) {
  const offsets = [...new Set(spans.flat())].sort((a, b) => a - b);
  const units = new Map();
  let previous = 0;
  let count = 0;
  for (const offset of offsets) {
    count += source.toString("utf8", previous, offset).length;
    units.set(offset, count);
    previous = offset;
  }
  return spans.map((row) => row.map((offset) => units.get(offset)));
}

try {
  for (const [mode, flags] of [
    ["raw", ["--raw"]],
    ["auto", []],
    ["text", ["--text"]],
  ]) {
    for (const query of ["n:입력 v:검증하다", "(n:입력 v:검증하다)|lit:자료"]) {
      for (const [inputMode, filename] of [
        ["file", path],
        ["stdin", "-"],
      ]) {
        const args = [...flags, "--json", query, filename];
        const input = inputMode === "stdin" ? source : undefined;
        const a = run(native, ["--data-dir", resources, ...args], input);
        const b = run(process.execPath, [nodeCli, ...args], input);
        const expected = coordinates(
          a.records.flatMap(({ spans, absolute_byte_offset: base }) =>
            (spans ?? []).map(({ core, token }) => [
              base + core.start,
              base + core.end,
              base + token.start,
              base + token.end,
            ]),
          ),
        );
        const actual = b.records.flatMap(({ atoms }) =>
          atoms.map(({ core, token }) => [
            core.start,
            core.end,
            token.start,
            token.end,
          ]),
        );
        console.log(
          JSON.stringify({
            bytes: source.length,
            mode,
            query,
            inputMode,
            native: {
              status: a.status,
              atoms: expected.length,
              diagnostic: a.diagnostic,
            },
            npm: {
              status: b.status,
              atoms: actual.length,
              diagnostic: b.diagnostic,
            },
            equal: JSON.stringify(expected) === JSON.stringify(actual),
          }),
        );
      }
    }
  }
} finally {
  await rm(folder, { recursive: true, force: true });
}
