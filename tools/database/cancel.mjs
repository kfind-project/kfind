import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { setTimeout as delay } from "node:timers/promises";
import { connect } from "../postgres/client.mjs";
import { createPool, MongoClient } from "./client.mjs";

const pool = createPool({
  uri: process.env.MYSQL_URL,
  serverPublicKey: process.env.MYSQL_SERVER_KEY,
});
const mongo = new MongoClient(process.env.MONGO_URL);
const now = () => performance.now();
async function trial(name, run, observe, cancel, restore, interrupted) {
  for (const phase of [
    "control",
    ...Array(5).fill("cancel"),
    ...Array(5).fill("partial"),
    "timeout",
  ]) {
    const start = now();
    const result = run(phase).then(
      () => ({ end: now() }),
      (error) => ({ end: now(), error }),
    );
    let at, server;
    if (phase === "cancel" || phase === "partial") {
      while (!(await observe(phase))) {
        if (now() - start > 3000) throw Error("operation not visible: " + name);
        await delay(5);
      }
      at = now();
      await cancel();
      while (await observe(phase)) {
        if (now() - at > 3000) throw Error("still running: " + name);
        await delay(5);
      }
      server = now() - at;
    }
    const { end, error } = await result;
    if (phase === "control") assert.ifError(error);
    else assert(interrupted(error?.code, phase), String(error));
    await restore();
    console.log(
      JSON.stringify({
        name,
        phase,
        code: error?.code,
        client: end - (at ?? start),
        server,
      }),
    );
  }
}

async function postgres() {
  const db = await connect(),
    observer = await connect();
  try {
    const {
      rows: [{ pid }],
    } = await db.query("SELECT pg_backend_pid() pid");
    await trial(
      "pg",
      async (phase) => {
        await db.query("BEGIN");
        if (phase === "partial") {
          await db.query(
            "DECLARE probe CURSOR FOR SELECT i,pg_sleep(CASE WHEN i=1 THEN 0 ELSE 0.5 END) FROM generate_series(1,2) i",
          );
          assert.equal((await db.query("FETCH 1 FROM probe")).rows[0].i, 1);
          await db.query("FETCH NEXT FROM probe");
          return;
        }
        if (phase === "timeout")
          await db.query("SET LOCAL statement_timeout=50");
        await db.query("SELECT pg_sleep(0.5)");
      },
      async () =>
        (
          await observer.query(
            "SELECT 1 FROM pg_stat_activity WHERE pid=$1 AND state='active' AND query IN ('SELECT pg_sleep(0.5)','FETCH NEXT FROM probe')",
            [pid],
          )
        ).rowCount === 1,
      async () =>
        assert(
          (await observer.query("SELECT pg_cancel_backend($1) ok", [pid]))
            .rows[0].ok,
        ),
      async () => {
        await db.query("ROLLBACK");
        assert.equal((await db.query("SELECT 1")).rowCount, 1);
      },
      (code) => code === "57014",
    );
  } finally {
    await Promise.all([db.end(), observer.end()]);
  }
}

async function mysql() {
  const db = await pool.getConnection();
  try {
    const id = db.threadId;
    assert(Number.isSafeInteger(id));
    await db.query("CREATE TEMPORARY TABLE cancel_probe (i INT)");
    await db.query(
      "INSERT INTO cancel_probe VALUES (1),(2),(3),(4),(5),(6),(7),(8),(9),(10)",
    );
    await trial(
      "mysql",
      async (phase) => {
        await db.beginTransaction();
        if (phase === "partial")
          assert.equal(
            (
              await db.query("SELECT i FROM cancel_probe ORDER BY i LIMIT 1")
            )[0][0].i,
            1,
          );
        await db.query(
          "SELECT /*+ MAX_EXECUTION_TIME(" +
            (phase === "timeout" ? 50 : 2000) +
            ") */ i FROM cancel_probe WHERE i> ? AND SLEEP(0.05)=0",
          [phase === "partial" ? 1 : 0],
        );
      },
      async () =>
        (
          await pool.query(
            "SELECT ID FROM information_schema.PROCESSLIST WHERE ID=? AND INFO LIKE '%cancel_probe%SLEEP(0.05)%'",
            [id],
          )
        )[0].length === 1,
      () => pool.query("KILL QUERY " + id),
      async () => {
        await db.rollback();
        assert.equal((await db.query("SELECT 1"))[0].length, 1);
      },
      (code, phase) =>
        code ===
        (phase === "timeout" ? "ER_QUERY_TIMEOUT" : "ER_QUERY_INTERRUPTED"),
    );
  } finally {
    db.release();
  }
}

async function mongodb() {
  const tag = randomUUID();
  const c = mongo.db().collection("probe_" + tag);
  const admin = mongo.db("admin");
  const current = async () =>
    (
      await admin.command({
        currentOp: 1,
        $or: [
          { "command.comment": tag },
          { "originatingCommand.comment": tag },
        ],
      })
    ).inprog;
  try {
    await c.insertMany(Array.from({ length: 10 }, (_, i) => ({ i })));
    await trial(
      "mongo",
      async (phase) => {
        const cursor = c.find(
          { $where: "function(){sleep(50);return true;}" },
          {
            comment: tag,
            maxTimeMS: phase === "timeout" ? 50 : 3000,
            batchSize: phase === "partial" ? 1 : 10,
          },
        );
        try {
          if (phase === "partial") {
            assert(await cursor.next());
            await cursor.next();
          } else assert.equal((await cursor.toArray()).length, 10);
        } finally {
          await cursor.close();
        }
      },
      async (phase) =>
        (await current()).some(
          (op) => phase !== "partial" || op.command.getMore,
        ),
      async () => {
        const [op] = await current();
        assert(op);
        await admin.command({ killOp: 1, op: op.opid });
      },
      async () => assert.equal((await admin.command({ ping: 1 })).ok, 1),
      (code, phase) => code === (phase === "timeout" ? 50 : 11601),
    );
  } finally {
    await c.drop();
  }
}
try {
  for (const test of [postgres, mysql, mongodb]) {
    try {
      await test();
    } catch (error) {
      console.error(error);
      process.exitCode = 1;
    }
  }
} finally {
  await Promise.all([pool.end(), mongo.close()]);
}
