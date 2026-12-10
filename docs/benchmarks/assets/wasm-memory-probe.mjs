import process from "node:process";
import { performance } from "node:perf_hooks";

let linearPeak = 0;
let memory;
let transferMs = 0;
let transferBytes = 0;
const instance = WebAssembly.Instance;
WebAssembly.Instance = new Proxy(instance, {
  construct(target, args, constructor) {
    const wasm = Reflect.construct(target, args, constructor);
    if (wasm.exports.memory instanceof WebAssembly.Memory) memory = wasm.exports.memory;
    return wasm;
  },
});
const original = TextEncoder.prototype.encodeInto;
TextEncoder.prototype.encodeInto = function (value, output) {
  const started = performance.now();
  const result = original.call(this, value, output);
  if (value.length >= 256 * 1024) {
    transferMs += performance.now() - started;
    transferBytes += result.written;
  }
  return result;
};

export function snapshot() {
  const linear = memory?.buffer.byteLength ?? 0;
  linearPeak = Math.max(linearPeak, linear);
  return { ...process.memoryUsage(), linear, linearPeak, transferMs, transferBytes };
}
