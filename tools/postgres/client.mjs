import { createRequire } from "node:module";
import { resolve } from "node:path";

const { Client } = createRequire(resolve("target/pg/consumer.cjs"))("pg");

export async function connect() {
  const db = new Client();
  await db.connect();
  return db;
}

// Each generator owns one cursor on the caller's transaction and connection.
export async function* stream(db, sql, params, signal, fetchSize = 1024) {
  if (!Number.isSafeInteger(fetchSize) || fetchSize < 1)
    throw new RangeError("invalid fetch size");
  signal?.throwIfAborted();
  await db.query("DECLARE candidates NO SCROLL CURSOR FOR " + sql, params);
  try {
    while (true) {
      signal?.throwIfAborted();
      const { rows } = await db.query(`FETCH ${fetchSize} FROM candidates`);
      yield* rows;
      if (rows.length < fetchSize) return;
    }
  } finally {
    await db.query("CLOSE candidates");
  }
}
