use std::cell::OnceCell;
use std::io::{self, Read};
use std::ops::Range;
use std::sync::atomic::AtomicBool;

use kfind_matcher::structured::{
    ReferenceCatalog, collect_reference_labels, possible_reference_destination,
};
use kfind_matcher::structured_profile::{self as profile, Stage};
use memchr::{memchr, memchr2, memrchr};

use super::{InputSearchError, PrefixAction, SourceStore};
use crate::input::encoding::DecodedReader;
use crate::input::source::SOURCE_CHUNK_BYTES;
use crate::input::{RecordSource, check_cancelled};

pub(super) struct Tail {
    pub bytes: Vec<u8>,
    pub binary_offset: Option<u64>,
    pub offset: usize,
    pub reference_definitions_absent: bool,
    pub reference_labels: Option<String>,
}

pub(super) struct Window<'a> {
    pub(super) limit: usize,
    pub(super) incremental: bool,
    pub(super) intra_line: bool,
    pub(super) probe_bytes: usize,
    pub(super) markdown_replay: bool,
    pub(super) auto: bool,
    pub(super) parser_space: usize,
    pub(super) cancelled: Option<&'a AtomicBool>,
}

#[derive(Clone, Copy)]
pub(super) struct ReferenceState<'a> {
    pub(super) absence_confirmed: bool,
    pub(super) catalog: Option<&'a ReferenceCatalog<'a>>,
}

impl ReferenceState<'_> {
    fn complete(self) -> bool {
        self.absence_confirmed || self.catalog.is_some()
    }
}

pub(super) struct Prefix<'a> {
    pending: &'a [u8],
    range: Range<usize>,
    validated: &'a OnceCell<Option<&'a str>>,
}

impl Prefix<'_> {
    pub(super) fn bytes(&self) -> &[u8] {
        &self.pending[self.range.clone()]
    }

    pub(super) fn text(&self) -> Option<&str> {
        let text = self
            .validated
            .get_or_init(|| match simdutf8::compat::from_utf8(self.pending) {
                Ok(text) => Some(text),
                Err(error) if error.error_len().is_none() => {
                    simdutf8::compat::from_utf8(&self.pending[..error.valid_up_to()]).ok()
                }
                Err(_) => None,
            })
            .as_ref()?;
        text.get(self.range.start..self.range.end.min(text.len()))
    }
}

