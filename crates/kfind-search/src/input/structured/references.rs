use std::io::{self, Read};
use std::sync::atomic::AtomicBool;

use kfind_matcher::structured::{
    ReferenceBlock, RootCodeFence, collect_reference_labels, reference_root_block,
    reference_root_checkpoint,
};

use super::RootHtmlBlock;
use crate::input::{check_cancelled, source::SOURCE_CHUNK_BYTES};

enum OpenBlock {
    Html(RootHtmlBlock),
    Fence(RootCodeFence),
}

pub(super) fn collect(
    mut reader: impl Read,
    limit: usize,
    parser_space: usize,
    auto: bool,
    cancelled: Option<&AtomicBool>,
) -> io::Result<Option<String>> {
    let mut input = Vec::with_capacity(SOURCE_CHUNK_BYTES.min(limit));
    let mut buffer = [0; SOURCE_CHUNK_BYTES];
    let mut probe = buffer.len().min(limit);
    let mut definitions = String::new();
    let mut open = None;
    loop {
        check_cancelled(cancelled)?;
        let available = (limit - input.len()).clamp(1, buffer.len());
        let count = match reader.read(&mut buffer[..available]) {
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let used = memchr::memchr(0, &buffer[..count]).unwrap_or(count);
        let eof = count == 0 || used != count;
        let end = input.len() + used;
        if end > limit {
            return Ok(None);
        }
        if end > input.capacity() {
            let capacity = end.max(input.capacity().saturating_mul(2)).min(limit);
            input
                .try_reserve_exact(capacity - input.len())
                .map_err(io::Error::other)?;
        }
        input.extend_from_slice(&buffer[..used]);
        if !eof && input.len() < probe {
            continue;
        }
        let text = match simdutf8::compat::from_utf8(&input) {
            Ok(text) => text,
            Err(error) if !eof && error.error_len().is_none() => {
                std::str::from_utf8(&input[..error.valid_up_to()]).expect("valid UTF-8 prefix")
            }
            Err(error) => return Err(io::Error::new(io::ErrorKind::InvalidData, error)),
        };
        let mut consumed = 0;
        while consumed < text.len() {
            let rest = &text[consumed..];
            if let Some(block) = &mut open {
                let (end, stays_open) = match block {
                    OpenBlock::Html(html) => (
                        html.hidden_prefix(rest, true, false, !eof)
                            .expect("open HTML block"),
                        html.is_open(),
                    ),
                    OpenBlock::Fence(fence) => {
                        let (body, close) = fence.body_prefix(rest, !eof);
                        (close.unwrap_or(body), close.is_none())
                    }
                };
                consumed += end;
                if !stays_open {
                    open = None;
                    continue;
                }
                break;
            }
            let end = if eof {
                rest.len()
            } else {
                let checkpoint = reference_root_checkpoint(rest, parser_space);
                if checkpoint > 0 {
                    checkpoint
                } else if let Some((start, block)) = reference_root_block(rest, parser_space) {
                    match block {
                        ReferenceBlock::Html(end) => {
                            open = Some(OpenBlock::Html(RootHtmlBlock::Body(end)));
                            start
                        }
                        ReferenceBlock::Fence {
                            opening_bytes,
                            fence,
                        } => {
                            open = Some(OpenBlock::Fence(fence));
                            start + opening_bytes
                        }
                    }
                } else {
                    break;
                }
            };
            let batch = &rest[..end];
            if memchr::memmem::find(batch.as_bytes(), b"]:").is_some()
                && !collect_reference_labels(
                    batch,
                    auto,
                    parser_space,
                    &mut definitions,
                    super::decoder::has_reference_label,
                )
            {
                return Ok(None);
            }
            consumed += end;
        }
        if eof {
            return Ok(Some(definitions));
        }
        if consumed == 0 && input.len() == limit {
            return Ok(None);
        }
        input.drain(..consumed);
        probe = SOURCE_CHUNK_BYTES
            .max(input.len().saturating_mul(2))
            .min(limit);
    }
}
