import assert from "node:assert/strict";
import { clients, ObjectId } from "./client.mjs";
import {
  createKfind,
  createAsyncKfind,
  mysqlSearch,
  mongoSearch,
  mysqlSearchAsync,
  mongoSearchAsync,
} from "../../packages/kfind/node.js";

const literal = { mode: "literal" },
  exact = { mode: "exact" };
const punctuation = ".*+?^$()[]{}|\\E(?i)%_!\\'😀\n";
const bodies = [
  null,
  "",
  "사과를 먹었다.",
  "사과를 먹었다.".normalize("NFD"),
  "😀사과 배",
  "앞\0뒤",
  "배를 먹었다.",
  punctuation,
  "API",
  "api",
  "é",
  "é",
  "가",
  "가",
  "// 권한을 검증했다.",
  "권한을 검**증**했다.",
  "TAG 아낸소에서 기다렸다.",
  "끝  ",
  "사과 ".repeat(1000),
  "길을 걸었다.",
];
const cases = [
  ...[
    punctuation,
    "앞\0뒤",
    "뒤",
    "\\E",
    "😀",
    "가",
    "API",
    "é",
    "끝  ",
    "%_!",
    "' OR TRUE --",
    "사과",
    "없음",
  ].map((q) => [q, literal]),
  ["사과"],
  ["v:먹다", exact],
  ["j:를", { mode: "broad" }],
  ["검증", { derived: true }],
  ["(n:사과 | n:배) v:먹다", exact],
  ["안내소", { fuzzy: true }],
  ["안내소", { fuzzyRecall: true }],
  ["사과", { precise: true }],
  ["v:걷다", { fuzzy: true, precise: true }],
  ["권한 검증하다", exact, { scope: "text" }],
  ["권한 검증하다", exact, { scope: "comments", extension: "rs" }],
  ["사과", {}, { scope: "auto" }],
];
const { pool, mongo } = clients();
const db = await pool.getConnection(),
  collection = mongo.db().collection("check_" + new ObjectId().toHexString());
const engine = await createKfind(),
  workers = await createAsyncKfind({
    workers: 1,
    maxPendingBytes: 2 ** 20,
    maxPendingRequests: 2,
  });
const standalone = process.env.STANDALONE === "1";
const session = standalone ? undefined : mongo.startSession({ snapshot: true });
let checks = 0,
  matched = 0,
  selected = 0;