pub(super) fn search(
    reader: &mut DecodedReader<'_, impl Read>,
    window: Window<'_>,
    mut store: Option<&mut SourceStore>,
    mut visit: impl FnMut(
        Prefix<'_>,
        usize,
        usize,
        Option<&mut SourceStore>,
        ReferenceState<'_>,
    ) -> PrefixAction,
) -> Result<Tail, InputSearchError> {
    let mut bytes = Vec::with_capacity(SOURCE_CHUNK_BYTES.min(window.limit));
    let mut buffer = [0; SOURCE_CHUNK_BYTES];
    let mut position = 0;
    let mut complete_line_end = 0;
    let mut probe_at = window.probe_bytes.min(window.limit);
    let mut skip_line = false;
    let mut reference_markers = ReferenceMarkers::default();
    let mut replay: Option<Replay> = None;
    let reference_labels = OnceCell::new();
    let mut previous_labels = String::new();
    let mut catalog = None;
    let mut absence_confirmed = false;
    let binary_offset = 'input: loop {
        let start = bytes.len();
        let available = window.limit - start;
        let read_len = available.clamp(1, buffer.len());
        let read = if let Some(replay) = &mut replay {
            check_cancelled(window.cancelled).and_then(|()| replay.read(&mut buffer[..read_len]))
        } else {
            reader
                .read(&mut buffer[..read_len])
                .inspect(|&len| profile::record(Stage::Decode, len))
        };
        let len = match read {
            Ok(len) => len,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        let eof = len == 0;
        if eof && window.markdown_replay && !absence_confirmed && catalog.is_none() {
            reference_markers.observe(&bytes);
            reference_markers.finish();
            if !reference_markers.found {
                if previous_labels.is_empty() {
                    absence_confirmed = true;
                } else {
                    let labels =
                        reference_labels.get_or_init(|| std::mem::take(&mut previous_labels));
                    catalog = Some(ReferenceCatalog::from_label_definitions(labels));
                }
                probe_at = window.probe_bytes;
            }
        }
        let added = &buffer[..len];
        let nul = memchr(0, added);
        let mut added = &added[..nul.unwrap_or(len)];
        if skip_line {
            // Keep the terminator so the next batch can distinguish the
            // counted line from lines that have not been searched yet.
            let skip = memchr(b'\n', added).unwrap_or(added.len());
            if window.markdown_replay && !absence_confirmed && catalog.is_none() {
                reference_markers.observe(&added[..skip]);
            }
            position += skip;
            added = &added[skip..];
            if added.is_empty() {
                if eof || nul.is_some() {
                    if eof {
                        break None;
                    }
                    break Some(position as u64);
                }
                continue;
            }
            skip_line = false;
        }
        if let Some(last) = memrchr(b'\n', added) {
            complete_line_end = start + last + 1;
        }
        let end = start + added.len();
        if end > window.limit {
            return Err(exhausted(position, window.limit));
        }
        if end > bytes.capacity() {
            let capacity = end
                .max(bytes.capacity().saturating_mul(2))
                .min(window.limit);
            bytes
                .try_reserve_exact(capacity - start)
                .map_err(io::Error::other)?;
        }
        if let Some(store) = store.as_deref_mut() {
            store.set_encoding(reader.selected.get());
            if replay.is_none() {
                store.append(added)?;
            }
        }
        bytes.extend_from_slice(added);
        if nul.is_some() {
            let binary = position + start + added.len();
            bytes.truncate(complete_line_end);
            break Some(binary as u64);
        }
        // Allow several settled batches to share this input and its UTF-8
        // view. Compact the buffer once before reading more decoded bytes.
        let validated = OnceCell::new();
        let mut discarded = 0;
        loop {
            let pending = bytes.len() - discarded;
            let ready = if window.intra_line {
                pending
            } else {
                complete_line_end
            };
            if !window.incremental || ready < probe_at && pending != window.limit {
                break;
            }
            let references = ReferenceState {
                absence_confirmed,
                catalog: catalog.as_ref(),
            };
            match visit(
                Prefix {
                    pending: &bytes,
                    range: discarded..discarded + ready,
                    validated: &validated,
                },
                complete_line_end,
                position,
                store.as_deref_mut(),
                references,
            ) {
                PrefixAction::Error(error) => return Err(error),
                PrefixAction::Stop => {
                    bytes.clear();
                    break 'input None;
                }
                action @ (PrefixAction::Discard(consumed)
                | PrefixAction::DiscardMarkdown(consumed)) => {
                    debug_assert!(consumed > 0);
                    if window.markdown_replay && !references.complete() {
                        let batch = &bytes[discarded..discarded + consumed];
                        let undecided_history = reference_markers.found;
                        reference_markers.observe(batch);
                        if !undecided_history
                            && reference_markers.found
                            && matches!(action, PrefixAction::DiscardMarkdown(_))
                            && let Ok(text) = std::str::from_utf8(batch)
                        {
                            let known = previous_labels.len();
                            if collect_reference_labels(
                                text,
                                window.auto,
                                window.parser_space,
                                &mut previous_labels,
                                has_reference_label,
                            ) {
                                reference_markers = ReferenceMarkers::default();
                            } else {
                                previous_labels.truncate(known);
                            }
                        }
                    }
                    discarded += consumed;
                    position += consumed;
                    complete_line_end = complete_line_end.saturating_sub(consumed);
                    probe_at = window.probe_bytes;
                }
                PrefixAction::SkipLine => {
                    if window.markdown_replay && !references.complete() {
                        reference_markers.observe(&bytes[discarded..]);
                    }
                    position += pending;
                    discarded = bytes.len();
                    probe_at = window.probe_bytes;
                    skip_line = true;
                    break;
                }
                PrefixAction::CheckReferenceDefinitions => {
                    // Earlier settled batches are no longer in the replay source.
                    if reference_markers.found {
                        return Err(exhausted(position, window.limit));
                    }
                    let prefix = &bytes[discarded..];
                    reference_markers.observe(prefix);
                    let (rest, labels) = inspect_remainder(
                        reader,
                        &mut buffer,
                        store.as_deref_mut(),
                        (prefix, position + pending),
                        &mut reference_markers,
                        &window,
                    )?;
                    previous_labels
                        .push_str(&labels.ok_or_else(|| exhausted(position, window.limit))?);
                    if previous_labels.is_empty() {
                        absence_confirmed = true;
                    } else {
                        let labels =
                            reference_labels.get_or_init(|| std::mem::take(&mut previous_labels));
                        catalog = Some(ReferenceCatalog::from_label_definitions(labels));
                    }
                    replay = Some(rest);
                }
                PrefixAction::Keep => {
                    // Reconsider an unfinished region at geometrically spaced checkpoints.
                    probe_at = ready.saturating_mul(2).min(window.limit);
                    break;
                }
            }
        }
        if discarded != 0 {
            bytes.drain(..discarded);
        }
        if eof {
            break None;
        }
    };
    Ok(Tail {
        bytes,
        binary_offset,
        offset: position,
        reference_definitions_absent: absence_confirmed,
        reference_labels: reference_labels
            .into_inner()
            .or_else(|| (!previous_labels.is_empty()).then_some(previous_labels)),
    })
}

