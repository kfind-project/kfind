import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
const [pkg, bin, data] = process.argv.slice(2);
const { createKfind } = await import(resolve(pkg, "node.js"));
const engine = await createKfind({ resourceProfile: "standard" });
const groups = new Map();
const text = readFileSync("data/rules/compound-verbs.rs", "utf8");
for (const [, first, link, whole] of text.matchAll(
  /Compound::\w+\("(.+?)", "(.+?)", "(.+?)",/g,
)) {
  const head = whole.slice(link.length);
  for (const [role, q] of Object.entries({ W: whole, F: first, H: head })) {
    if (!groups.has(q)) groups.set(q, []);
    for (const norm of ["NFC", "NFD"])
      groups
        .get(q)
        .push({
          role,
          whole,
          norm,
          row: ("😀 " + whole + " " + whole + "힣").normalize(norm),
          target: (role === "H" ? head : whole).normalize(norm),
        });
  }
}
console.log("query\trole\twhole\tnorm\texpected\tactual\tsuffix");
try {
  for (const [q, items] of groups) {
    const query = "v:" + q;
    const matcher = await engine.compile(query);
    const input = items.map((x) => x.row + "\n").join("");
    try {
      const result = await matcher.search(input, {
        scope: "raw",
        details: true,
      });
      assert.equal(result.progress.verification, "complete");
      const cli = spawnSync(
        bin,
        ["--data-dir", data, "--threads", "1", "--raw", "--json", query],
        { input, encoding: "utf8" },
      );
      assert.ok([0, 1].includes(cli.status), cli.stderr);
      const hits = cli.stdout
        .trim()
        .split("\n")
        .filter(Boolean)
        .map((x) => JSON.parse(x))
        .flatMap(({ absolute_byte_offset: o, spans }) =>
          spans.map(({ token: t }) => [o + t.start, o + t.end]),
        );
      assert.deepEqual(
        hits,
        result.matches.map((m) =>
          [m.start, m.end].map((i) => Buffer.byteLength(input.slice(0, i))),
        ),
        q,
      );
      let offset = 0;
      for (const { role, whole, norm, row, target } of items) {
        const end = offset + row.lastIndexOf(" ");
        const ranges = result.matches
          .filter((m) => m.start >= offset && m.start < end)
          .map((m) => [m.start - offset, m.end - offset].join("-"));
        const suffix = result.matches.filter(
          (m) => m.start > end && m.start < offset + row.length,
        );
        console.log(
          [
            q,
            role,
            whole,
            norm,
            [end - offset - target.length, end - offset].join("-"),
            ranges.join(",") || "-",
            suffix.length,
          ].join("\t"),
        );
        offset += row.length + 1;
      }
    } finally {
      matcher.free();
    }
  }
} finally {
  engine.free();
}
