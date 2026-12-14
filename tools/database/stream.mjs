import { once } from "node:events";
import { BSON } from "./client.mjs";
import {
  mysqlSearchAsync,
  mongoSearchAsync,
} from "../../packages/kfind/node.js";

export async function* mysqlRows(db, tenant, search, signal) {
  let after;
  for (;;) {
    signal?.throwIfAborted();
    const key = after ? " AND (priority,id) > (?,?)" : "";
    const [rows] = await db.execute(
      "SELECT id,priority,title,body FROM posts WHERE tenant=?" +
        key +
        " AND " +
        search.sql +
        " ORDER BY priority,id LIMIT 32",
      [tenant, ...(after ?? []), ...search.parameters],
    );
    for (const row of rows) {
      signal?.throwIfAborted();
      yield row;
    }
    if (rows.length < 32) return;
    const last = rows.at(-1);
    after = [last.priority, last.id];
  }
}

async function consume(search, rows, output, signal, limit) {
  const flow = {
    signal,
    inputCount: 64,
    inputBytes: 4 * 1024 * 1024,
    batchSize: 32,
    batchBytes: 256 * 1024,
  };
  return search.visitMatchesAsync(
    rows,
    limit,
    async (row, path, hit) => {
      signal.throwIfAborted();
      if (
        !output.write(
          BSON.EJSON.stringify(
            { id: row._id ?? row.id, path, hit },
            { relaxed: false },
          ) + "\n",
        )
      )
        await once(output, "drain", { signal });
    },
    flow,
  );
}

export async function mysqlStream(
  pool,
  matcher,
  tenant,
  output,
  signal,
  limit,
) {
  const search = await mysqlSearchAsync(matcher, ["title", "body"], 3, {
    scope: "raw",
  });
  const db = await pool.getConnection();
  let reusable = false;
  try {
    await db.query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ");
    await db.query("START TRANSACTION READ ONLY");
    try {
      return await consume(
        search,
        mysqlRows(db, tenant, search, signal),
        output,
        signal,
        limit,
      );
    } finally {
      await db.rollback();
      reusable = true;
    }
  } finally {
    if (reusable) db.release();
    else db.destroy();
  }
}

export async function mongoStream(
  { client, posts },
  matcher,
  tenant,
  output,
  signal,
  limit,
) {
  const search = await mongoSearchAsync(
    matcher,
    ["title", "body", "sections.text", "tags"],
    { scope: "raw" },
  );
  const session = client.startSession({ snapshot: true });
  try {
    const rows = posts
      .find({ $and: [{ tenant }, search.filter] }, { session, signal })
      .sort({ priority: 1, _id: 1 })
      .batchSize(32);
    try {
      return await consume(search, rows, output, signal, limit);
    } finally {
      await rows.close();
    }
  } finally {
    await session.endSession();
  }
}

export async function respond(
  stream,
  client,
  matcher,
  tenant,
  response,
  limit,
) {
  const controller = new AbortController();
  const cancel = () => controller.abort();
  response.once("close", cancel);
  try {
    response.setHeader("Content-Type", "application/x-ndjson");
    const state = await stream(
      client,
      matcher,
      tenant,
      response,
      controller.signal,
      limit,
    );
    response.end(
      JSON.stringify({
        ...state,
        enumerations: [...state.enumerations],
        verification: [...state.verification],
      }) + "\n",
    );
  } catch (error) {
    response.destroy();
    throw error;
  } finally {
    response.off("close", cancel);
  }
}