const flow = {
  inputCount: 32,
  inputBytes: 131072,
  batchSize: 7,
  batchBytes: 65536,
};
async function compare(sync, asyncSearch, all, candidates) {
  const expected = [],
    actual = [],
    batch = [];
  const key = (r) => r.id ?? r._id;
  const put = (out) => (r, name, hit) => {
    assert.equal(r.tenant, 1);
    out.push([key(r), name, hit]);
  };
  const baseline = await sync.visitMatches(all, 100, put(expected));
  const rows = await candidates;
  assert(rows.every((r) => r.tenant === 1));
  const status = await sync.visitMatches(rows, 100, put(actual));
  assert.deepEqual(actual, expected);
  assert.equal(status.documents, baseline.documents);
  assert.equal(status.exhausted, true);
  assert.equal(status.presentationLimited, baseline.presentationLimited);
  for (const config of [{}, flow]) {
    batch.length = 0;
    const state = await asyncSearch.visitMatchesAsync(
      rows,
      100,
      async (...args) => put(batch)(...args),
      config,
    );
    assert.deepEqual(batch, expected);
    assert.equal(state.reason, "exhausted");
    assert.equal(state.documents, baseline.documents);
    assert.equal(state.consumed, expected.length);
    assert.equal(state.presentationLimited, baseline.presentationLimited);
    assert.deepEqual(state.verification, status.verification);
  }
  checks++;
  matched += baseline.documents;
  selected += rows.length;
}
try {
  await db.query(
    "create temporary table checks_db(id int primary key,tenant int,title varchar(80) collate utf8mb4_bin,body text collate utf8mb4_0900_ai_ci) engine=InnoDB charset=utf8mb4",
  );
  const docs = [...bodies, "사과"].map((body, id) => ({
    _id: id === 2 ? new ObjectId() : String(id),
    tenant: id === bodies.length ? 2 : 1,
    body,
    title: id % 4 === 0 ? "사과" : null,
    sections: [{ text: body }, { text: "먹었다." }, {}],
    tags: ["사과", "배", null],
  }));
  for (const [id, r] of docs.entries())
    await db.execute("insert into checks_db values(?,?,?,?)", [
      id,
      r.tenant,
      r.title,
      r.body,
    ]);
  await collection.insertMany(docs);
  await collection.createIndex({ tenant: 1, "sections.text": 1 });
  await db.query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ");
  await db.query("START TRANSACTION READ ONLY");
  const [all] = await db.query(
    "select * from checks_db where tenant=1 order by id",
  );
  const find = (filter, collation) =>
    collection
      .find({ $and: [{ tenant: 1 }, filter] }, { session, collation })
      .sort({ _id: 1 })
      .batchSize(3)
      .toArray();
  const bson = await find({}, { locale: "simple" });
  if (session) await collection.updateMany({}, { $set: { body: "바뀜" } });
  for (const [query, options, source = { scope: "raw" }] of cases) {
    const m = await engine.compile(query, options),
      w = await workers.compile(query, options);
    try {
      const cols = ["title", "body"],
        paths = [...cols, "sections.text", "tags"];
      const sql = mysqlSearch(m, cols, 1, source),
        sqlAsync = await mysqlSearchAsync(w, cols, 1, source);
      const doc = mongoSearch(m, paths, source),
        docAsync = await mongoSearchAsync(w, paths, source);
      assert.deepEqual(doc.filter, docAsync.filter);
      assert.equal(sql.sql, sqlAsync.sql);
      assert.deepEqual(sql.parameters, sqlAsync.parameters);
      for (const mode of ["", "NO_BACKSLASH_ESCAPES"]) {
        await db.execute("SET SESSION sql_mode=?", [mode]);
        const [rows] = await db.execute(
          "select * from checks_db where tenant=? and " +
            sql.sql +
            " order by id",
          [1, ...sql.parameters],
        );
        await compare(sql, sqlAsync, all, rows);
      }
      for (const collation of [
        { locale: "simple" },
        { locale: "ko", strength: 1 },
      ]) {
        const full =
          collation.locale === "simple" ? bson : await find({}, collation);
        await compare(doc, docAsync, full, find(doc.filter, collation));
      }
      if (query === "API") {
        for (const path of [
          "$where",
          "a.$gt",
          "a..b",
          "a.0",
          "__proto__",
          "a\0b",
        ])
          assert.throws(() => mongoSearch(m, [path]), /path/);
        assert.throws(() => mysqlSearch(m, ["a\0b"]), /column/);
        assert.match(mysqlSearch(m, ["a` OR TRUE --"]).sql, /a`` OR TRUE/);
        const fallback = mysqlSearch(m, cols, 65534, source);
        assert.equal(fallback.sql, "(TRUE)");
        assert.deepEqual(fallback.parameters, []);
        assert.deepEqual(mongoSearch(m, Array(1025).fill("body")).filter, {});
        assert.equal(
          (
            await doc.page([Object.create({ title: "API" })], 1, () =>
              assert.fail(),
            )
          ).documents,
          0,
        );
        await assert.rejects(
          doc.page([{ body: 42 }], 1, () => {}),
          /string/,
        );
        assert.equal(
          (await docAsync.visitMatchesAsync(bson, 1, () => {}, flow)).reason,
          "document-limit",
        );
        for (const page of [
          await doc.visitMatches(bson, 3, () => {}, undefined, 1),
          await docAsync.visitMatchesAsync(bson, 3, () => {}, flow, 1),
        ]) {
          assert.equal(page.reason, "match-limit");
          assert.equal(page.consumed, 1);
          assert.equal(page.documents, 0);
        }
        let closed = false;
        async function* cursor() {
          try {
            yield* bson;
          } finally {
            closed = true;
          }
        }
        assert.equal(
          (await docAsync.visitMatchesAsync(cursor(), 3, () => false, flow))
            .reason,
          "consumer-stop",
        );
        assert(closed);
        await assert.rejects(
          docAsync.visitMatchesAsync(
            bson,
            3,
            async () => {
              throw Error("consumer");
            },
            flow,
          ),
          /consumer/,
        );
      }
    } finally {
      m.free();
      await w.free();
    }
  }
  console.log({ cases: cases.length, checks, matched, selected });
} finally {
  await db.rollback();
  db.release();
  await session?.endSession();
  await collection.drop();
  await pool.end();
  await mongo.close();
  engine.free();
  await workers.free();
}
