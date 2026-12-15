import { parentPort } from "node:worker_threads";
import { readFile } from "node:fs/promises";
import { serve } from "./match-producer.js";

serve(
  async (transport) => {
    if (transport !== "message" || typeof WebAssembly.Suspending !== "function")
      return (await import("../node.js")).createKfind();
    const { workerBindings } = await import("./worker-wasm.js");
    const { browserEngine } = await import("./browser-engine.js");
    const bytes = await readFile(
      new URL("../generated/kfind_bg.wasm", import.meta.url),
    );
    const { bindings } = await workerBindings(bytes, transport);
    return browserEngine(bindings, undefined, readFile);
  },
  (receive) => parentPort.on("message", receive),
  (message) => parentPort.postMessage(message),
  async () => (await import("./literal.js")).replayStore(),
);
