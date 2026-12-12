import { createReadStream } from "node:fs";
import { readdir, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, resolve } from "node:path";

const [directory, component] = process.argv.slice(2);
if (!directory || !component) {
  throw new Error(
    "node playground-precision-worker.mjs CLIENT_BUILD COMPONENT",
  );
}
const root = resolve(directory);
const worker = (await readdir(join(root, "assets"))).find((file) =>
  /^playground-advanced-search\.worker-.*\.js$/u.test(file),
);
if (!worker) throw new Error("advanced playground worker is missing");

const html = `<!doctype html><meta charset="utf-8"><title>kfind Precision Worker</title>
<script type="module">
window.measurePrecision = async () => {
  const worker = new Worker(${JSON.stringify(`/assets/${worker}`)}, { type: "module" });
  const rows = [];
  try {
    for (const precision of ["syntax", "frame", "syntax", "frame", "syntax"]) {
      const id = rows.length + 1;
      const loading = [];
      const start = performance.now();
      const reply = await new Promise((resolve, reject) => {
        worker.onerror = reject;
        worker.onmessage = ({ data }) => {
          if (data.id !== id) return;
          if (data.loading) loading.push(data.loading);
          else if (data.error) reject(new Error(data.error));
          else resolve(data);
        };
        worker.postMessage({
          id, precision, recovery: "off", detail: "evidence",
          query: "v:검증하다", text: "사용자가 입력을 검증했다. 🙂",
          options: { mode: "smart", precise: true },
          source: { scope: "raw", details: true },
        });
      });
      rows.push({ precision, loading, elapsed: performance.now() - start, search: reply.elapsedMilliseconds, result: reply.result });
    }
  } finally {
    worker.terminate();
  }
  return rows;
};
</script>`;

const types = new Map([
  [".js", "text/javascript"],
  [".wasm", "application/wasm"],
]);
const server = createServer(async (request, response) => {
  const path = new URL(request.url, "http://localhost").pathname;
  if (path === "/") {
    response
      .writeHead(200, {
        "content-type": "text/html",
        "cache-control": "no-store",
      })
      .end(html);
    return;
  }
  const file =
    path === "/api/component-resource"
      ? component
      : path.startsWith("/assets/")
        ? join(root, path)
        : undefined;
  if (!file) {
    response.writeHead(404).end();
    return;
  }
  try {
    response.writeHead(200, {
      "content-type": types.get(extname(file)) ?? "application/octet-stream",
      "content-length": (await stat(file)).size,
      "cache-control": "no-store",
    });
    createReadStream(file).pipe(response);
  } catch {
    response.writeHead(404).end();
  }
});
server.listen(0, "127.0.0.1", () => console.log(server.address().port));
