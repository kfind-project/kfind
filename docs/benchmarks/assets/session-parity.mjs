import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [native, data, pkg] = process.argv.slice(2).map((p) => resolve(p));
const cli = join(pkg, "bin/kfind.js");
const iconv = createRequire(cli)("iconv-lite");
const { createKfind } = await import(pathToFileURL(join(pkg, "node.js")));
const engine = await createKfind();
const directory = mkdtempSync(join(tmpdir(), "session-parity-"));
const path = join(directory, "sample.md");
const policies = [
  ["걷다", {}],
  ["걷다", { mode: "exact" }],
  ["걷다", { mode: "broad" }],
  ["(길|산) 걷다", { fuzzy: true, precise: true }],
  ["검증", { derived: true, fuzzy: true }],
  ["v:걷다", {}],
  ["v:걷다", { mode: "exact" }],
  ["v:걷다", { mode: "broad" }],
  ["걸었다", { mode: "literal" }],
  ["n:검증", { derived: true }],
  ["(n:길|n:산) v:걷다", {}],
  ["v:걷다", { fuzzy: true }],
  ["v:걷다", { precise: true }],
  ["v:걷다", { fuzzy: true, precise: true }],
];

function run(exe, args, input) {
  const result = spawnSync(exe, args, { input, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stderr, "");
  return result.stdout.trim().split("\n").map(JSON.parse);
}

let checked = 0;
try {
  for (const encoding of ["utf-8", "cp949", "utf-16le", "utf-16be"]) {
    const line = "길을 걸었다.\r\n입력을 검증했다.\n\n";
    const text =
      line +
      "오늘 일정이 있습니다.\n".repeat(3500) +
      (encoding === "cp949" ? line : "😀 " + line.normalize("NFD")) +
      "\n길을 걸엇다.\n\n검증**했다**.\n";
    const bytes = iconv.encode(text, encoding);
    assert.equal(iconv.decode(bytes, encoding), text);
    writeFileSync(path, bytes);
    const utf8 = Buffer.from(text);
    for (const [query, policy] of policies) {
      const matcher = await engine.compile(query, policy);
      for (const scope of ["raw", "auto", "text"]) {
        const flags = Object.entries(policy).map(
          ([k, v]) => "--" + (k === "mode" ? v : k),
        );
        if (scope !== "auto") flags.push("--" + scope);
        const args = [...flags, "--json", "--encoding", encoding, query];
        for (const file of [true, false]) {
          const options = { scope, details: true, extension: file ? "md" : "" };
          const full = matcher.search(text, options);
          const session = matcher.session(256 * 1024 * 1024, options);
          const matches = [];
          let progress;
          for (let start = 0; start < text.length;) {
            let end = Math.min(start + 257 + (start % 4093), text.length);
            if (text.codePointAt(end - 1) > 0xffff) end++;
            progress = session.push(
              text.slice(start, end),
              end === text.length,
              (hit) => {
                matches.push(hit);
              },
            );
            start = end;
          }
          session.free();
          assert.deepEqual({ matches, progress }, full);
          const input = file ? undefined : bytes;
          const params = [...args, file ? path : "-"];
          const npm = run(process.execPath, [cli, ...params], input);
          const rust = run(native, ["--data-dir", data, ...params], input);
          const hits = npm.map(
            ({
              path,
              line,
              column,
              surface,
              inputEncoding,
              offsetUnit,
              ...hit
            }) => {
              assert.equal(surface, text.slice(hit.start, hit.end));
              assert.equal(inputEncoding, encoding);
              assert.equal(offsetUnit, "utf16-code-units");
              return hit;
            },
          );
          assert.deepEqual(hits, full.matches);
          const expected = rust.flatMap(
            ({ absolute_byte_offset: base, spans }) => {
              const position = (n) => utf8.toString("utf8", 0, base + n).length;
              const range = ({ start, end }) => ({
                start: position(start),
                end: position(end),
              });
              return spans.map(({ core, token, origins }) => ({
                core: range(core),
                token: range(token),
                rules: origins.map((o) => o.rules),
              }));
            },
          );
          const actual = hits.flatMap((hit) =>
            hit.atoms.map(({ core, token, origins }) => ({
              core,
              token,
              rules: origins.map((o) => o.rulePath),
            })),
          );
          assert.deepEqual(actual, expected);
          checked++;
          console.log(
            JSON.stringify({
              checked,
              encoding,
              query,
              policy,
              scope,
              file,
              matches: hits.length,
            }),
          );
        }
      }
      matcher.free();
    }
  }
} finally {
  engine.free();
  rmSync(directory, { recursive: true, force: true });
}
