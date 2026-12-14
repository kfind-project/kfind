import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { Writable } from "node:stream";
import { setTimeout as delay } from "node:timers/promises";
import {
  compileAsync,
  postgresSearchAsync,
} from "../../packages/kfind/node.js";
import { writeMatches } from "./async-stream.mjs";
import { stream } from "./client.mjs";

const { Pool } = createRequire(resolve("target/pg/consumer.cjs"))("pg");
const pool = new Pool({ max: 1 });
const prepare = () => compileAsync("API", { mode: "literal" });
const matcher = await prepare();
try {
  await pool.query(`CREATE TEMP TABLE posts(id int PRIMARY KEY,tenant int,title varchar,body text);
    INSERT INTO posts SELECT i,7,'API',CASE WHEN i=1 THEN repeat('API ',100001) END
    FROM generate_series(1,32) i;
    INSERT INTO posts VALUES (33,8,'API','API');`);
  const search = await postgresSearchAsync(matcher, ["title", "body"], 0, {
    scope: "raw",
  });
  const client = await pool.connect();
  try {
    await client.query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY");
    for (const stop of [true, false]) {
      const rows = stream(
        client,
        "SELECT * FROM posts ORDER BY id",
        [],
        undefined,
        1,
      );
      const report = await search.visitMatchesAsync(rows, 1, async () => !stop);
      assert.equal(report.reason, stop ? "consumer-stop" : "document-limit");
      assert.equal(report.documents, stop ? 0 : 1);
      assert.equal(report.consumed, stop ? 1 : 100002);
      assert.equal(
        (await client.query("SELECT * FROM pg_cursors WHERE name='candidates'"))
          .rowCount,
        0,
      );
    }
    for (const stop of [true, false]) {
      const rows = stream(
        client,
        "SELECT * FROM posts WHERE id>1 ORDER BY id",
        [],
        undefined,
        3,
      );
      const received = [];
      const report = await search.visitMatchesAsync(
        rows,
        5,
        async (row, field) => {
          received.push([row.id, field]);
          return !stop || row.id !== 3;
        },
        { inputCount: 8, inputBytes: 12 },
      );
      assert.equal(report.reason, stop ? "consumer-stop" : "document-limit");
      assert.equal(report.documents, stop ? 1 : 5);
      assert.deepEqual(
        received,
        (stop ? [2, 3] : [2, 3, 4, 5, 6]).map((id) => [id, "title"]),
      );
      assert.equal(
        (await client.query("SELECT * FROM pg_cursors WHERE name='candidates'"))
          .rowCount,
        0,
      );
    }
    await client.query("COMMIT");
  } finally {
    client.release();
  }

  const server = createServer(async (_, res) => {
    const controller = new AbortController();
    res.once("close", () => controller.abort());
    try {
      const page = await writeMatches(pool, matcher, res, controller.signal);
      res.end(
        JSON.stringify({ ...page, verification: [...page.verification] }) +
          "\n",
      );
    } catch (error) {
      res.destroy(error);
    }
  });
  server.listen(0, "127.0.0.1");
  try {
    await once(server, "listening");
    const response = await fetch("http://127.0.0.1:" + server.address().port);
    await delay(50);
    let rest = "",
      count = 0,
      last;
    for await (const chunk of response.body.pipeThrough(
      new TextDecoderStream(),
    )) {
      const lines = (rest + chunk).split("\n");
      rest = lines.pop();
      for (const line of lines) {
        last = JSON.parse(line);
        if (last.hit) {
          count++;
          assert.equal(last.id, Math.max(1, count - 100001));
          assert.equal(
            last.field,
            count > 1 && count <= 100002 ? "body" : "title",
          );
        }
      }
    }
    assert.equal(count, 100033);
    assert.equal(last.reason, "exhausted");
    assert.deepEqual(last.verification, ["complete"]);
  } finally {
    server.close();
  }

  for (const failure of ["cancel", "error"]) {
    const worker = await prepare();
    const controller = new AbortController();
    let calls = 0;
    const sink = new Writable({
      highWaterMark: 1,
      write(chunk, encoding, done) {
        if (++calls === 3) {
          if (failure === "error")
            return setImmediate(done, new Error("sink failed"));
          controller.abort();
        }
        setTimeout(done, 3);
      },
    });
    try {
      await assert.rejects(
        writeMatches(pool, worker, sink, controller.signal),
        failure === "cancel" ? /abort/i : /sink failed/,
      );
      assert.equal(calls, 3);
      assert.equal(
        (await pool.query("SELECT * FROM pg_cursors WHERE name='candidates'"))
          .rowCount,
        0,
      );
      assert.equal(
        (await pool.query("SHOW transaction_read_only")).rows[0]
          .transaction_read_only,
        "off",
      );
    } finally {
      worker.free();
      sink.destroy();
    }
  }
} finally {
  matcher.free();
  await pool.end();
}