fn exhausted(position: usize, limit: usize) -> InputSearchError {
    InputSearchError::Io(io::Error::other(format!(
        "decoded input from byte {position} has no settled boundary within {limit} bytes of search workspace",
    )))
}

#[derive(Default)]
struct ReferenceMarkers {
    found: bool,
    line: ReferenceLine,
    label: ReferenceLabel,
    destination: Option<ReferenceDestination>,
    after_cr: bool,
}

#[derive(Default)]
enum ReferenceLine {
    #[default]
    ContainerPrefix,
    Content,
}

#[derive(Default)]
enum ReferenceLabel {
    #[default]
    None,
    Open,
    Escaped,
    Closed,
}

#[derive(Default)]
struct ReferenceDestination {
    bytes: Vec<u8>,
    continuation: bool,
}

impl ReferenceMarkers {
    fn observe(&mut self, bytes: &[u8]) {
        profile::record(Stage::ReferenceMarker, bytes.len());
        self.scan(bytes, true);
    }

    fn scan(&mut self, mut bytes: &[u8], check_destination: bool) {
        while !self.found && !bytes.is_empty() {
            if std::mem::take(&mut self.after_cr) && bytes[0] == b'\n' {
                bytes = &bytes[1..];
                continue;
            }
            if let Some(destination) = &mut self.destination {
                let newline = memchr2(b'\r', b'\n', bytes);
                let end = newline.unwrap_or(bytes.len());
                if end > SOURCE_CHUNK_BYTES - destination.bytes.len() {
                    self.found = true;
                    return;
                }
                destination.bytes.extend_from_slice(&bytes[..end]);
                let Some(newline) = newline else {
                    return;
                };
                self.finish_destination_line();
                self.after_cr = bytes[newline] == b'\r';
                bytes = &bytes[newline + 1..];
                continue;
            }
            if matches!(self.line, ReferenceLine::Content)
                && matches!(self.label, ReferenceLabel::None)
            {
                let Some(newline) = memchr2(b'\r', b'\n', bytes) else {
                    return;
                };
                bytes = &bytes[newline + 1..];
                self.line = ReferenceLine::ContainerPrefix;
                continue;
            }
            let byte = bytes[0];
            bytes = &bytes[1..];
            if byte == b':' && matches!(self.label, ReferenceLabel::Closed) {
                if !check_destination {
                    self.found = true;
                    return;
                }
                self.label = ReferenceLabel::None;
                self.destination = Some(ReferenceDestination::default());
                continue;
            }
            self.label = match (&self.label, byte) {
                (ReferenceLabel::Escaped, _) => ReferenceLabel::Open,
                (_, b'[') if matches!(self.line, ReferenceLine::ContainerPrefix) => {
                    ReferenceLabel::Open
                }
                (ReferenceLabel::Open, b'[') => ReferenceLabel::None,
                (ReferenceLabel::Open, b'\\') => ReferenceLabel::Escaped,
                (ReferenceLabel::Open, b']') => ReferenceLabel::Closed,
                (ReferenceLabel::Open, _) => ReferenceLabel::Open,
                _ => ReferenceLabel::None,
            };
            // A definition starts at a block's content margin. List markers,
            // quote markers and indentation can precede it on the same line.
            match byte {
                b'\n' | b'\r' => self.line = ReferenceLine::ContainerPrefix,
                b' '
                | b'\t'
                | b'>'
                | b'-'
                | b'+'
                | b'*'
                | b'.'
                | b')'
                | b'0'..=b'9'
                | 0xef
                | 0xbb
                | 0xbf => {}
                _ => self.line = ReferenceLine::Content,
            }
        }
    }

