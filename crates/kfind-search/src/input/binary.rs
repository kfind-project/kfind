use super::InputEncoding;

pub(super) const LIMIT: usize = 512;

pub(super) enum Probe {
    File,
    Stream,
}

// A complete text line can be searched while the producer keeps stdin open.
// PNG embeds a newline in its signature.
pub(super) fn needs_more(bytes: &[u8]) -> bool {
    bytes.len() < 16
        && !signature(bytes)
        && (!bytes.contains(&b'\n') || (bytes.len() < 8 && b"\x89PNG\r\n\x1a\n".starts_with(bytes)))
}

pub(super) fn is_binary(bytes: &[u8], requested: InputEncoding) -> bool {
    if matches!(
        bytes,
        [0xff, 0xfe, ..] | [0xfe, 0xff, ..] | [0xef, 0xbb, 0xbf, ..]
    ) {
        return false;
    }
    if signature(bytes) {
        return true;
    }
    if matches!(requested, InputEncoding::Utf16Le | InputEncoding::Utf16Be) {
        return false;
    }
    if memchr::memchr(0, bytes).is_some() {
        return true;
    }
    // Exclude whitespace, terminal escape sequences and isolated controls.
    let controls = bytes
        .iter()
        .filter(|&&b| matches!(b, 1..=8 | 14..=26 | 28..=31 | 127))
        .count();
    controls >= 4 && controls * 8 >= bytes.len()
}

/// Container signatures are hints. Callers must verify the internal structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentHeader {
    Pdf,
    Zip,
}

#[must_use]
pub fn document_header(bytes: &[u8]) -> Option<DocumentHeader> {
    match bytes {
        [
            b'%',
            b'P',
            b'D',
            b'F',
            b'-',
            b'1' | b'2',
            b'.',
            b'0'..=b'9',
            ..,
        ] => Some(DocumentHeader::Pdf),
        [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] | [b'P', b'K', 7, 8, ..] => {
            Some(DocumentHeader::Zip)
        }
        _ => None,
    }
}

fn signature(b: &[u8]) -> bool {
    if document_header(b).is_some() {
        return true;
    }
    match b {
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..]
        | [0xff, 0xd8, 0xff, 0xc0..=0xfe, ..]
        | [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..]
        | [0, 0, 1 | 2, 0, 1..=255, 0, ..]
        | [b'B', b'M', _, _, _, _, 0, 0, 0, 0, ..]
        | [b'I', b'I', 42 | 43, 0, ..]
        | [b'M', b'M', 0, 42 | 43, ..] => true,
        [b'R', b'I', b'F', b'F', _, _, _, _, kind @ ..] => {
            kind.starts_with(b"WEBP") || kind.starts_with(b"WAVE") || kind.starts_with(b"AVI ")
        }
        [0x1f, 0x8b, 8, 0..=31, ..]
        | [0xfd, b'7', b'z', b'X', b'Z', 0, ..]
        | [b'B', b'Z', b'h', b'1'..=b'9', 0x31, 0x41, 0x59, 0x26, 0x53, 0x59, ..]
        | [0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c, ..]
        | [b'R', b'a', b'r', b'!', 26, 7, 0 | 1, ..]
        | [0x28, 0xb5, 0x2f, 0xfd, ..] => true,
        [0x7f, b'E', b'L', b'F', 1 | 2, 1 | 2, 1, ..]
        // Mach-O and Java magic alone can be two valid CP949 characters.
        | [0xfe, 0xed, 0xfa, 0xce | 0xcf, 0..=2, 0, 0, _, ..]
        | [0xce | 0xcf, 0xfa, 0xed, 0xfe, _, 0, 0, 0..=2, ..]
        | [0xca, 0xfe, 0xba, 0xbe | 0xbf, 0, 0, _, _, ..]
        | [0, b'a', b's', b'm', 1, 0, 0, 0, ..] => true,
        [b'M', b'Z', ..] if b.len() >= 64 => {
            let offset = u32::from_le_bytes([b[60], b[61], b[62], b[63]]) as usize;
            offset >= 64 && b.get(offset..).is_some_and(|tail| tail.starts_with(b"PE\0\0"))
        }
        [b'w', b'O', b'F', b'F' | b'2', flavor @ ..] => {
            flavor.starts_with(b"\0\x01\0\0") || flavor.starts_with(b"OTTO") || flavor.starts_with(b"ttcf")
        }
        [0, 1, 0, 0, 0, 1..=255, ..]
        | [b'O', b'T', b'T', b'O', 0, 1..=255, ..]
        | [b't', b't', b'c', b'f', 0, 1 | 2, 0, 0, ..]
        | [b'I', b'D', b'3', 2..=4, 0, ..]
        | [0xff, 0xfb | 0xfa | 0xf3 | 0xf2 | 0xe3 | 0xe2, 0x10..=0xef, ..]
        | [b'f', b'L', b'a', b'C', 0 | 128, 0, 0, 34, ..]
        | [b'O', b'g', b'g', b'S', 0, 0..=7, ..]
        | [0, 0, _, _, b'f', b't', b'y', b'p', ..] => true,
        _ => b.starts_with(b"SQLite format 3\0") || b.starts_with(b"!<arch>\n"),
    }
}
