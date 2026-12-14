// Match the traversal policy in kfind-search/src/input/binary.rs.
export const headerBytes = 16;
export const probeLimit = 512;
const png = [137, 80, 78, 71, 13, 10, 26, 10];

export function needsMore(bytes) {
  return (
    bytes.length < headerBytes &&
    !signature(bytes.toString("latin1")) &&
    (!bytes.includes(10) ||
      (bytes.length < png.length && bytes.every((b, i) => b === png[i])))
  );
}

const images =
  /^(?:\x89PNG\r\n\x1a\n|\xff\xd8\xff[\xc0-\xfe]|GIF8[79]a|\0\0[\x01\x02]\0[^\0]\0|BM.{4}\0{4}|II[*+]\0|MM\0[*+]|%PDF-[12]\.\d|RIFF.{4}(?:WEBP|WAVE|AVI ))/s;
const archives =
  /^(?:PK(?:\x03\x04|\x05\x06|\x07\x08)|\x1f\x8b\x08[\0-\x1f]|\xfd7zXZ\0|BZh[1-9]1AY&SY|7z\xbc\xaf\x27\x1c|Rar!\x1a\x07[\0\x01]|\x28\xb5\x2f\xfd|!<arch>\n)/;
const programs =
  /^(?:\x7fELF[\x01\x02][\x01\x02]\x01|\xfe\xed\xfa[\xce\xcf][\0-\x02]\0\0.|[\xce\xcf]\xfa\xed\xfe.\0\0[\0-\x02]|\xca\xfe\xba[\xbe\xbf]\0\0..|\0asm\x01\0\0\0|SQLite format 3\0)/s;
const fonts =
  /^(?:wOF[F2](?:\0\x01\0\0|OTTO|ttcf)|(?:\0\x01\0\0|OTTO)\0[^\0]|ttcf\0[\x01\x02]\0\0)/;
const media =
  /^(?:ID3[\x02-\x04]\0|\xff[\xfb\xfa\xf3\xf2\xe3\xe2][\x10-\xef]|fLaC[\0\x80]\0\0"|OggS\0[\0-\x07]|\0\0..ftyp)/s;

function signature(head) {
  return (
    images.test(head) ||
    archives.test(head) ||
    programs.test(head) ||
    fonts.test(head) ||
    media.test(head)
  );
}

export function isBinary(bytes, requested) {
  const prefix = bytes.subarray(0, probeLimit);
  const raw = String.fromCharCode(...prefix);
  const head = raw.slice(0, headerBytes);
  if (/^(?:\xff\xfe|\xfe\xff|\xef\xbb\xbf)/.test(head)) return false;
  if (signature(head)) return true;
  if (head.startsWith("MZ") && prefix.length >= 64) {
    const at = new DataView(
      prefix.buffer,
      prefix.byteOffset,
      prefix.byteLength,
    ).getUint32(60, true);
    if (at >= 64 && raw.slice(at, at + 4) === "PE\0\0") return true;
  }
  if (requested === "utf-16le" || requested === "utf-16be") return false;
  if (raw.includes("\0")) return true;
  const controls = raw.match(/[\x01-\x08\x0e-\x1a\x1c-\x1f\x7f]/g);
  return (
    controls !== null &&
    controls.length >= 4 &&
    controls.length * 8 >= prefix.length
  );
}
