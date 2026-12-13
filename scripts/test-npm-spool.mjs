import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(
  new URL("../packages/kfind/bin/kfind.js", import.meta.url),
);
const root = mkdtempSync(join(tmpdir(), "kfind-spool-"));
const denied = join(root, "denied");
const first = join(root, "a.txt");
const last = join(root, "b.txt");
try {
  mkdirSync(denied, { mode: 0o500 });
  writeFileSync(first, "x\n".repeat(131072) + "걸었다.");
  writeFileSync(last, "걸었다.");
  function check(store, code) {
    for (const args of [["--literal", "걸었다"], ["v:걷다"]]) {
      const result = spawnSync(
        process.execPath,
        [cli, "--raw", "--json", ...args, first, last],
        {
          env: { ...process.env, TMPDIR: store, TMP: store, TEMP: store },
          encoding: "utf8",
        },
      );
      assert.equal(result.status, 2, result.stderr);
      assert(
        result.stderr.includes("a.txt") && result.stderr.includes(code),
        result.stderr,
      );
      const match = JSON.parse(result.stdout);
      assert(match.path.endsWith("b.txt"));
      assert.equal(match.surface, "걸었다");
      assert.deepEqual(readdirSync(store), []);
    }
  }
  check(denied, "EACCES");
  // CI supplies a separate 64 KiB tmpfs for an actual mid-write failure.
  if (process.argv[2]) check(process.argv[2], "ENOSPC");
} finally {
  chmodSync(denied, 0o700);
  rmSync(root, { recursive: true, force: true });
}
