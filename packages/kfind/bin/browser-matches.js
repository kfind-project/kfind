import { browserEngine } from "./browser-engine.js";
import { workerBindings } from "./worker-wasm.js";
import { serve } from "./match-producer.js";

async function create(transport) {
  const response = await fetch(
    new URL("../generated/kfind_bg.wasm", import.meta.url),
  );
  if (!response.ok) throw new Error("Worker WASM HTTP " + response.status);
  const { bindings } = await workerBindings(
    await response.arrayBuffer(),
    transport,
  );
  return browserEngine(bindings);
}

serve(
  create,
  (receive) => {
    self.onmessage = ({ data }) => receive(data);
  },
  (message) => self.postMessage(message),
);
