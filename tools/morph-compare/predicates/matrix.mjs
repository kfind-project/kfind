import assert from "node:assert/strict";
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { resolve } from "node:path";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";
const [pkg, bin, data, basePkg] = process.argv.slice(2);
const { createKfind } = await import(resolve(pkg, "node.js"));
const bytes = (name) => readFileSync(resolve(data, name));
const resources = {
  fullPos: bytes("lexicon.bin"),
  component: bytes("morphology-component-compact.kfc"),
  enrichedPredicates: bytes("predicates.enriched.tsv").toString(),
};
const source = { scope: "raw", details: true };
const probes = [
  ["v:받아쓰다", "받아썼다"],
  ["v:집다", "집어넣었다"],
  ["v:걷다", "돈을 걸었다"],
  ["v:붙이다", "걷어붙여봤다"],
  ["v:기다", "기어올랐다"],
  ["v:알다", "알아들었다"],
];
for (const resourceProfile of ["minimal", "standard", "full"]) {
  const e = await createKfind({ resourceProfile });
  try {
    for (const [query, text] of probes) {
      const result = await e.search(text, query, source);
      const cli = spawnSync(
        bin,
        [
          "--resource-profile",
          resourceProfile,
          "--data-dir",
          data,
          "--raw",
          "--json",
          query,
        ],
        { input: text, encoding: "utf8" },
      );
      assert.ok([0, 1].includes(cli.status), cli.stderr);
      const surfaces = result.matches.map((m) => text.slice(m.start, m.end));
      assert.deepEqual(
        surfaces,
        cli.stdout ? JSON.parse(cli.stdout).spans.map((s) => s.surface) : [],
      );
      console.log(resourceProfile, query, surfaces);
    }
  } finally {
    e.free();
  }
}
for (const dir of [basePkg, pkg]) {
  const { Kfind, SearchPreparation } = await import(
    resolve(dir, "node/kfind.js")
  );
  const noComponent = Kfind.withResources({
    fullPos: resources.fullPos,
    enrichedPredicates: resources.enrichedPredicates,
  });
  try {
    const p = new SearchPreparation("v:집다", source, true);
    assert.deepEqual(p.plan(noComponent), ["component"]);
    assert.throws(
      () => p.search(noComponent, "집어넣었다"),
      /component resource is required/,
    );
  } finally {
    noComponent.free();
  }
  for (const remove of [false, true]) {
    const enrichedPredicates = remove
      ? resources.enrichedPredicates
          .split("\n")
          .filter((row) => !/^(받아|손|악|못)쓰다\t/.test(row))
          .join("\n")
      : resources.enrichedPredicates;
    const e = Kfind.withResources({ ...resources, enrichedPredicates });
    try {
      for (const head of ["받아", "손", "악", "못"]) {
        const q = new SearchPreparation("v:" + head + "쓰다", source, true);
        q.plan(e);
        const text = ["써", "썼다", "쌌다"].map((t) => head + t).join(" ");
        const actual = q
          .search(e, text)
          .matches.map((m) => text.slice(m.start, m.end));
        assert.deepEqual(
          actual,
          dir === pkg
            ? [head + "써", head + "썼다"]
            : remove
              ? [head + "쌌다"]
              : [head + "써", head + "쌌다"],
        );
      }
    } finally {
      e.free();
    }
  }
}
const e = await createKfind({ resourceProfile: "standard" });
const temp = mkdtempSync(resolve(tmpdir(), "kfind-span-"));
try {
  for (const [query, text, mode, expected] of [
    ["v:집다", "집어넣었다", "exact", []],
    ["v:갈다", "갈아입었다", "exact", []],
    ["v:갈다", "갈아입었다", "broad", ["갈아"]],
    ["v:갈다", "갈아입었다", "fuzzy", ["갈아입었다"]],
    ["v:갈다", "갈아입었다", "precise", ["갈아입었다"]],
    ["v:갈다", "갈아입었다", "smart", ["갈아입었다"]],
    ["v:집다", "집어넣었다", "broad", ["집어"]],
    ["v:붙이다", "걷어붙여봤다", "broad", ["붙여봤다"]],
    ["v:걷다", "길을 걷 다", "fuzzy", ["걷 다"]],
    ["v:걷다", "걸어봣다", "fuzzy", ["걸어봣다"]],
    ["v:받아쓰다", "🌿 받아썼다", "fuzzy", ["받아썼다"]],
    ["v:집다", "🌿 집어넣었다", "smart", ["집어넣었다"]],
    ["v:붙이다", "🌿 걷어붙여봤다", "smart", ["붙여봤다"]],
  ]) {
    const settings =
      mode === "fuzzy"
        ? { fuzzy: true }
        : mode === "precise"
          ? { precise: true }
          : { mode };
    const result = await e.search(text, query, { ...source, ...settings });
    assert.deepEqual(
      result.matches.map((m) => text.slice(m.start, m.end)),
      expected,
    );
    const file = resolve(temp, "text.txt");
    writeFileSync(file, text);
    for (const path of [[], [file]])
      for (const flag of ["--count", "--json"]) {
        const cli = spawnSync(
          bin,
          [
            "--data-dir",
            data,
            "--raw",
            flag,
            ...(mode === "smart" ? [] : ["--" + mode]),
            query,
            ...path,
          ],
          { input: text, encoding: "utf8" },
        );
        assert.equal(cli.status, expected.length ? 0 : 1, cli.stderr);
        if (flag === "--count")
          assert.equal(
            Number(cli.stdout.trim().split(":").at(-1)),
            expected.length,
          );
        else if (expected.length) {
          const spans = JSON.parse(cli.stdout).spans;
          assert.deepEqual(
            spans.map((s) => s.surface),
            expected,
          );
          for (const [i, s] of spans.entries()) {
            const m = result.matches[i];
            assert.deepEqual(
              [s.token.start, s.token.end],
              [m.start, m.end].map((n) => Buffer.byteLength(text.slice(0, n))),
            );
          }
        }
      }
  }
} finally {
  rmSync(temp, { recursive: true });
}
let seed = 0x1216,
  checks = 0;
