import { createHash } from "node:crypto";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";
import { once } from "node:events";

const { createKfind } = await import(pathToFileURL(process.argv[2]));
const engine = await createKfind({ resourceProfile: "full" });
try {
  for await (const line of createInterface({ input: process.stdin })) {
    const { index, text, query } = JSON.parse(line);
    const sha256 = createHash("sha256").update(text).digest("hex");
    const byte = (i) => Buffer.byteLength(text.slice(0, i));
    for (const precise of [false, true]) {
      const result = await engine.search(text, query, {
        scope: "raw",
        details: true,
        precise,
      });
      // 모든 하위 원문 범위에 같은 UTF-16 → UTF-8 변환을 적용한다.
      const row = JSON.stringify(
        { index, sha256, query, precise, result },
        (key, value) =>
          (key === "start" || key === "end") && Number.isInteger(value)
            ? byte(value)
            : value,
      );
      if (!process.stdout.write(row + "\n")) await once(process.stdout, "drain");
    }
  }
} finally {
  engine.free();
}
