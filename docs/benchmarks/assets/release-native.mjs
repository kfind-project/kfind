import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { resolve } from "node:path";

const [kind, baseline, candidate, data, input, onlyScope] = process.argv.slice(2);
assert(["startup", "large"].includes(kind) && input,
  "usage: node release-native.mjs startup|large BASELINE CANDIDATE RESOURCE_DIR EMPTY_DIR_OR_CORPUS [Raw|Auto|Text]");
const binaries = [resolve(baseline), resolve(candidate)];
const workload = resolve(input);
const small = "data/generated/README.md";
const source = "사람은 받을 수 있도록 걸었다. 받을 수 있돋록 안내한다.\n";
const scopes = [["Raw", ["--raw"]], ["Auto", []], ["Text", ["--text"]]];
const queryForms = [["literal", "--literal", "있도록"], ["noun", "n:사람"],
  ["predicate", "v:걷다"], ["verb", "v:있다"], ["untagged", "있다"], ["particle", "j:는"]];
const options = [["Smart", []], ["Fuzzy", ["--fuzzy"]], ["Precise", ["--precise"]]];
const cases = [];
if (kind === "large") {
  for (const [name, mode] of scopes) {
    if (onlyScope && onlyScope !== name) continue;
    cases.push([name, ["--data-dir", data, ...mode, "--threads", "1", "걷다", workload], undefined]);
  }
} else {
  for (const [profile, resource, flags] of [["embedded-empty", workload, ["--embedded"]],
    ["embedded-installed", data, ["--embedded"]], ["full-pos", data, []]]) {
    const prefix = ["--data-dir", resource, ...flags, "--raw", "--no-pager"];
    for (const [queryName, ...query] of queryForms) {
      for (const [policy, mode] of options) {
        if (queryName === "literal" && policy !== "Smart") continue;
        if (profile.startsWith("embedded") && queryName === "untagged" && policy !== "Smart") continue;
        cases.push([profile + "/" + policy + "/" + queryName, [...prefix, ...mode, ...query, "-"], source]);
      }
    }
  }
  cases.push(["small-file", ["--embedded", "--data-dir", data, "--raw", "v:있다", small], undefined]);
  cases.push(["repository", ["--data-dir", data, "--threads", "1", "v:걷다", "crates"], undefined]);
  cases.push(["process-and-version", ["--version"], undefined]);
}
assert(cases.length, "no matching workload");

const hash = bytes => createHash("sha256").update(bytes).digest("hex");
for (const [name, args, stdin] of cases) {
  const samples = binaries.map(() => []);
  for (let i = 0; i < 6; i++) {
    for (const index of i % 2 ? [1, 0] : [0, 1]) {
      const binary = binaries[index];
      const [command, parameters] = kind === "large" ?
        ["/usr/bin/time", ["-l", binary, "--count", ...args]] : [binary, args];
      const started = performance.now();
      const run = spawnSync(command, parameters,
        { input: stdin, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 });
      const elapsed = performance.now() - started;
      assert.ifError(run.error);
      const rss = Number(run.stderr.match(/(\d+)\s+maximum resident set size/u)?.[1]) || undefined;
      if (kind === "large") assert([0, 1].includes(run.status) && rss > 0, run.stderr);
      if (i > 0) samples[index].push({
        elapsed, rss, stdout: hash(run.stdout), status: run.status,
        ...(kind !== "large" ? { diagnostic: run.stderr } : { count: run.stdout.trim() }),
      });
    }
  }
  console.log(JSON.stringify({name, args, stdinSha256: stdin === undefined ? null : hash(stdin), samples}));
}
