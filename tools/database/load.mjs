import { createInterface } from "node:readline";
import { clients } from "./client.mjs";

const table = process.argv[2];
if (!["wiki_lines", "wiki_pages"].includes(table))
  throw new Error("expected wiki_lines or wiki_pages");
const { pool, mongo } = clients();
try {
  await pool.query(
    "create table " +
      table +
      " (id int primary key, tenant int not null, body mediumtext) engine=InnoDB charset=utf8mb4",
  );
  const collection = await mongo.db().createCollection(table);
  let rows = [],
    bytes = 0,
    count = 0,
    total = 0;
  async function flush() {
    if (!rows.length) return;
    await Promise.all([
      pool.execute(
        "insert into " +
          table +
          " values " +
          rows.map(() => "(?,?,?)").join(","),
        rows.flatMap((r) => [r._id, r.tenant, r.body]),
      ),
      collection.insertMany(rows),
    ]);
    rows = [];
    bytes = 0;
  }
  for await (const line of createInterface({ input: process.stdin })) {
    const [id, body] = JSON.parse(line);
    if (id !== count + 1) throw new Error("unexpected document sequence");
    rows.push({ _id: Number(id), tenant: 1, body });
    const size = Buffer.byteLength(body);
    bytes += size;
    total += size;
    if (rows.length >= 1000 || bytes >= 4 * 1024 * 1024) await flush();
    if (++count % 100000 === 0) console.log(count, total);
  }
  await flush();
  console.log(table, count, total);
} finally {
  await Promise.all([pool.end(), mongo.close()]);
}
