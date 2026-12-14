import { once } from "node:events";
import { postgresSearchAsync } from "../../packages/kfind/node.js";
import { stream } from "./client.mjs";

// One dedicated connection and snapshot per response.
export async function writeMatches(pool, matcher, output, signal) {
  const search = await postgresSearchAsync(matcher, ["title", "body"], 1, {
    scope: "raw",
  });
  const db = await pool.connect();
  let failed;
  try {
    await db.query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY");
    const rows = stream(
      db,
      `SELECT id,title,body FROM posts WHERE tenant=$1 AND ${search.sql} ORDER BY id`,
      [7, ...search.parameters],
      signal,
      16,
    );
    const page = await search.visitMatchesAsync(
      rows,
      Number.MAX_SAFE_INTEGER,
      async (row, field, hit) => {
        if (!output.write(JSON.stringify({ id: row.id, field, hit }) + "\n"))
          await once(output, "drain", { signal });
      },
      { signal },
    );
    signal.throwIfAborted();
    await db.query("COMMIT");
    return page;
  } catch (error) {
    try {
      await db.query("ROLLBACK");
    } catch (rollback) {
      failed = new AggregateError([error, rollback], "rollback failed");
      throw failed;
    }
    throw error;
  } finally {
    db.release(failed);
  }
}
