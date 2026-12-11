import { isUtf8 } from "node:buffer";

import iconv from "iconv-lite";

const aliases = new Map([
  ["auto", "auto"],
  ["utf-8", "utf-8"],
  ["utf-16le", "utf-16le"],
  ["utf-16be", "utf-16be"],
  ["cp949", "cp949"],
  ["euc-kr", "cp949"],
  ["windows-949", "cp949"],
]);
const utf16ChunkBytes = 16 * 1024 * 1024;
const ambiguousPrefixBytes = 8 * 1024;
const hangul = /[\uac00-\ud7a3]/u;

export function inputEncoding(value) {
  const encoding = aliases.get(value);
  if (encoding === undefined) {
    throw new Error(`알 수 없는 입력 인코딩입니다: ${value}`);
  }
  return encoding;
}

function decode(bytes, encoding) {
  if (encoding === "cp949") {
    const text = iconv.decode(bytes, "cp949");
    if (text.includes("\ufffd")) {
      throw new Error("올바르지 않은 cp949 입력입니다.");
    }
    return text;
  }
  const decoder = new TextDecoder(encoding, { fatal: true });
  if (encoding === "utf-8" || bytes.length <= utf16ChunkBytes) {
    return decoder.decode(bytes);
  }
  // Some Node versions reject a single large UTF-16 input to TextDecoder.
  // Keep the decoder state across chunks so split surrogate pairs stay valid.
  const chunks = [];
  for (let start = 0; start < bytes.length; start += utf16ChunkBytes) {
    chunks.push(
      decoder.decode(bytes.subarray(start, start + utf16ChunkBytes), {
        stream: true,
      }),
    );
  }
  chunks.push(decoder.decode());
  return chunks.join("");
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

function detect(bytes) {
  const start = bytes.findIndex((byte) => byte >= 0x80);
  if (start === -1) return "utf-8";
  const lead = bytes[start];
  const length =
    lead >= 0xf0 && lead <= 0xf4 ? 4 : lead >= 0xe0 && lead <= 0xef ? 3 : 2;
  const startsWithUtf8 = validUtf8(bytes.subarray(start, start + length));
  const startsWithWideUtf8 = startsWithUtf8 && length > 2;
  const prefix = bytes.subarray(start, start + ambiguousPrefixBytes);
  const last = prefix.length < ambiguousPrefixBytes;
  if (startsWithWideUtf8 && validUtf8(prefix, !last)) return "utf-8";
  const legacy = iconv.decode(bytes.subarray(start, start + 2), "cp949");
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

export function decodeInput(bytes, requested = "auto") {
  const bom = bomEncoding(bytes);
  if (bom && requested !== "auto" && requested !== bom) {
    throw new Error("BOM과 지정한 입력 인코딩이 일치하지 않습니다.");
  }
  const encoding = requested === "auto" ? (bom ?? detect(bytes)) : requested;
  try {
    return { text: decode(bytes, encoding), encoding };
  } catch (error) {
    if (error?.code !== "ERR_ENCODING_INVALID_ENCODED_DATA") throw error;
    throw new Error(`올바르지 않은 ${encoding} 입력입니다.`);
  }
}