    fn finish_destination_line(&mut self) {
        let mut destination = self
            .destination
            .take()
            .expect("destination is being scanned");
        self.line = ReferenceLine::ContainerPrefix;
        if !destination.continuation
            && destination
                .bytes
                .iter()
                .all(|&b| matches!(b, b' ' | b'\t' | 0x0b | 0x0c))
        {
            destination.bytes.clear();
            destination.continuation = true;
            self.destination = Some(destination);
            return;
        }
        self.found =
            std::str::from_utf8(&destination.bytes).map_or(true, possible_reference_destination);
        if !self.found && destination.continuation {
            // A line that fails as a continuation can start its own definition.
            self.observe(&destination.bytes);
            self.observe(b"\n");
        }
    }

    fn finish(&mut self) {
        if !self.found && self.destination.is_some() {
            self.finish_destination_line();
        }
    }
}

pub(super) fn has_reference_label(section: &str) -> bool {
    let bytes = section.as_bytes();
    if memchr::memmem::find(bytes, b"]:").is_none() {
        return false;
    }
    let mut markers = ReferenceMarkers::default();
    markers.scan(bytes, false);
    markers.found
}

struct Replay {
    source: RecordSource,
    at: usize,
}

impl Read for Replay {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = buffer.len().min(self.source.len() - self.at);
        self.source.read_into(self.at, &mut buffer[..count])?;
        profile::record(Stage::ReplayRead, count);
        let count = match simdutf8::compat::from_utf8(&buffer[..count]) {
            Err(error) if error.error_len().is_none() && error.valid_up_to() != 0 => {
                error.valid_up_to()
            }
            _ => count,
        };
        self.at += count;
        Ok(count)
    }
}

fn inspect_remainder(
    reader: &mut impl Read,
    buffer: &mut [u8],
    store: Option<&mut SourceStore>,
    (prefix, offset): (&[u8], usize),
    markers: &mut ReferenceMarkers,
    window: &Window<'_>,
) -> io::Result<(Replay, Option<String>)> {
    let mut temporary = SourceStore::default();
    let (store, start) = match store {
        Some(store) => (store, offset),
        None => (&mut temporary, 0),
    };
    let mut spool = ReplaySpool {
        reader,
        store,
        end: start,
        complete: false,
        cancelled: window.cancelled,
    };
    while !markers.found {
        let count = spool.read(buffer)?;
        if count == 0 {
            markers.finish();
            break;
        }
        markers.observe(&buffer[..count]);
    }
    let labels = if markers.found {
        let saved = Replay {
            source: spool.store.range(start..spool.end),
            at: 0,
        };
        let labels = super::references::collect(
            prefix.chain(saved).chain(&mut spool),
            window.limit,
            window.parser_space,
            window.auto,
            window.cancelled,
        )?;
        // Finish checking the decoder even if a reference region exceeded its workspace.
        if labels.is_none() {
            while spool.read(buffer)? != 0 {}
        }
        labels
    } else {
        Some(String::new())
    };
    Ok((
        Replay {
            source: spool.store.range(start..spool.end),
            at: 0,
        },
        labels,
    ))
}

struct ReplaySpool<'a, R> {
    reader: &'a mut R,
    store: &'a mut SourceStore,
    end: usize,
    complete: bool,
    cancelled: Option<&'a AtomicBool>,
}

