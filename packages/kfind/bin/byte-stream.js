import { headerBytes, isBinary } from "./binary.js";
import { inputEncoding } from "./encoding-name.js";

function decoderFor(bytes, encoding, legacyDecoder) {
  if (isBinary(bytes, encoding)) throw new TypeError("binary input");
  const bom =
    bytes[0] === 255 && bytes[1] === 254
      ? "utf-16le"
      : bytes[0] === 254 && bytes[1] === 255
        ? "utf-16be"
        : bytes[0] === 239 && bytes[1] === 187 && bytes[2] === 191
          ? "utf-8"
          : undefined;
  if (bom && encoding !== "auto" && bom !== encoding)
    throw new TypeError("encoding conflicts with BOM");
  const label =
    encoding === "auto"
      ? (bom ?? "utf-8")
      : encoding === "cp949"
        ? "euc-kr"
        : encoding;
  if (encoding === "cp949" && legacyDecoder) return legacyDecoder();
  return new TextDecoder(label, { fatal: true });
}

export async function* decodeBytes(chunks, flow, legacyDecoder) {
  const encoding = inputEncoding(flow.encoding ?? "auto");
  const header = new Uint8Array(headerBytes);
  let decoder,
    used = 0;
  const width = Math.max(1, Math.floor(flow.workspaceBytes / 4));
  function* feed(bytes) {
    for (let i = 0; i < bytes.length; i += width) {
      flow.signal?.throwIfAborted();
      const text = decoder.decode(bytes.subarray(i, i + width), {
        stream: true,
      });
      if (text.includes("\0")) throw new TypeError("binary input");
      if (text) yield text;
    }
  }
  for await (const bytes of chunks) {
    flow.signal?.throwIfAborted();
    if (!(bytes instanceof Uint8Array))
      throw new TypeError("expected Uint8Array chunks");
    let at = 0;
    if (!decoder) {
      at = Math.min(header.length - used, bytes.length);
      header.set(bytes.subarray(0, at), used);
      used += at;
      if (used < header.length) continue;
      decoder = await decoderFor(header, encoding, legacyDecoder);
      yield* feed(header);
    }
    yield* feed(bytes.subarray(at));
  }
  if (!decoder) {
    const prefix = header.subarray(0, used);
    decoder = await decoderFor(prefix, encoding, legacyDecoder);
    yield* feed(prefix);
  }
  const tail = decoder.decode();
  if (tail) yield tail;
}
