import { isAscii, isUtf8 } from "node:buffer";

import iconv from "iconv-lite";
import { headerBytes, isBinary, needsMore, probeLimit } from "./binary.js";

export { inputEncoding } from "./encoding-name.js";
const ambiguousPrefixBytes = 8 * 1024;
const utf16ChunkBytes = 16 * 1024 * 1024;
const hangul = /[\uac00-\ud7a3]/u;

export function createDecoder(encoding) {
  if (encoding === "cp949") {
    const decoder = iconv.getDecoder(encoding);
    function strict(text) {
      if (text.includes("\ufffd")) {
        throw new Error("올바르지 않은 cp949 입력입니다.");
      }
      return text;
    }
    return {
      write: (bytes) => strict(decoder.write(bytes)),
      finish: () => strict(decoder.end() ?? ""),
    };
  }
  // The input adapter removes only the BOM at the beginning of the input.
  const decoder = new TextDecoder(encoding, { fatal: true, ignoreBOM: true });
  function decode(bytes, stream) {
    try {
      return decoder.decode(bytes, { stream });
    } catch (error) {
      if (error?.code !== "ERR_ENCODING_INVALID_ENCODED_DATA") throw error;
      throw new Error(`올바르지 않은 ${encoding} 입력입니다.`);
    }
  }
  return {
    write: (bytes) => decode(bytes, true),
    finish: () => decode(undefined, false),
    single: (bytes) => decode(bytes, false),
  };
}

function bomEncoding(bytes) {
  if (bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) {
    return "utf-8";
  }
  if (bytes[0] === 0xff && bytes[1] === 0xfe) return "utf-16le";
  if (bytes[0] === 0xfe && bytes[1] === 0xff) return "utf-16be";
  return undefined;
}

function validUtf8(bytes, stream = false) {
  if (isUtf8(bytes)) return true;
  if (!stream) return false;
  try {
    new TextDecoder("utf-8", { fatal: true }).decode(bytes, { stream: true });
    return true;
  } catch {
    return false;
  }
}

function detect(prefix) {
  const lead = prefix[0];
  const length =
    lead >= 0xf0 && lead <= 0xf4 ? 4 : lead >= 0xe0 && lead <= 0xef ? 3 : 2;
  const startsWithUtf8 = validUtf8(prefix.subarray(0, length));
  const startsWithWideUtf8 = startsWithUtf8 && length > 2;
  const last = prefix.length < ambiguousPrefixBytes;
  if (startsWithWideUtf8 && validUtf8(prefix, !last)) return "utf-8";
  const legacy = iconv.decode(prefix.subarray(0, 2), "cp949");
  if (!legacy.includes("\ufffd")) {
    if (!startsWithUtf8 && hangul.test(legacy)) return "cp949";
    if (!startsWithWideUtf8 && validUtf8(prefix, !last)) return "utf-8";
    if (hangul.test(legacy)) return "cp949";
    const decoder = iconv.getDecoder("cp949");
    const text = decoder.write(prefix) + (last ? (decoder.end() ?? "") : "");
    if (text.includes("\ufffd")) {
      if (startsWithWideUtf8) return "utf-8";
    } else if (hangul.test(text)) {
      return "cp949";
    }
  } else if (startsWithUtf8) {
    return "utf-8";
  }
  throw new Error("입력 인코딩을 판별할 수 없습니다. --encoding을 지정하세요.");
}

function resolveBom(bytes, requested) {
  const bom = bomEncoding(bytes);
  if (bom && requested !== "auto" && requested !== bom) {
    throw new Error("BOM과 지정한 입력 인코딩이 일치하지 않습니다.");
  }
  return {
    encoding: bom ?? (requested === "auto" ? undefined : requested),
    size: bom === "utf-8" ? 3 : bom ? 2 : 0,
  };
}