impl<R: Read> Read for ReplaySpool<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.complete || buffer.is_empty() {
            return Ok(0);
        }
        let count = loop {
            check_cancelled(self.cancelled)?;
            match self.reader.read(buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => break result?,
            }
        };
        let nul = memchr(0, &buffer[..count]);
        profile::record(Stage::Decode, count);
        self.complete = count == 0 || nul.is_some();
        let count = nul.map_or(count, |at| at + 1);
        self.store.append(&buffer[..count])?;
        profile::record(Stage::ReplayWrite, count);
        self.end += count;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_marker_survives_a_chunk_split() {
        for definition in [
            "[entry]: /destination\n",
            "  > 1. [한글]:\n  >    /destination\n",
            "[a \\] label\ncontinued]: /destination\n",
            "[entry]: <a b> \"다음 줄에서 닫히는\r\n제목\"\r\n",
            "[목적지 없음]:\r\n[entry]: /destination\r\n",
            "[entry]:\u{b}\u{c}\n/destination\n",
        ] {
            for split in 0..=definition.len() {
                let (head, tail) = definition.as_bytes().split_at(split);
                let mut scanner = ReferenceMarkers::default();
                scanner.observe(head);
                scanner.observe(tail);
                assert!(scanner.found, "{definition:?} split at byte {split}");
            }
        }
    }

    #[test]
    fn inline_brackets_are_not_reference_markers() {
        let source = concat!(
            "* [[영어]]: 표기\n본문 [안내]: 설명\n[[다른 표기]]: 설명\n",
            "* [외부 자료]: 목적지를 소개하는 문장\n",
            "[안내]: <small>이어서 설명</small>\r\n",
            "[각주]:\n\n마지막 문장\n",
        );
        for split in 0..=source.len() {
            let (head, tail) = source.as_bytes().split_at(split);
            let mut scanner = ReferenceMarkers::default();
            scanner.observe(head);
            scanner.observe(tail);
            assert!(!scanner.found, "split at byte {split}");
        }
    }

    #[test]
    fn label_screen_keeps_reference_definitions_accepted_by_markdown() {
        for candidate in [
            "[entry]: /destination\n",
            "  > 1. [한글]:\n  >    /destination\n",
            "[a \\] label\ncontinued]: /destination\n",
            "- > [a\r\n  > b]: <a b> \"다음 줄에서 닫히는\r\n  > 제목\"\r\n",
            "[a]: /first\n[a]: /second\n",
            "[첫   레이블]:\r/path\r",
        ] {
            let mut labels = String::new();
            assert!(collect_reference_labels(
                candidate,
                false,
                32 * 1024,
                &mut labels,
                |_| true
            ));
            assert!(!labels.is_empty(), "{candidate:?}");
            assert!(has_reference_label(candidate), "{candidate:?}");
        }
        assert!(!has_reference_label("본문 [표제]: /path\n[[중첩]]: /path"));
    }

    #[test]
    fn settled_lines_reuse_the_decoded_window() {
        let input = "첫 줄.\n둘째 줄.\n셋째 줄.\n";
        let mut offset = 0;
        let mut shared_window = false;
        let tail = search(
            &mut DecodedReader::new(
                input.as_bytes(),
                crate::input::InputEncoding::Utf8,
                &std::cell::Cell::new(None),
            ),
            Window {
                limit: 256,
                incremental: true,
                intra_line: true,
                probe_bytes: 1,
                markdown_replay: false,
                auto: false,
                parser_space: 256,
                cancelled: None,
            },
            None,
            |prefix, _, start, _, _| {
                assert_eq!(start, offset);
                if prefix.range.start != 0 {
                    assert!(prefix.validated.get().is_some());
                    shared_window = true;
                }
                let text = prefix.text().expect("valid decoded input");
                assert_eq!(text, &input[offset..offset + text.len()]);
                let Some(line_end) = text.find('\n') else {
                    return PrefixAction::Keep;
                };
                offset += line_end + 1;
                PrefixAction::Discard(line_end + 1)
            },
        )
        .unwrap();
        assert!(shared_window);
        assert_eq!(tail.offset, input.len());
        assert!(tail.bytes.is_empty());
    }

    #[test]
    fn exhausted_window_checks_progress_before_admitting_another_byte() {
        let limit = SOURCE_CHUNK_BYTES + 7;
        let input = vec![b'a'; limit * 3];
        let mut reader = io::Cursor::new(&input);
        let window = || Window {
            limit,
            incremental: true,
            intra_line: true,
            probe_bytes: limit,
            markdown_replay: false,
            auto: false,
            parser_space: limit,
            cancelled: None,
        };
        let failure = search(
            &mut DecodedReader::new(
                &mut reader,
                crate::input::InputEncoding::Utf8,
                &std::cell::Cell::new(None),
            ),
            window(),
            None,
            |bytes, _, offset, _, _| {
                assert_eq!((bytes.bytes().len(), offset), (limit, 0));
                PrefixAction::Keep
            },
        )
        .err()
        .expect("unsettled input beyond the workspace fails");
        assert!(failure.to_string().contains("no settled boundary"));
        assert!(
            (limit as u64 + 1..=(limit + SOURCE_CHUNK_BYTES + 1) as u64)
                .contains(&reader.position())
        );

        reader.set_position(0);
        let mut settled = 0;
        let tail = search(
            &mut DecodedReader::new(
                &mut reader,
                crate::input::InputEncoding::Utf8,
                &std::cell::Cell::new(None),
            ),
            window(),
            None,
            |bytes, _, offset, _, _| {
                assert_eq!((bytes.bytes().len(), offset), (limit, settled));
                let consumed = bytes.bytes().len() - 1;
                settled += consumed;
                PrefixAction::Discard(consumed)
            },
        )
        .unwrap();
        assert_eq!(tail.offset, settled);
        assert_eq!(settled + tail.bytes.len(), input.len());
        assert!(tail.bytes.capacity() <= limit);
    }
}
