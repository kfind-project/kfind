import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";

const [base, candidate, data] = process.argv.slice(2);
const common = ["--raw", "--threads", "1", "--no-pager", "--data-dir", data];
const endings = ["냐", "느냐"];
const tails = ["", "고", "고요", "느니", "며", "면서", "는", "의", "다고", "x"];
const prefixes = ["", "시", "셨", "시겠", "었", "겠"];
const forms = prefixes.flatMap(prefix => endings.flatMap(ending => tails.map(tail => ({prefix, ending, tail}))));
const hash = value => createHash("sha256").update(value).digest("hex");
for (const [query, stem, honorific] of [["v:읽다", "읽", "읽으"], ["v:가다", "가", "가"], ["adj:좋다", "좋", "좋으"],
  ["v:알다", "알", "아"], ["이다", "학생이", "학생이"]]) {
  for (const normalization of ["NFC", "NFD"]) {
    const input = forms.map(({prefix, ending, tail}) =>
      (/^[시셨]/u.test(prefix) ? honorific : stem) + prefix + ending + tail + " 물었다.\n").join("").normalize(normalization);
    for (const flags of [[], ["--broad"], ["--exact"]]) {
      const records = [base, candidate].map(binary => {
        const run = spawnSync(binary, [...common, ...flags, "--json", "--", query, "-"], { input });
        assert.ifError(run.error);
        assert([0, 1].includes(run.status), run.stderr.toString());
        assert.equal(run.stderr.length, 0);
        return [run.status, hash(run.stdout), run.stdout.length];
      });
      assert.deepEqual(records[0], records[1], query);
      console.log(JSON.stringify({ query, normalization, flags, rows: forms.length, result: records[1] }));
    }
  }
}
for (const line of ["읽으시냐고 읽으셨느냐고요 읽겠냐며 읽느냐는 읽으시겠냐고", "읽다가 읽었다 읽으려고 읽고 읽었어요"]) {
  const input = (line + "\n").repeat(8192);
  let expected;
  for (let round = 0; round <= 5; round++) {
    const builds = Object.entries({ base, candidate });
    for (const [name, binary] of round % 2 ? builds.reverse() : builds) {
      const start = performance.now();
      const result = spawnSync("/usr/bin/time", ["-l", binary, ...common, "--count", "v:읽다", "-"],
        { input, encoding: "utf8" });
      const ms = performance.now() - start;
      assert.equal(result.status, 0, result.stderr);
      expected ??= result.stdout;
      assert.equal(result.stdout, expected);
      const rss = Number(result.stderr.match(/(\d+)\s+maximum resident set size/)[1]);
      console.log(JSON.stringify({ line, sha256: hash(input), round, name, ms, rss, count: Number(expected) }));
    }
  }
}
