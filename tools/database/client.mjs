import { createRequire } from "node:module";
const driver = createRequire(
  new URL("../../target/db/example.cjs", import.meta.url),
);
export const { MongoClient, ObjectId, BSON } = driver("mongodb");
export const { createPool } = driver("mysql2/promise");
export function clients() {
  const { MYSQL_URL, MONGO_URL } = process.env;
  if (!MYSQL_URL || !MONGO_URL)
    throw new Error("set MYSQL_URL and MONGO_URL for dedicated test databases");
  return { pool: createPool(MYSQL_URL), mongo: new MongoClient(MONGO_URL) };
}
