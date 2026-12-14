import { parentPort } from "node:worker_threads";
import { createKfind } from "../node.js";
import { serve } from "./match-producer.js";

serve(
  createKfind,
  (receive) => parentPort.on("message", receive),
  (message) => parentPort.postMessage(message),
  async () => (await import("./literal.js")).replayStore(),
);
