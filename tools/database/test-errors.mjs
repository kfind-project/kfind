import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";
import { clients, ObjectId } from "./client.mjs";
import {
  createKfind,
  mysqlSearch,
  mongoSearch,
} from "../../packages/kfind/node.js";

const { pool, mongo } = clients();
const engine = await createKfind();
const m = await engine.compile("API", { mode: "literal" });
const sql = mysqlSearch(m, ["body"]);
const search = mongoSearch(m, ["body"]);
const collection = mongo
  .db()
  .collection("expiry_" + new ObjectId().toHexString());
const session = mongo.startSession();
const snapshot = mongo.startSession({ snapshot: true });
try {
  const db = await pool.getConnection();
  async function* timed() {
    yield { body: "API" };
    await db.query({ sql: "SELECT SLEEP(1)", timeout: 50 });
  }
  try {
    await assert.rejects(
      sql.visitMatches(timed(), 10, () => {}),
      { code: "PROTOCOL_SEQUENCE_TIMEOUT" },
    );
  } finally {
    db.destroy();
  }
  await assert.rejects(db.query("SELECT 1"), /closed state/);
  await pool.query("SELECT 1");
  await collection.insertMany([{ body: "API" }, { body: "API" }]);
  const rows = collection.find(search.filter, { batchSize: 1 });
  await assert.rejects(
    search.visitMatches(rows, 5, () => {
      // 동기 방문자에 Promise를 반환하면 중단하고 계약 오류를 알려야 한다.
      return Promise.resolve();
    }),
    /synchronous callback/,
  );
  const killed = collection.find(search.filter, { batchSize: 1 });
  await assert.rejects(
    search.page(killed, 5, async () => {
      await mongo
        .db()
        .command({
          killCursors: collection.collectionName,
          cursors: [killed.id],
        });
    }),
    { code: 43 },
  );
  assert(killed.closed);
  const limits = await mongo
    .db()
    .admin()
    .command({
      getParameter: 1,
      transactionLifetimeLimitSeconds: 1,
      minSnapshotHistoryWindowInSeconds: 1,
    });
  assert.equal(limits.transactionLifetimeLimitSeconds, 2);
  assert.equal(limits.minSnapshotHistoryWindowInSeconds, 1);
  session.startTransaction({ readConcern: { level: "snapshot" } });
  await collection.findOne({}, { session });
  await collection.findOne({}, { session: snapshot });
  for (let i = 0; i < 8; i++) {
    await delay(1000);
    await collection.updateMany({}, { $set: { generation: i } });
  }
  await assert.rejects(collection.findOne({}, { session }), { code: 251 });
  await session.abortTransaction();
  await assert.rejects(collection.findOne({}, { session: snapshot }), {
    codeName: "SnapshotTooOld",
  });
  console.log(
    "closed connection, timeout, cursor, expired transaction and snapshot",
  );
} finally {
  await session.endSession();
  await snapshot.endSession();
  await collection.drop();
  await mongo.close();
  await pool.end();
  m.free();
  engine.free();
}
