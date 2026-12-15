import * as bindings from "../generated/kfind_bg.js";

// Each Worker owns one instance. Only message visits may suspend, and only
// while the consumer holds the single outstanding batch.
export async function workerBindings(bytes, transport) {
  const imports = { ...bindings };
  const suspend =
    transport === "message" && typeof WebAssembly.Suspending === "function";
  if (suspend) {
    // js_sys::Function.call1 is a wasm-bindgen import with a build-specific hash.
    for (const name of Object.keys(imports)) {
      if (name.startsWith("__wbg_call_"))
        imports[name] = new WebAssembly.Suspending(imports[name]);
    }
  }
  const { instance } = await WebAssembly.instantiate(bytes, {
    "./kfind_bg.js": imports,
  });
  const wasm = { ...instance.exports };
  if (suspend)
    wasm.searchmatcher_workerVisit = WebAssembly.promising(
      wasm.searchmatcher_workerVisit,
    );
  bindings.__wbg_set_wasm(wasm);
  wasm.__wbindgen_start();
  return { bindings, memory: wasm.memory };
}
