import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [directory, input] = process.argv.slice(2);
const { createKfind } = await import(pathToFileURL(resolve(directory, "node.js")));
const rows = readFileSync(input, "utf8").trim().split("\n").map(JSON.parse);
const engine = await createKfind({ resourceProfile: "full" });
try {
  for (const precise of [false, true]) {
    for (const details of [false, true]) {
      let matcher;
      let last;
      let hits = 0;
      let elapsed = 0;
      const hash = createHash("sha256");
      try {
        for (const { text, query } of rows) {
          if (last !== query) {
            matcher?.free();
            matcher = undefined;
            matcher = await engine.compile(query, { precise });
            last = query;
          }
          const start = performance.now();
          const result = matcher.search(text, { scope: "raw", details });
          elapsed += performance.now() - start;
          hash.update(JSON.stringify(result) + "\n");
          hits += result.matches.length;
        }
      } finally {
        matcher?.free();
      }
      console.log(directory, precise, details, hits, elapsed, hash.digest("hex"));
    }
  }
} finally {
  engine.free();
}
