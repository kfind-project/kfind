import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { clients } from "./client.mjs";
import {
  createAsyncKfind,
  mysqlSearchAsync,
  mongoSearchAsync,
} from "../../packages/kfind/node.js";

const workers = Number(process.argv[2]);
const { pool, mongo } = clients();
const engine = await createAsyncKfind({
  workers,
  maxPendingRequests: 4,
  maxPendingBytes: 4096,
});
const flow = { inputCount: 128, inputBytes: 4 * 1024 * 1024 };
async function request(backend) {
  const matcher = await engine.compile("이", { mode: "literal" });
  const hash = createHash("sha256");
  try {
    const options = { scope: "raw" };
    const search = backend
      ? await mongoSearchAsync(matcher, ["body"], options)
      : await mysqlSearchAsync(matcher, ["body"], 2, options);
    const rows = backend
      ? mongo
          .db()
          .collection("wiki_lines")
          .find({ $and: [{ _id: { $lte: 1000 }, tenant: 1 }, search.filter] })
          .sort({ _id: 1 })
          .batchSize(128)
      : (
          await pool.execute(
            "select id,body from wiki_lines where tenant=? and id<=? and " +
              search.sql +
              " order by id",
            [1, 1000, ...search.parameters],
          )
        )[0];
    try {
      const state = await search.visitMatchesAsync(
        rows,
        1001,
        (r, name, hit) => {
          hash.update(JSON.stringify([r.id ?? r._id, name, hit]));
        },
        flow,
      );
      assert(state.exhausted && !state.presentationLimited);
      assert.deepEqual([...state.verification], ["complete"]);
      return hash.digest("hex");
    } finally {
      if (backend) await rows.close();
    }
  } finally {
    matcher.free();
  }
}
try {
  for (let round = 0; round < 6; round++) {
    const start = performance.now();
    const hashes = await Promise.all([0, 1, 0, 1].map(request));
    assert.equal(new Set(hashes).size, 1);
    console.log({
      workers,
      round,
      ms: performance.now() - start,
      rss: process.resourceUsage().maxRSS,
      hash: hashes[0],
    });
  }
} finally {
  await engine.free();
  await mongo.close();
  await pool.end();
}
