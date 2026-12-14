import assert from "node:assert/strict";
import { clients, ObjectId } from "./client.mjs";
const { pool, mongo } = clients();
const db = await pool.getConnection();
const table = "index_probe_" + new ObjectId().toHexString();
const c = mongo.db().collection(table);
async function time(label, work) {
  const start = performance.now();
  const result = await work();
  console.log(label, Math.round((performance.now() - start) * 100) / 100);
  return result;
}
function grams(text) {
  const chars = Array.from(text);
  return [...new Set(chars.slice(1).map((v, i) => chars[i] + v))];
}
const query = "인공지능";
const pattern = "%" + query + "%";
async function mysqlIds(condition, value) {
  const [rows] = await db.execute(
    "select id from " +
      table +
      " where tenant=1 and " +
      condition +
      " order by id",
    [value],
  );
  return rows.map((r) => r.id);
}
const like = "cast(body as binary) like cast(? as binary) escape '!'";
const ft = "match(body) against (? in boolean mode)";
async function redo() {
  const [[status]] = await db.query(
    "show global status like 'Innodb_os_log_written'",
  );
  return Number(status.Value);
}
async function explain(condition, value) {
  const [plan] = await db.execute(
    "explain analyze select id from " +
      table +
      " where tenant=1 and " +
      condition +
      " order by id",
    [value],
  );
  console.log(plan[0].EXPLAIN);
}
let created = false;
try {
  const [[settings]] = await db.query(
    "select version(),@@ngram_token_size,@@innodb_ft_enable_stopword",
  );
  console.log(settings);
  await db.query(
    "create table " +
      table +
      "(id int primary key,tenant int,body mediumtext) engine=InnoDB charset=utf8mb4",
  );
  created = true;
  const beforeInsert = await redo();
  await time("mysql insert", () =>
    db.query(
      "insert into " + table + " select * from wiki_lines where id<=1000",
    ),
  );
  const [rows] = await db.query("select * from " + table + " order by id");
  console.log("insert redo", (await redo()) - beforeInsert);
  await explain(like, pattern);
  await db.execute("insert into " + table + " values(1002,2,?)", [query]);
  await db.query(
    "create view " +
      table +
      "_visible as select * from " +
      table +
      " where tenant=1",
  );
  try {
    const [visible] = await db.execute(
      "select id from " + table + "_visible where " + like,
      [pattern],
    );
    assert(visible.every((row) => row.id !== 1002));
  } finally {
    await db.query("drop view " + table + "_visible");
  }
  const expected = rows.filter((r) => r.body.includes(query)).map((r) => r.id);
  assert.deepEqual(
    await time("mysql binary LIKE", () => mysqlIds(like, pattern)),
    expected,
  );
  assert.deepEqual(
    await time("mysql locate", () =>
      mysqlIds("locate(cast(? as binary), cast(body as binary))>0", query),
    ),
    expected,
  );
  await time("mysql tenant", () =>
    db.query("alter table " + table + " add index access_key(tenant,id)"),
  );
  await explain(like, pattern);
  const beforeFulltext = await redo();
  await time("mysql ngram", () =>
    db.query(
      "alter table " + table + " add fulltext ft(body) with parser ngram",
    ),
  );
  console.log("ngram redo", (await redo()) - beforeFulltext);
  await explain(ft, query);
  console.log(
    "ft",
    await time("mysql MATCH", () => mysqlIds(ft, query)),
    expected,
  );
  console.log(
    "mysql storage",
    (
      await db.query(
        "select data_length,index_length from information_schema.tables where table_schema=database() and table_name=?",
        [table],
      )
    )[0],
  );
  for (const term of [
    "인",
    "인공",
    "인공지능",
    "인 공",
    "가.나",
    "AI한국",
    "평가".normalize("NFD"),
    "a",
    "a가",
  ]) {
    await db.execute("insert into " + table + " values(1001,1,?)", [term]);
    console.log(term, (await mysqlIds(ft, term)).includes(1001));
    await db.query("delete from " + table + " where id=1001");
  }
  await db.beginTransaction();
  await db.execute("insert into " + table + " values(1001,1,?)", [query]);
  assert((await mysqlIds(like, pattern)).includes(1001));
  assert(!(await mysqlIds(ft, query)).includes(1001));
  await db.rollback();
  for (const isolation of ["REPEATABLE READ", "READ COMMITTED"]) {
    await db.query("set transaction isolation level " + isolation);
    await db.query("start transaction read only");
    const before = await mysqlIds(like, pattern);
    await time("concurrent insert", () =>
      pool.execute("insert into " + table + " values(1001,1,?)", [query]),
    );
    const visible = (await mysqlIds(like, pattern)).includes(1001);
    assert.equal(visible, isolation === "READ COMMITTED");
    console.log(
      isolation,
      before.length,
      visible,
      (await mysqlIds(ft, query)).includes(1001),
    );
    await db.rollback();
    await time("mysql update", () =>
      pool.query("update " + table + " set body='새 본문' where id=1001"),
    );
    await db.query("delete from " + table + " where id=1001");
  }
  const docs = rows.map(({ id, tenant, body }) => ({ _id: id, tenant, body }));
  const logBytes = async () =>
    Number(
      (await mongo.db().admin().serverStatus()).wiredTiger.log[
        "log bytes written"
      ],
    );
  const startLog = await logBytes();
  await time("mongo insert", () => c.insertMany(docs));
  console.log("insert log", (await logBytes()) - startLog);
  const stats = async () => {
    const { size, storageSize, indexSizes } = await mongo
      .db()
      .command({ collStats: table });
    console.log({ size, storageSize, indexSizes });
  };
  await stats();
  async function probe(hint, condition = { body: { $regex: query } }) {
    const find = () =>
      c
        .find({ tenant: 1, ...condition })
        .hint(hint)
        .sort({ _id: 1 });
    const { executionStats: s } = await find().explain("executionStats");
    const hits = await time(JSON.stringify(hint), () => find().toArray());
    assert.deepEqual(
      hits.filter((r) => r.body.includes(query)).map((r) => r._id),
      expected,
    );
    console.log(
      s.totalKeysExamined,
      s.totalDocsExamined,
      s.executionTimeMillis,
      hits.length,
    );
  }
  await probe({ $natural: 1 });
  for (const index of [
    { body: 1 },
    { tenant: 1 },
    { tenant: 1, _id: 1 },
    { tenant: 1, body: 1 },
  ]) {
    await time("create " + JSON.stringify(index), () => c.createIndex(index));
    await probe(index);
  }
  const gramLog = await logBytes();
  await time("write grams", () =>
    c.bulkWrite(
      docs.map((r) => ({
        updateOne: {
          filter: { _id: r._id },
          update: { $set: { grams: grams(r.body) } },
        },
      })),
    ),
  );
  await time("create grams", () => c.createIndex({ tenant: 1, grams: 1 }));
  await probe({ tenant: 1, grams: 1 }, { grams: "인공" });
  console.log("gram log", (await logBytes()) - gramLog);
  await stats();
  await time("insert indexed", () =>
    c.insertOne({ _id: 1001, tenant: 1, body: "사과", grams: ["사과"] }),
  );
  await time("stale update", () =>
    c.updateOne({ _id: 1001 }, { $set: { body: query } }),
  );
  assert.equal(await c.countDocuments({ _id: 1001, grams: "인공" }), 0);
  await time("atomic update", () =>
    c.updateOne({ _id: 1001 }, { $set: { body: query, grams: grams(query) } }),
  );
  assert.equal(await c.countDocuments({ _id: 1001, grams: "인공" }), 1);
  await c.deleteOne({ _id: 1001 });
  assert.equal(await c.countDocuments({ _id: 1001, grams: "인공" }), 0);
  await c.createIndex({ body: "text" }, { default_language: "none" });
  await c.insertOne({ _id: 1002, tenant: 1, body: "평가를 마감했습니다" });
  assert.equal(
    await c.countDocuments({ _id: 1002, $text: { $search: "평가" } }),
    0,
  );
} finally {
  await db.rollback();
  if (created) await db.query("drop table " + table);
  db.release();
  await pool.end();
  await c.drop();
  await mongo.close();
}
