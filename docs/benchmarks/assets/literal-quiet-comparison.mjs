import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { performance } from "node:perf_hooks";

const [old, current, rg, corpus] = process.argv.slice(2);
assert(old && current && rg && corpus);
const query = "kfind-희귀-검색-표식-7d4b";
const kfindArgs = ["--literal", "--quiet", "--no-ignore"];
const ripgrepArgs = ["-F", "--quiet", "--no-ignore"];
const configurations = [
  ["old-auto", old, kfindArgs],
  ["current-auto", current, kfindArgs],
  ["old-utf8", old, [...kfindArgs, "--encoding", "utf-8"]],
  ["current-utf8", current, [...kfindArgs, "--encoding", "utf-8"]],
  ["ripgrep", rg, ripgrepArgs],
];

function scan([id, binary, options]) {
  const start = performance.now();
  const run = spawnSync("/usr/bin/time", ["-l", binary, ...options, "--", query, corpus], { encoding: "utf8" });
  const elapsed = performance.now() - start;
  assert.ifError(run.error);
  assert.equal(run.status, 1, `${id}: ${run.stderr}`);
  assert.equal(run.stdout, "", id);
  const rss = /^\s*(\d+)\s+maximum resident set size\s*$/mu.exec(run.stderr)?.[1];
  assert(rss, id);
  return { milliseconds: elapsed, maxRssBytes: Number(rss) };
}

for (const config of configurations) scan(config);
for (let round = 0; round < 5; round++) {
  for (const config of [...configurations.slice(round), ...configurations.slice(0, round)]) {
    const scans = Array.from({ length: 5 }, () => scan(config));
    console.log(JSON.stringify({ round: round + 1, id: config[0], scans }));
  }
}
