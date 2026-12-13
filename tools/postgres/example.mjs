import { createKfind, postgresSearch } from "../../packages/kfind/node.js";
import { connect, stream } from "./client.mjs";

const db = await connect();
const engine = await createKfind();
try {
  await db.query(`CREATE TEMP TABLE posts(id int PRIMARY KEY, tenant int, published date,
    active boolean, deleted_at timestamp, category text, title varchar, body text);
    CREATE TEMP TABLE access_list(post_id int, reader int, PRIMARY KEY(post_id,reader));
    INSERT INTO posts VALUES
      (1,7,'2026-03-01',true,NULL,'업무','권한','사용자가 권한을 확인했다.'),
      (2,7,'2026-03-01',true,NULL,'업무',NULL,'권한과 권한'),
      (3,8,'2026-03-01',true,NULL,'업무','권한',NULL),
      (4,7,'2026-03-02',true,NULL,'업무','권한',NULL);
    INSERT INTO access_list VALUES (1,9),(2,9),(3,9),(4,10)`);
  const matcher = await engine.compile("권한");
  try {
    const search = postgresSearch(matcher, ["title", "body"], 6, {
      scope: "raw",
    });
    await db.query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY");
    let after = [null, null];
    for (;;) {
      const rows = stream(
        db,
        `SELECT p.id, p.published::text AS day, p.title, p.body
        FROM posts p JOIN access_list a ON a.post_id=p.id
        WHERE p.tenant=$1 AND a.reader=$2 AND p.active AND p.deleted_at IS NULL
        AND p.published >= $3 AND p.category=$4
        AND ($5::date IS NULL OR (p.published,p.id)<($5,$6))
        AND ${search.sql} ORDER BY p.published DESC,p.id DESC`,
        [7, 9, "2026-01-01", "업무", ...after, ...search.parameters],
      );
      const page = await search.page(rows, 1, (row, hits) => {
        console.log(
          row.id,
          hits.map(({ name, result }) => [name, result.matches.length]),
        );
        after = [row.day, row.id];
      });
      console.log(page);
      if (page.exhausted) break;
    }
    await db.query("COMMIT");
  } catch (error) {
    await db.query("ROLLBACK");
    throw error;
  } finally {
    matcher.free();
  }
} finally {
  engine.free();
  await db.end();
}