export function decodeInput(bytes, requested = "auto") {
  const header = resolveBom(bytes, requested);
  const start = header.encoding ? -1 : bytes.findIndex((byte) => byte >= 0x80);
  const encoding =
    header.encoding ??
    (start === -1
      ? "utf-8"
      : detect(bytes.subarray(start, start + ambiguousPrefixBytes)));
  const decoder = createDecoder(encoding);
  const width = encoding.startsWith("utf-16") ? utf16ChunkBytes : bytes.length;
  const source = bytes.subarray(header.size);
  if (decoder.single && source.length <= width) {
    return { text: decoder.single(source), encoding };
  }
  const text = [];
  for (let at = header.size; at < bytes.length; at += width) {
    text.push(decoder.write(bytes.subarray(at, at + width)));
  }
  text.push(decoder.finish());
  return { text: text.join(""), encoding };
}

export async function streamInput(
  chunks,
  requested,
  consume,
  skipBinary,
  sourceKind,
) {
  let decoded = [];
  const liveProbe = skipBinary && sourceKind !== "file";
  const minimum = skipBinary ? (liveProbe ? headerBytes : probeLimit) : 3;
  let header;
  let headerLength = 0;
  let headerRead = false;
  let probe;
  let probeLength = 0;
  let encoding;
  let decoder;

  function append(text) {
    if (text.length > 0) decoded.push(text);
  }

  function receive() {
    if (decoded.length === 0) return true;
    const text = decoded.length === 1 ? decoded[0] : decoded.join("");
    decoded = [];
    return consume(text, encoding);
  }

  function select(selected) {
    encoding = selected;
    decoder = createDecoder(encoding);
  }

  function decodeChunk(bytes) {
    if (bytes.length === 0) return;
    if (!decoder) {
      if (!probe) {
        if (isAscii(bytes)) {
          append(bytes.toString("latin1"));
          return;
        }
        const start = bytes.findIndex((byte) => byte >= 0x80);
        append(bytes.toString("latin1", 0, start));
        bytes = bytes.subarray(start);
        probe = Buffer.allocUnsafe(ambiguousPrefixBytes);
      }
      const take = Math.min(bytes.length, probe.length - probeLength);
      bytes.copy(probe, probeLength, 0, take);
      probeLength += take;
      if (probeLength < probe.length) return;
      select(detect(probe));
      append(decoder.write(probe));
      probe = undefined;
      bytes = bytes.subarray(take);
    }
    if (bytes.length > 0) append(decoder.write(bytes));
  }

  function decodeHeader(bytes) {
    if (skipBinary && isBinary(bytes, requested)) {
      skipBinary();
      return false;
    }
    const selected = resolveBom(bytes, requested);
    if (selected.encoding) select(selected.encoding);
    decodeChunk(bytes.subarray(selected.size));
    headerRead = true;
    return true;
  }

  for await (const chunk of chunks) {
    if (headerRead) {
      decodeChunk(chunk);
    } else if (!headerLength && chunk.length >= minimum) {
      if (!decodeHeader(chunk)) return undefined;
    } else {
      header ??= Buffer.allocUnsafe(skipBinary ? probeLimit : minimum);
      const take = chunk.copy(header, headerLength);
      headerLength += take;
      const bytes = header.subarray(0, headerLength);
      if (liveProbe ? needsMore(bytes) : headerLength < minimum) continue;
      if (!decodeHeader(bytes)) return undefined;
      decodeChunk(chunk.subarray(take));
    }
    if (!(await receive())) return undefined;
  }
  if (
    !headerRead &&
    !decodeHeader(header?.subarray(0, headerLength) ?? Buffer.alloc(0))
  )
    return undefined;
  if (probe) {
    const prefix = probe.subarray(0, probeLength);
    select(detect(prefix));
    append(decoder.write(prefix));
  }
  if (decoder) append(decoder.finish());
  encoding ??= "utf-8";
  return (await receive()) ? encoding : undefined;
}

export async function decodeInputStream(chunks, requested) {
  const decoded = [];
  const encoding = await streamInput(chunks, requested, (text) => {
    decoded.push(text);
    return true;
  });
  return { text: decoded.join(""), encoding };
}
