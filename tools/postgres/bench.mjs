import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { performance } from "node:perf_hooks";
import { connect } from "./client.mjs";
import { createKfind, postgresSearch } from "../../packages/kfind/node.js";
import assert from "node:assert/strict";
import * as assets from "../../packages/kfind/assets.js";

const [size, round] = process.argv.slice(2);
assert.ok(["10000", "100000", "1000000", "natural"].includes(size));
const db = await connect();
const other = await connect();
const now = () => performance.now();
const report = [];
const compare = process.argv[4] === "compare";
const engine = await createKfind();
async function baselineEngine() {
  const { createSearchEngine } =
    await import("../../target/base/packages/kfind/search.js");
  const { Kfind, SearchPreparation } =
    await import("../../target/base/target/wasm-profiles/core/node/kfind.js");
  return createSearchEngine(new Kfind(), SearchPreparation, (resource) =>
    readFileSync(
      resource === "component"
        ? assets.componentResourceFileUrl
        : assets[resource + "FileUrl"],
    ),
  );
}
const base = compare ? await baselineEngine() : null;
const hash = (s) => createHash("sha256").update(s).digest("hex");
const table = "bench_" + size;
const synthetic = `INSERT INTO ${table}
 SELECT i,i%100,i%7<>0,date '2026-01-01'+i%365,
 CASE WHEN i%997=0 THEN 'rareprobe ' ELSE '' END ||
 CASE WHEN i%3=0 THEN '사용자가 권한을 확인했다.' ELSE '자료를 검색한다.' END ||
 repeat(' 업무 문서', CASE WHEN i%10=0 THEN 18 ELSE 1 END)
 FROM generate_series(1,${size}) i`;
async function setup() {
  await db.query(
    `CREATE TABLE ${table}(id int PRIMARY KEY, tenant int, active boolean, published date, body text COLLATE "C")`,
  );
  if (size === "natural") {
    const root = process.env.KFIND_POSTGRES_CORPUS ?? "specs";
    const docs = readdirSync(root)
      .filter((x) => x.endsWith(".md"))
      .sort()
      .flatMap((x) => readFileSync(root + "/" + x, "utf8").split(/\n\s*\n/))
      .filter((x) => /[가-힣]/.test(x));
    await db.query(
      `INSERT INTO ${table} SELECT i,i%100,true,date '2026-05-01',body
      FROM unnest($1::text[]) WITH ORDINALITY AS d(body,i)`,
      [docs],
    );
    report.push({ count: docs.length, checksum: hash(JSON.stringify(docs)) });
  } else {
    await db.query(synthetic);
    report.push({ checksum: hash(synthetic) });
  }
  const update = async () => {
    const start = now();
    await db.query(`UPDATE ${table} SET body=body||'!' WHERE id<=100`);
    return now() - start;
  };
  const plain = await update();
  const start = now();
  await db.query(
    `CREATE INDEX ${table}_gin ON ${table} USING gin(body gin_trgm_ops)`,
  );
  const build = now() - start;
  const indexed = await update();
  await db.query("VACUUM ANALYZE " + table);
  const { rows } = await db.query(
    `SELECT pg_relation_size('${table}_gin') AS bytes`,
  );
  report.push({ plain, build, indexed, ...rows[0] });
}

async function run(client, name, matcher, source, method, filter, limit) {
  let candidates = 0,
    bytes = 0,
    verify = 0,
    first = null,
    matches = 0;
  const digest = createHash("sha256");
  const timed = {
    postgresPredicate: (...args) => matcher.postgresPredicate(...args),
    search(text, opts) {
      const before = now();
      const result = matcher.search(text, opts);
      verify += now() - before;
      return result;
    },
  };
  const scan = method === "scan" || method === "main";
  const adapter = scan ? null : postgresSearch(timed, ["body"], 0, source);
  const condition = scan
    ? "TRUE"
    : method === "anchor"
      ? "body LIKE $1"
      : adapter.sql;
  const params = scan
    ? []
    : method === "anchor"
      ? ["%rareprobe%"]
      : adapter.parameters;
  let sql = `SELECT id,body FROM ${table} WHERE ${filter} AND (${condition}) ORDER BY id`;
  const start = now();
  await client.query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY");
  if (method === "estimate") {
    const plain = `SELECT id,body FROM ${table} WHERE ${filter} ORDER BY id`;
    const estimate = async (text, values) =>
      (await client.query("EXPLAIN (FORMAT JSON) " + text, values)).rows[0][
        "QUERY PLAN"
      ][0].Plan["Plan Rows"];
    if ((await estimate(sql, params)) > (await estimate(plain, [])) / 2) {
      sql = plain;
      params.length = 0;
    }
  }
  await client.query("DECLARE batch NO SCROLL CURSOR FOR " + sql, params);
  const ready = now() - start;
  async function* rows() {
    while (true) {
      const batch = (await client.query("FETCH 2048 FROM batch")).rows;
      candidates += batch.length;
      for (const row of batch) bytes += Buffer.byteLength(row.body);
      yield* batch;
      if (batch.length < 2048) return;
    }
  }
  function visit(row, hits) {
    first ??= now() - start;
    matches += hits[0].result.matches.length;
    digest.update(JSON.stringify([row.id, hits]));
  }
  let status;
  if (scan) {
    let documents = 0;
    const options = { ...source, details: true };
    for await (const row of rows()) {
      const result = timed.search(row.body, options);
      if (!result.matches.length) continue;
      visit(row, [{ name: "body", result }]);
      if (++documents === limit) break;
    }
    status = { documents, exhausted: documents < limit };
  } else status = await adapter.page(rows(), limit, visit);
  await client.query("COMMIT");
  const total = now() - start;
  const rss =
    round === "repeat"
      ? null
      : Number(
          execFileSync("ps", ["-o", "rss=", "-p", String(client.processID)], {
            encoding: "utf8",
          }),
        );
  const stat = {
    name,
    method,
    candidates,
    bytes,
    verify,
    ready,
    first,
    total,
    matches,
    documents: status.documents,
    exhausted: status.exhausted,
    digest: digest.digest("hex"),
    rss,
    app: process.memoryUsage.rss(),
  };
  if (round === "0" && name !== "parallel" && name !== "updates") {
    const plan = (
      await client.query("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) " + sql, params)
    ).rows[0]["QUERY PLAN"][0];
    stat.explain = {
      planning: plan["Planning Time"],
      execution: plan["Execution Time"],
      hit: plan.Plan["Shared Hit Blocks"],
      read: plan.Plan["Shared Read Blocks"],
      gin: JSON.stringify(plan).includes(table + "_gin"),
    };
  }
  report.push(stat);
  return stat;
}

