import { createServer } from "node:http";
import { createReadStream } from "node:fs";
import { stat } from "node:fs/promises";
import { join } from "node:path";

const [wasmDir, resourceDir] = process.argv.slice(2);
const javascript = "text/javascript";
const binary = "application/octet-stream";
const routes = new Map([
  ["/run.mjs", [new URL("browser-wasm.mjs", import.meta.url), javascript]],
  ["/kfind.js", [join(wasmDir, "kfind.js"), javascript]],
  ["/kfind_bg.wasm", [join(wasmDir, "kfind_bg.wasm"), "application/wasm"]],
  ...["lexicon.bin", "morphology-component-compact.kfc", "krdict.kfpf"].map((name) =>
    [`/${name}`, [join(resourceDir, name), binary]]),
]);
const server = createServer(async (req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  if (path === "/") {
    res.writeHead(200, { "content-type": "text/html", "cache-control": "no-store" });
    res.end("<!doctype html><title>kfind WASM benchmark</title>");
    return;
  }
  const match = routes.get(path);
  if (!match) {
    res.writeHead(404).end();
    return;
  }
  const [file, type] = match;
  res.writeHead(200, { "content-type": type, "content-length": (await stat(file)).size,
    "cache-control": "no-store" });
  createReadStream(file).pipe(res);
});
server.listen(0, "127.0.0.1", () => console.log(server.address().port));
