import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { Writable } from "node:stream";
import { clients, BSON, ObjectId } from "./client.mjs";
import { respond, mysqlStream, mongoStream } from "./stream.mjs";
import { compileAsync, createAsyncKfind } from "../../packages/kfind/node.js";
const { pool, mongo } = clients();
const docs = Array.from({ length: 75 }, (_, id) => ({
  _id: id,
  tenant: id === 0 ? 2 : 1,
  priority: Math.floor(id / 5),
  title: null,
  body: "API API",
}));
const posts = mongo.db().collection("posts_" + new ObjectId().toHexString());
let created = false;
const prepare = () => compileAsync("API", { mode: "literal" });
try {
  await pool.query(
    "create temporary table posts(id int primary key,tenant int,priority int,title text,body text) engine=InnoDB charset=utf8mb4",
  );
  for (const { _id, tenant, priority, title, body } of docs)
    await pool.execute("insert into posts values(?,?,?,?,?)", [
      _id,
      tenant,
      priority,
      title,
      body,
    ]);
  await mongo.db().createCollection(posts.collectionName);
  created = true;
  await posts.insertMany(docs);
  for (const [stream, client] of [
    [mysqlStream, pool],
    [mongoStream, { client: mongo, posts }],
  ]) {
    const m = await prepare();
    let completion;
    const server = createServer((req, res) => {
      completion = respond(stream, client, m, 1, res, 65);
      completion.catch(() => {});
    });
    try {
      server.listen(0, "127.0.0.1");
      await once(server, "listening");
      const response = await fetch("http://127.0.0.1:" + server.address().port);
      const lines = (await response.text()).trim().split("\n");
      await completion;
      const state = JSON.parse(lines.pop());
      assert.equal(state.reason, "document-limit");
      assert.deepEqual(state.enumerations, ["complete"]);
      assert.deepEqual(state.verification, ["complete"]);
      assert.equal(state.documents, 65);
      assert.deepEqual(
        lines.map((line) => BSON.EJSON.parse(line).id),
        Array.from({ length: 130 }, (_, i) => 1 + Math.floor(i / 2)),
      );
    } finally {
      server.close();
      await m.free();
    }
    const workers = await createAsyncKfind({
      workers: 1,
      maxPendingBytes: 4096,
      maxPendingRequests: 1,
    });
    const controller = new AbortController(),
      worker = await workers.compile("API", { mode: "literal" });
    const out = new Writable({
      highWaterMark: 1,
      write(chunk, encoding, done) {
        controller.abort();
        done();
      },
    });
    const start = performance.now();
    let returned;
    try {
      await assert.rejects(
        stream(client, worker, 1, out, controller.signal, 65),
        { name: "AbortError" },
      );
      returned = performance.now();
    } finally {
      worker.free();
      await workers.free();
    }
    await pool.query("select 1");
    await mongo.db().command({ ping: 1 });
    console.log(stream.name, {
      rejected: returned - start,
      reusable: performance.now() - start,
    });
  }
} finally {
  if (created) await posts.drop();
  await pool.end();
  await mongo.close();
}
