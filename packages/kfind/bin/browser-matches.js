import { browserEngine } from "./browser-engine.js";
import * as bindings from "../generated/kfind_bg.js";
import { serve } from "./match-producer.js";

async function create() {
  const response = await fetch(
    new URL("../generated/kfind_bg.wasm", import.meta.url),
  );
  if (!response.ok) throw new Error("Worker WASM HTTP " + response.status);
  const { instance } = await WebAssembly.instantiate(
    await response.arrayBuffer(),
    {
      "./kfind_bg.js": bindings,
    },
  );
  bindings.__wbg_set_wasm(instance.exports);
  instance.exports.__wbindgen_start();
  return browserEngine(bindings);
}

serve(
  create,
  (receive) => {
    self.onmessage = ({ data }) => receive(data);
  },
  (message) => self.postMessage(message),
);
