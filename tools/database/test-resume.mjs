import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { connect, stream } from "../postgres/client.mjs";
import { MongoClient, ObjectId, createPool } from "./client.mjs";
import * as k from "../../packages/kfind/node.js";

const key = (r) => r.id;
const fields = ["title", "body"];
const docs = [255, 0, 256, 257].map((count, i) => ({
  id: i + 1,
  tenant: 1,
  title: i === 1 ? null : "API",
  body: i === 1 ? "" : "API ".repeat(count - 1),
}));
docs.push({ id: 5, tenant: 2, title: "API", body: "API" });
const name = "resume_" + new ObjectId().toHexString();
const source = { scope: "raw" };
const input = { mode: "literal" };
const expectedCount = 255 + 256 + 257;
const paths = ["title", "parts.body"];
const bound = 2;
const make = (db, matcher, async) =>
  k[db + "Search" + (async ? "Async" : "")](
    matcher,
    ...(db === "mongo" ? [paths, source] : [fields, bound, source]),
  );
const prepare = async (transport) =>
  transport === "sync"
    ? engine.compile("API", input)
    : k.compileAsync("API", input, undefined, transport);
const hit = (r, f, h) => [r.id, f, h.start, h.end];
async function collect(rows) {
  const list = [];
  for await (const row of rows) list.push(row);
  return list;
}
async function check(db, rows, mutate) {
  const sync = await prepare("sync");
  try {
    const base = await make(db, sync, false);
    const original = await collect(rows(null, 0));
    assert.deepEqual(original.map(key), [1, 2, 3, 4]);
    const gold = [];
    await base.visitMatches(original, 10, (...args) => {
      gold.push(hit(...args));
    });
    assert.equal(gold.length, expectedCount);
    if (db === "mongo") assert(gold.some((x) => x[1] === "parts.1.body"));
    await mutate();
    assert.deepEqual(await collect(rows(null, 0)), original);
    const selected = await collect(rows(base, 0));
    assert.deepEqual(selected.map(key), [1, 3, 4]);
    if (process.env.KFIND_RESUME_NATIVE) {
      const data = {
        db,
        all: original,
        selected,
        sql: base.sql,
        parameters: base.parameters,
        filter: base.filter,
      };
      for (const after of [1, 3])
        data[after] = await collect(rows(base, after));
      const result = spawnSync(process.env.KFIND_RESUME_NATIVE, [], {
        input: JSON.stringify(data),
        encoding: "utf8",
      });
      assert.equal(result.status, 0, result.stderr);
      assert.deepEqual(JSON.parse(result.stdout), gold);
    }
    for (const transport of ["sync", "shared", "message"]) {
      const async = transport !== "sync";
      let matcher = await prepare(transport);
      let runs = 0;
      try {
        let adapter = await make(db, matcher, async);
        const visit = (out, after, emit, flow = {}, matchLimit) => {
          const receive = (...args) => {
            out.push(hit(...args));
            return emit?.(...args);
          };
          return async
            ? adapter.visitMatchesAsync(
                rows(adapter, after),
                10,
                receive,
                flow,
                matchLimit,
              )
            : adapter.visitMatches(
                rows(adapter, after),
                10,
                receive,
                undefined,
                matchLimit,
              );
        };
        const verify = (state, empty = false) => {
          assert.deepEqual([...state.verification], empty ? [] : ["complete"]);
          assert.equal(state.presentationLimited, false);
        };
        const resume = async (out, last, flow = {}) => {
          // 중단 행의 임시 출력은 전부 버리고 확정 키 이후를 같은 스냅샷에서 읽는다.
          const committed = out.filter(([id]) => id <= last);
          const end = await visit(committed, last, undefined, flow);
          assert(end.exhausted);
          verify(end, last === 4);
          assert.deepEqual(committed, gold);
          runs++;
        };
        for (const flow of async
          ? [
              {},
              {
                inputCount: 2,
                inputBytes: 16384,
                batchSize: 256,
                batchBytes: 1048576,
              },
            ]
          : [{}]) {
          await resume([], 0, flow);
          for (const [stop, last] of [
            [1, 0],
            [255, 0],
            [256, 1],
            [511, 1],
            [512, 3],
            [768, 3],
          ]) {
            const out = [];
            const state = await visit(out, 0, () => out.length !== stop, flow);
            assert.equal(out.length, stop);
            assert(!state.exhausted);
            verify(state);
            if (!async && db === "postgres")
              assert.equal(state.enumeration, "stopped");
            else {
              assert.equal(state.consumed, stop);
              assert.equal(state.reason, "consumer-stop");
            }
            assert.equal(
              state.documents,
              [1, 3, 4].filter((id) => id <= last).length +
                Number(!async && db === "postgres"),
            );
            await resume(out, last, flow);
            if (db !== "postgres") {
              const limited = [];
              const page = await visit(limited, 0, undefined, flow, stop);
              assert.equal(page.reason, "match-limit");
              assert.equal(limited.length, stop);
              await resume(limited, last, flow);
            }
          }
        }
        const bytes = selected.reduce(
          (sum, r) =>
            sum +
            Buffer.byteLength(r.title) +
            Buffer.byteLength(db === "mongo" ? r.parts[1].body : r.body),
          0,
        );
        const policy = async (opts, limit, reason, last, stop) => {
          const out = [];
          const page = await adapter.withPolicy(opts)(
            rows(adapter, 0),
            limit,
            key,
            (...args) => {
              out.push(hit(...args));
              return out.length !== stop;
            },
          );
          assert.equal(page.reason, reason);
          assert.equal(page.lastVerified ?? 0, last);
          if (stop) assert.equal(out.length, stop);
          verify(page, reason === "timeout");
          if (opts.maxCandidateBytes !== undefined)
            assert(page.bytes <= opts.maxCandidateBytes);
          if (opts.maxCandidateDocuments !== undefined)
            assert(page.candidates <= opts.maxCandidateDocuments);
          await resume(out, last);
        };
        for (const delta of [-1, 0, 1]) {
          const last = delta < 0 ? 3 : 4;
          await policy(
            { maxCandidateBytes: bytes + delta },
            10,
            delta < 0 ? "candidate-bytes" : "exhausted",
            last,
          );
          await policy(
            { maxCandidateDocuments: 3 + delta },
            10,
            delta < 0 ? "candidate-documents" : "exhausted",
            last,
          );
          await policy(
            {},
            3 + delta,
            delta <= 0 ? "document-limit" : "exhausted",
            last,
          );
        }
        await policy({ timeoutMs: 0 }, 10, "timeout", 0);
        for (const [stop, last] of [
          [1, 0],
          [255, 0],
          [256, 1],
          [511, 1],
          [512, 3],
          [768, 3],
        ])
          await policy({}, 10, "consumer-stop", last, stop);
        // 무적중 후보를 포함해도 확정 결과는 같아야 한다.
        const out = [];
        const superset = await adapter.withPolicy({})(
          rows(adapter, 0, true),
          10,
          key,
          (...args) => {
            out.push(hit(...args));
          },
        );
        assert.equal(superset.candidates, 4);
        assert.equal(superset.documents, 3);
        assert.deepEqual(out, gold);
        for (const abort of [false, true]) {
          const controller = new AbortController();
          const failure = new Error("consumer interruption");
          let calls = 0;
          // 첫 행을 확정한 뒤 다음 행의 첫 콜백에서 실패를 유도한다.
          const prefix = [];
          const first = await adapter.withPolicy({})(
            rows(adapter, 0),
            1,
            key,
            (...args) => {
              prefix.push(hit(...args));
            },
          );
          assert.equal(first.lastVerified, 1);
          await assert.rejects(
            adapter.withPolicy({})(
              rows(adapter, 1),
              10,
              key,
              () => {
                calls++;
                if (abort) controller.abort(failure);
                else throw failure;
              },
              controller.signal,
            ),
            (err) => err === failure,
          );
          assert.equal(calls, 1);
          if (async) {
            matcher.free();
            matcher = await prepare(transport);
            adapter = await make(db, matcher, true);
          }
          await resume(prefix, first.lastVerified);
        }
        console.log(db, transport, runs, gold.length);
      } finally {
        matcher.free();
      }
    }
  } finally {
    sync.free();
  }
}
const engine = await k.createKfind();
async function sql(db) {
  const pg = db === "postgres";
  const pool = pg
    ? null
    : createPool({
        uri: process.env.MYSQL_URL,
        serverPublicKey: process.env.MYSQL_SERVER_KEY,
      });
  const conn = pg ? await connect() : await pool.getConnection();
  const writer = pg ? await connect() : await pool.getConnection();
  const query = (sql, args) => conn.query(sql, args);
  const placeholders = pg ? "$1,$2,$3,$4" : "?,?,?,?";
  let created = false;
  try {
    await query(
      "CREATE TABLE " +
        name +
        "(id int primary key,tenant int,title text,body text)" +
        (pg ? "" : " ENGINE=InnoDB CHARSET=utf8mb4"),
    );
    created = true;
    for (const r of docs)
      await query("INSERT INTO " + name + " VALUES(" + placeholders + ")", [
        r.id,
        r.tenant,
        r.title,
        r.body,
      ]);
    if (pg) await query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY");
    else {
      await query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ");
      await query("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY");
    }
    async function* read(adapter, after, all) {
      const condition = adapter
        ? " AND (" + adapter.sql + (all ? " OR id=2" : "") + ")"
        : "";
      const sql =
        "SELECT * FROM " +
        name +
        " WHERE tenant=" +
        (pg ? "$1 AND id>$2" : "? AND id>?") +
        condition +
        " ORDER BY id";
      const params = [1, after, ...(adapter?.parameters ?? [])];
      if (pg) {
        yield* stream(conn, sql, params, undefined, 2);
        return;
      }
      // mysql2 예제와 같이 키 순서로 다음 묶음을 조회한다.
      for (;;) {
        const [rows] = await conn.execute(sql + " LIMIT 2", params);
        yield* rows;
        if (rows.length < 2) return;
        params[1] = rows.at(-1).id;
      }
    }
    await check(db, read, () =>
      writer.query("UPDATE " + name + " SET body='changed' WHERE id=4"),
    );
    if (pg)
      assert.equal(
        (await query("SELECT * FROM pg_cursors WHERE name='candidates'"))
          .rowCount,
        0,
      );
  } finally {
    try {
      await query("ROLLBACK");
      if (created) await query("DROP TABLE " + name);
    } finally {
      if (pg) {
        await writer.end();
        await conn.end();
      } else {
        conn.release();
        writer.release();
        await pool.end();
      }
    }
  }
}
async function mongo() {
  const client = new MongoClient(process.env.MONGO_URL);
  const col = client.db().collection(name);
  const session = client.startSession({ snapshot: true });
  let created = false;
  try {
    await col.insertMany(
      docs.map(({ body, ...row }) => ({
        ...row,
        _id: row.id,
        parts: [{ body: null }, { body }],
      })),
    );
    created = true;
    async function* read(adapter, after, all) {
      const filter = adapter?.filter ?? {};
      const cursor = col
        .find(
          {
            $and: [
              { tenant: 1, id: { $gt: after } },
              all ? { $or: [filter, { id: 2 }] } : filter,
            ],
          },
          { session },
        )
        .sort({ id: 1 })
        .batchSize(2);
      // closed는 로컬 버퍼 소진까지 요구한다. 조기 중단에서는 종료 이벤트를 센다.
      let closes = 0;
      cursor.on("close", () => closes++);
      try {
        yield* cursor;
      } finally {
        await cursor.close();
        assert.equal(closes, 1);
        cursor.readBufferedDocuments();
        assert(cursor.closed);
      }
    }
    await check("mongo", read, () =>
      col.updateOne({ id: 4 }, { $set: { "parts.1.body": "changed" } }),
    );
  } finally {
    await session.endSession();
    try {
      if (created) await col.drop();
    } finally {
      await client.close();
    }
  }
}
try {
  await sql("postgres");
  await sql("mysql");
  await mongo();
} finally {
  engine.free();
}