function next(n) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return seed % n;
}
try {
  for (const [q, stem, forms] of [
    [
      "집다",
      "집어넣",
      "고 었다 었지만 었다가 었더라면 었었겠지만 으셨습니다 은 기 음 어봤다 어",
    ],
    ["밀다", "밀어넣", "고 었다 겠다 었고 으시고 기 은 어봤다"],
    ["잡다", "잡아먹", "고 었다 겠다 은 기 었지만 으셨다 어봤다"],
    ["뽑다", "뽑아들", "고 었다 었고 었지만 겠다 기"],
    ["몰다", "몰아넣", "고 었다 은 으셨다 어봤다"],
    ["받아쓰다", "받아", "써 썼다 썼고 썼습니다 썼던 쓰고 쓰기"],
    ["잠그다", "잠", "가 갔다 갔습니다 그고 그기 가봤다"],
    ["치르다", "치", "러 렀다 렀습니다 르고 르기 러봤다"],
    ["들르다", "들", "러 렀다 렀습니다 르고 르기 러봤다"],
    ["걷다", "걷어붙", "이고 였으며 여봤다 여 였다 이겠다 이기"],
    ["갈다", "갈아입", "다 고 었다 었던 으셨다 은 어봤다 었었겠지만 어"],
    ["알다", "알아", "듣고 들었다 들으셨다 들은 들어봤다"],
    ["기다", "기어", "오르고 올랐다 오르셨다 오른 올라봤다"],
    ["쏟다", "쏟아", "붓고 부었다 부으셨다 부은 부어봤다"],
    ["앓다", "앓아", "눕고 누웠다 누우셨다 누운 누워봤다"],
  ]) {
    const matcher = await e.compile("v:" + q);
    try {
      for (const suffix of forms.split(" "))
        for (const normalization of ["NFC", "NFD"]) {
          const word = (stem + suffix).normalize(normalization);
          const tail = suffix === "여" || suffix === "어" ? " 봤다" : "";
          const line = "🌿 " + word + tail + " 끝.\n";
          const repeats = 1 + next(10);
          const text = line.repeat(repeats);
          const expected = Array.from({ length: repeats }, (_, i) => [
            i * line.length + 3,
            i * line.length + 3 + word.length,
          ]);
          const ranges = (result) =>
            result.matches.map((m) => [m.start, m.end]);
          const full = matcher.search(text, source);
          assert.equal(full.progress.verification, "complete", word);
          assert.deepEqual(ranges(full), expected, q + " " + word);
          assert.deepEqual(
            ranges(matcher.search(text, { scope: "raw" })),
            expected,
          );
          const session = matcher.session(1048576, source);
          try {
            const got = [];
            const chars = Array.from(text);
            for (let i = 0; i < chars.length;) {
              const part = chars.slice(i, i + 1 + next(8));
              i += part.length;
              session.push(part.join(""), i === chars.length, (m, s) => {
                assert.equal(s, word);
                got.push([m.start, m.end]);
              });
            }
            assert.deepEqual(got, expected);
          } finally {
            session.free();
          }
          checks += repeats;
        }
    } finally {
      matcher.free();
    }
  }
  console.log("속성 검사 일치 수", checks, process.memoryUsage().rss);
} finally {
  e.free();
}
