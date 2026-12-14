import assert from "node:assert/strict";
import { createKfind, postgresSearch } from "../../packages/kfind/node.js";
import { connect, stream } from "./client.mjs";

const db = await connect();
const writer = await connect();
const engine = await createKfind();
const raw = { scope: "raw" };
const literal = { mode: "literal" };
const exact = { mode: "exact" };
const table = "probe_" + process.pid;
const role = "reader_" + process.pid;
const longGap = "읽은" + " ".repeat(300) + "건 맞다.";
const docs = [
  null,
  "",
  "사과를 먹었다.",
  "사과를 먹었다.".normalize("NFD"),
  "😀 사과 사과",
  "사과를 먹었다. 배를 먹었다.",
  "배를 먹었다.",
  "권한을 검**증**했다.",
  "TAG 아낸소에서 기다렸다.",
  "prefix%_!\\'",
  "Api",
  "API",
  "가",
  "가".normalize("NFD"),
  "권한을 &#44160;&#51613;했다.",
  "// 권한을 검증했다.",
  "사과가 아주 멀리 있는 것을 먹었다.",
  longGap,
  "걸었다 먹었다 걸었다 먹었다 걸었다",
];
let seed = 1729;
const choose = (a) =>
  a[(seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) % a.length];
const pieces = [
  "이",
  "과",
  "😀",
  "%",
  "_",
  "!",
  "'",
  "\\",
  " ",
  "A",
  "a",
  "가",
  "ᄀ",
  "ᅡ",
  "é",
  "é",
];
const random = (n) => Array.from({ length: n }, () => choose(pieces)).join("");
const cases = [
  ["(n:사과 | n:배) v:먹다", exact],
  ["사과"],
  ["j:이", exact],
  ["권한 검증하다", exact, { scope: "text" }],
  ["권한 검증하다", exact, { scope: "comments", extension: "rs" }],
  ["lit:TAG n:안내소", { ...exact, fuzzy: true }],
  ["안내소", { ...exact, fuzzy: true }],
  ["%_!\\'", literal],
  ["앞\0뒤", literal],
  ["API", literal],
  ["가", literal],
  ["사과", { precise: true }],
  ["(lit:API | lit:가) (lit:가 | lit:배)", exact],
  ["n:것"],
  [Array(5).fill("(v:먹다|v:걷다)").join(" "), exact],
  ["j:를", { mode: "broad" }],
];
for (let i = 0; i < 96; i++) {
  const part = random(1 + (i % 6));
  docs.push(random(4) + part + random(3));
  cases.push([part, literal]);
}
const matchers = [];
try {
  await db.query(`CREATE SCHEMA ${table}; SET search_path TO ${table},public;
    CREATE COLLATION insensitive (provider=icu,locale='und-u-ks-level2',deterministic=false);
    CREATE TABLE posts(id int PRIMARY KEY, rank int, tenant int, title varchar, body text COLLATE insensitive);
    CREATE ROLE ${role}; GRANT USAGE ON SCHEMA ${table} TO ${role}; GRANT SELECT ON posts TO ${role};
    ALTER TABLE posts ENABLE ROW LEVEL SECURITY;
    CREATE POLICY visible ON posts FOR SELECT USING (tenant=1)`);
  await writer.query(`SET search_path TO ${table},public`);
  await db.query(
    `INSERT INTO posts SELECT i,i/5,1,CASE WHEN i%3=0 THEN '사과' END,b
    FROM unnest($1::text[]) WITH ORDINALITY AS r(b,i)`,
    [docs],
  );
  await db.query("INSERT INTO posts VALUES (999,0,2,'사과','사과')");
  await assert.rejects(db.query("SELECT $1::text", ["a\0b"]), {
    code: "22021",
  });
  const version = await db.query("SHOW server_version_num");
  const like =
    "SELECT 'A' COLLATE insensitive LIKE '%a%' AS folded, 'A' COLLATE \"C\" LIKE '%a%' AS literal";
  if (Number(version.rows[0].server_version_num) >= 180000) {
    assert.deepEqual((await db.query(like)).rows, [
      { folded: true, literal: false },
    ]);
  } else {
    await assert.rejects(db.query(like), { code: "0A000" });
  }
  await assert.rejects(engine.compile("(lit:abc |", exact));
  await assert.rejects(
    engine.compile(Array(6).fill("(lit:a|lit:b)").join(" "), exact),
    /grouped paths/,
  );
  for (const [q, options, source = raw] of cases) {
    const matcher = await engine.compile(q, options);
    matchers.push({ matcher, source, q });
  }
  const first = matchers[0].matcher;
  const large = matchers.find(({ q }) => q.includes("v:걷다")).matcher;
  assert.equal(
    large.postgresPredicate(["body"], 0, raw).fallback,
    "expression budget",
  );
  const partial = postgresSearch(
    matchers.find(({ q }) => q === "n:것").matcher,
    ["body"],
    1,
    raw,
  );
  const diagnostic = await partial.page(
    (
      await db.query(
        'SELECT body FROM posts WHERE tenant=1 AND body COLLATE "C"=$1 AND ' +
          partial.sql,
        [longGap, ...partial.parameters],
      )
    ).rows,
    10,
    () => {},
  );
  assert.ok(diagnostic.verification.has("partial"));
  assert.equal(diagnostic.documents, 0);
  const missing = await partial.visitMatches([{ body: longGap }], 1, () =>
    assert.fail(),
  );
  assert.ok(missing.verification.has("partial"));
  assert.equal(missing.documents, 0);
  assert.throws(() => postgresSearch(first, ["a\0b"]), /column/);
  assert.throws(() => postgresSearch(first, ["body"], -1), /non-negative/);
  const wide = first.postgresPredicate(Array(1025).fill("body"), 0, raw);
  assert.equal(wide.sql, "(TRUE)");
  assert.equal(wide.parameters.length, 0);
  const api = matchers.find(({ q }) => q === "API").matcher;
  const atLimit = api.postgresPredicate(["body"], 65534, raw);
  assert.match(atLimit.sql, /\$65535/);
  const existing = Array.from(
    { length: 65534 },
    (_, i) => "$" + (i + 1) + "::text",
  );
  await db.query(
    "SELECT id FROM posts WHERE ARRAY[" +
      existing.join(",") +
      "] IS NOT NULL AND " +
      atLimit.sql,
    [...Array(65534).fill(null), ...atLimit.parameters],
  );
  for (const kind of ["none", "gin", "gist"]) {
    if (kind !== "none") {
      await db.query(`CREATE INDEX body_${kind} ON posts USING ${kind}(body COLLATE "C" ${kind}_trgm_ops);
        REINDEX INDEX body_${kind}; SET enable_seqscan=off`);
    }
    await db.query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY");
    await db.query("SET LOCAL ROLE " + role);
    const originals = (await db.query("SELECT * FROM posts ORDER BY rank,id"))
      .rows;
    assert.equal(originals.length, docs.length);
    if (kind === "none") {
      await writer.query("BEGIN; DELETE FROM posts; ROLLBACK");
      await writer.query(
        "BEGIN; DELETE FROM posts WHERE id=3; UPDATE posts SET body='x' WHERE id=5; INSERT INTO posts VALUES (998,0,1,NULL,'사과'); COMMIT",
      );
    }
    for (const { matcher, source, q } of matchers) {
      const search = postgresSearch(matcher, ["title", "body"], 2, source);
      const expected = [];
      for (const row of originals) {
        const hits = [];
        for (const name of ["title", "body"]) {
          if (row[name] === null) continue;
          const result = matcher.search(row[name], {
            ...source,
            details: true,
          });
          if (result.matches.length) hits.push({ name, result });
        }
        if (hits.length) expected.push([row.id, hits]);
      }
      const actual = [];
      let cursor = [-1, 0];
      for (;;) {
        const rows = stream(
          db,
          "SELECT * FROM posts WHERE (rank,id)>($1,$2) AND " +
            search.sql +
            " ORDER BY rank,id",
          [...cursor, ...search.parameters],
        );
        const page = await search.page(rows, 3, (row, hits) => {
          actual.push([row.id, hits]);
          cursor = [row.rank, row.id];
        });
        if (page.exhausted) break;
      }
      assert.deepEqual(actual, expected, q);
    }
    await db.query("COMMIT");
    if (kind === "none") {
      await writer.query(
        "DELETE FROM posts WHERE id=998; INSERT INTO posts VALUES(3,0,1,'사과','사과를 먹었다.'); UPDATE posts SET body='😀 사과 사과' WHERE id=5",
      );
    } else {
      const plan = await db.query(
        `EXPLAIN SELECT body FROM posts WHERE body COLLATE "C" LIKE '%needle%'`,
      );
      assert.match(JSON.stringify(plan.rows), new RegExp("body_" + kind));
      await db.query("DROP INDEX body_" + kind);
    }
    console.log(kind, cases.length, docs.length);
  }
  const search = postgresSearch(api, ["body"]);
  const multiple = postgresSearch(api, ["title", "body"]);
  const sample = [{ title: "API", body: "API API" }];
  const individual = [];
  const complete = await multiple.visitMatches(sample, 2, (_, name, hit) => {
    individual.push([name, hit]);
  });
  assert.equal(complete.enumeration, "complete");
  assert.equal(complete.exhausted, true);
  await multiple.page(sample, 1, (_, hits) => {
    assert.deepEqual(
      individual,
      hits.flatMap(({ name, result }) =>
        result.matches.map((hit) => [name, hit]),
      ),
    );
  });
  let closed = false;
  async function* cursor() {
    try {
      yield { body: "API ".repeat(100001) };
      assert.fail("read past stop");
    } finally {
      closed = true;
    }
  }
  let count = 0;
  const stopped = await search.visitMatches(cursor(), 1, () => ++count < 3);
  assert.equal(stopped.enumeration, "stopped");
  assert.equal(stopped.exhausted, false);
  assert.equal(count, 3);
  assert.ok(closed);
  await assert.rejects(
    search.visitMatches(sample, 1, async () => {}),
    /synchronous/,
  );
  await assert.rejects(
    search.visitMatches(sample, 1, () => {
      throw Error("output");
    }),
    /output/,
  );
  const cancel = new AbortController();
  await assert.rejects(
    search.visitMatches(sample, 1, () => cancel.abort(), cancel.signal),
    { name: "AbortError" },
  );
  const controller = new AbortController();
  await assert.rejects(
    search.page(
      [{ body: "API" }],
      1,
      () => controller.abort(),
      controller.signal,
    ),
    { name: "AbortError" },
  );
  await assert.rejects(
    search.page([{}], 1, () => {}),
    /field/,
  );
  await writer.end();
  await assert.rejects(
    search.visitMatches(stream(writer, "SELECT * FROM posts", []), 1, () => {}),
    /closed|ended/i,
  );
  await assert.rejects(
    search.page(stream(writer, "SELECT * FROM posts", []), 1, () => {}),
    /closed|ended/i,
  );
  assert.equal(
    (
      await search.page(
        (await db.query("SELECT * FROM posts WHERE tenant=1")).rows,
        1,
        () => {},
      )
    ).documents,
    1,
  );
} finally {
  for (const { matcher } of matchers) matcher.free();
  engine.free();
  await db.query("ROLLBACK");
  await db.query(
    `DROP SCHEMA IF EXISTS ${table} CASCADE; DROP ROLE IF EXISTS ${role}`,
  );
  await Promise.all([writer.end(), db.end()]);
}
