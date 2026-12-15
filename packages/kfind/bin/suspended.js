import { matchOccurrences, occurrenceOptions } from "./occurrences.js";

// Return synchronously between flushes so JSPI switches stacks only at ACKs.
export async function visitSuspended(matcher, request, send) {
  const { text, texts, source, occurrences, requestId, batchSize, batchBytes } =
    request;
  const encoder = new TextEncoder();
  const results = [];
  let batchId = 0;
  for (const [index, document] of (texts ?? [text]).entries()) {
    let batch = [],
      bytes = 0,
      stopped = false;
    async function flush() {
      stopped = await send({ requestId, batchId: ++batchId, batch, bytes });
      batch = [];
      bytes = 0;
      return !stopped;
    }
    function append(hit) {
      const item = texts ? [index, hit] : hit;
      const size = encoder.encode(JSON.stringify(item)).byteLength;
      if (size > batchBytes) throw new RangeError("match exceeds batchBytes");
      function push() {
        bytes += size;
        batch.push(item);
        return batch.length < batchSize || flush();
      }
      return bytes + size > batchBytes
        ? flush().then((ok) => ok && push())
        : push();
    }
    async function visit(emit, options) {
      const result = await matcher.workerVisit(document, emit, options);
      if (result.length === 2) throw result[1];
      return result[0];
    }
    const progress = occurrences
      ? await visitGroups(visit, append, source)
      : await visit(append, source);
    if (batch.length) await flush();
    if (stopped) progress.enumeration = "stopped";
    results.push(progress);
    if (stopped) break;
  }
  return texts ? results : results[0];
}

async function visitGroups(visit, append, options) {
  const { limit, ...source } = occurrenceOptions(options);
  let count = 0,
    limited = false;
  const pending = [];
  async function drain() {
    for (const { primaryIndex, alternativeIndices } of matchOccurrences(
      pending,
    )) {
      if (
        !(await append({
          primary: pending[primaryIndex],
          alternatives: alternativeIndices.map((i) => pending[i]),
        }))
      )
        return false;
      if (++count === limit) {
        limited = true;
        return false;
      }
    }
    pending.length = 0;
    return true;
  }
  const progress = await visit((hit) => {
    if (pending.length && pending[0].start !== hit.start)
      return drain().then((ok) => {
        if (ok) pending.push(hit);
        return ok;
      });
    if (pending.length === options.maxPendingMatches)
      throw new RangeError("maxPendingMatches exceeded");
    pending.push(hit);
    return true;
  }, source);
  if (progress.enumeration === "complete") await drain();
  if (limited) progress.enumeration = "limited";
  return progress;
}