try {
  if (round === "setup") await setup();
  else if (round === "repeat") {
    const matcher = await engine.compile("rareprobe", { mode: "literal" });
    const source = { scope: "raw" };
    const query = (client, name) =>
      run(
        client,
        name,
        matcher,
        source,
        "sql",
        "TRUE",
        Number.MAX_SAFE_INTEGER,
      );
    const reference = JSON.parse(
      readFileSync("target/pg/" + size + "-compare-0.json", "utf8"),
    )[0];
    for (const clients of [[db], [db, other]]) {
      const name = clients.length === 1 ? "single" : "pair";
      await Promise.all(clients.map((c) => query(c, "warmup")));
      const start = now();
      for (let i = 0; i < 100; i++) {
        for (const result of await Promise.all(
          clients.map((c) => query(c, name)),
        )) {
          assert.equal(result.digest, reference.digest);
        }
      }
      report.push({
        name: name + "Throughput",
        perSecond: (clients.length * 100000) / (now() - start),
      });
    }
    matcher.free();
  } else {
    const tenant = "tenant=3 AND active AND published>=date '2026-02-01'";
    const raw = { scope: "raw" };
    const exact = { mode: "exact" };
    const cases =
      size === "natural"
        ? [["natural", "검색", {}, "TRUE"]]
        : [
            ["rare", "rareprobe", { mode: "literal" }],
            ["noun", "사용자", exact, tenant],
            ["verb", "검색하다", exact, tenant],
            ["particle", "j:를", exact, tenant],
            ["compound", "lit:rareprobe n:사용자", exact],
            ["alternative", "(n:자료 | n:사용자)", exact, tenant],
            ["fuzzy", "자료", { ...exact, fuzzy: true }, tenant],
            ["text", "자료", exact, tenant, { scope: "text" }],
            ["page", "사용자", exact, "TRUE", raw, 20],
          ];
    for (const [
      name,
      q,
      opts,
      filter = "TRUE",
      source = raw,
      limit = Number.MAX_SAFE_INTEGER,
    ] of cases) {
      const matcher = await engine.compile(q, opts);
      const original = base ? await base.compile(q, opts) : matcher;
      const baseline = await run(
        db,
        name,
        original,
        source,
        base ? "main" : "scan",
        filter,
        limit,
      );
      if (base) original.free();
      const methods = compare
        ? ["sql", "estimate"]
        : name === "compound"
          ? ["sql", "anchor"]
          : ["sql"];
      for (const method of methods) {
        const result = await run(
          db,
          name,
          matcher,
          source,
          method,
          filter,
          limit,
        );
        assert.equal(result.digest, baseline.digest, name);
      }
      if (name === "rare" && !compare) {
        const parallel = await Promise.all(
          [db, other].map((c) =>
            run(c, "parallel", matcher, source, "sql", filter, limit),
          ),
        );
        for (const r of parallel) assert.equal(r.digest, baseline.digest);
        const [updated] = await Promise.all([
          run(db, "updates", matcher, source, "sql", filter, limit),
          other.query(
            `UPDATE ${table} SET active=NOT active WHERE id BETWEEN 201 AND 300`,
          ),
        ]);
        assert.equal(updated.digest, baseline.digest);
        await other.query(
          `UPDATE ${table} SET active=NOT active WHERE id BETWEEN 201 AND 300`,
        );
      }
      matcher.free();
    }
  }
  writeFileSync(
    "target/pg/" + size + "-" + (compare ? "compare-" : "") + round + ".json",
    JSON.stringify(report),
  );
  console.log(size, round, report.length);
} finally {
  engine.free();
  base?.free();
  await Promise.all([db.end(), other.end()]);
}
