import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { clients } from "./client.mjs";
import {
  createKfind,
  compileAsync,
  mysqlSearch,
  mongoSearch,
  mysqlSearchAsync,
  mongoSearchAsync,
} from "../../packages/kfind/node.js";

const { pool, mongo } = clients();
const db = await pool.getConnection();
const engine = await createKfind();
const query = process.env.QUERY ?? "인공지능",
  options = JSON.parse(process.env.OPTIONS ?? '{"mode":"literal"}');
const m = await engine.compile(query, options),
  worker = await compileAsync(query, options);
const source = { scope: "raw" };
const fields = ["body"];
const sync = [
  mysqlSearch(m, fields, 3, source),
  mongoSearch(m, fields, source),
];
const asyncAdapters = [
  await mysqlSearchAsync(worker, fields, 3, source),
  await mongoSearchAsync(worker, fields, source),
];
async function run(table, n, backend, mode, session) {
  const adapter = (
    mode === "single" || mode === "batch" ? asyncAdapters : sync
  )[backend];
  const start = performance.now();
  let first,
    bytes = 0,
    count = 0,
    hits = 0,
    json = 0,
    fetch = 0;
  const hash = createHash("sha256");
  async function* rows() {
    if (backend === 0) {
      let after = 0;
      const where = mode === "scan" ? "TRUE" : adapter.sql;
      for (;;) {
        const now = performance.now();
        const [chunk] = await db.execute(
          "select id,body from " +
            table +
            " where tenant=? and id>? and id<=? and " +
            where +
            " order by id limit 1024",
          [1, after, n, ...(mode === "scan" ? [] : adapter.parameters)],
        );
        fetch += performance.now() - now;
        for (const row of chunk) {
          count++;
          bytes += Buffer.byteLength(row.body);
          yield row;
        }
        if (chunk.length < 1024) break;
        after = chunk.at(-1).id;
      }
    } else {
      const cursor = mongo
        .db()
        .collection(table)
        .find(
          {
            $and: [
              { tenant: 1, _id: { $lte: n } },
              mode === "scan" ? {} : adapter.filter,
            ],
          },
          { session },
        )
        .sort({ _id: 1 })
        .batchSize(1024);
      try {
        while (true) {
          const now = performance.now();
          const row = await cursor.next();
          fetch += performance.now() - now;
          if (!row) break;
          count++;
          bytes += Buffer.byteLength(row.body);
          yield row;
        }
      } finally {
        await cursor.close();
      }
    }
  }
  function emit(row, name, hit) {
    const now = performance.now();
    first ??= now - start;
    hits++;
    hash.update(JSON.stringify([row.id ?? row._id, name, hit]));
    json += performance.now() - now;
  }
  const state = adapter.visitMatchesAsync
    ? await adapter.visitMatchesAsync(
        rows(),
        n + 1,
        emit,
        mode === "batch"
          ? { inputCount: 128, inputBytes: 4 * 1024 * 1024 }
          : {},
      )
    : await adapter.visitMatches(rows(), n + 1, emit);
  const ms = performance.now() - start;
  assert(state.exhausted && !state.presentationLimited);
  const verification = [...state.verification].sort();
  if (mode === "scan") assert.equal(count, n);
  const digest = hash.digest("hex");
  console.log(
    JSON.stringify({
      table,
      n,
      backend,
      mode,
      count,
      bytes,
      hits,
      documents: state.documents,
      first,
      ms,
      fetch,
      json,
      rss: process.resourceUsage().maxRSS,
      digest,
      verification,
    }),
  );
  return {
    digest,
    documents: state.documents,
    incomplete: verification.filter((status) => status !== "complete"),
  };
}
try {
  for (const n of process.argv.slice(2).map(Number)) {
    const table = n === 121889 ? "wiki_pages" : "wiki_lines";
    const session = mongo.startSession({ snapshot: true });
    try {
      await db.query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ");
      await db.query("START TRANSACTION READ ONLY");
      let reference;
      for (const backend of [0, 1]) {
        for (const mode of (process.env.MODES ?? "scan,candidate").split(",")) {
          const result = await run(table, n, backend, mode, session);
          reference ??= result;
          assert.deepEqual(result, reference);
        }
      }
      assert.deepEqual(reference.incomplete, [], "incomplete verification");
    } finally {
      await db.rollback();
      await session.endSession();
    }
  }
} finally {
  m.free();
  await worker.free();
  engine.free();
  db.release();
  await pool.end();
  await mongo.close();
}
