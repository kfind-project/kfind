use std::cell::Cell;
use std::io::Read;

use kfind_matcher::structured::{InputView, ProjectedMatch, SearchEnumeration, SearchProgram};
use kfind_matcher::structured_profile::{self as profile, Stage};
use kfind_matcher::{SearchDiagnostics, SearchStatus};
use kfind_query::{CandidateConsumption, CandidateDecision, CoreMapping, RoutedMatch};
use memchr::{memchr_iter, memmem};

use crate::input::source::SOURCE_CHUNK_BYTES;

use super::{
    BatchState, Capture, FileSearchResult, InputOptions, InputSearchError, PrefixAction,
    SearchRecord, SourceStore, decoder, raw,
};

pub(in crate::input) fn literal_needle<'a>(
    matcher: &'a SearchProgram,
    view: InputView<'_>,
    existence_only: bool,
) -> Option<&'a [u8]> {
    let plan = matcher.standard().plan();
    if matcher.is_advanced() || plan.graph.is_some() || !view.uses_raw_source(plan.explicit_literal)
    {
        return None;
    }
    let [atom] = plan.atoms.as_slice() else {
        return None;
    };
    let [program] = atom.programs.as_slice() else {
        return None;
    };
    let CandidateDecision::Boundary(boundary) = &program.decision else {
        return None;
    };
    ((existence_only || program.anchor.contains(&b'\n'))
        && program.core_mapping == CoreMapping::WholeAnchor
        && program.consumption == CandidateConsumption::Anchor
        && !boundary.require_left
        && !boundary.require_right
        && !boundary.one_scalar_anchor)
        .then_some(&program.anchor)
}

pub(super) fn search(
    matcher: &SearchProgram,
    needle: &[u8],
    reader: &mut crate::input::encoding::DecodedReader<'_, impl Read>,
    options: InputOptions,
    decoder_bytes: usize,
    mut emit: impl FnMut(SearchRecord) -> bool,
    mut result: FileSearchResult,
) -> Result<FileSearchResult, InputSearchError> {
    let finder = memmem::Finder::new(needle);
    let multiline = needle.contains(&b'\n');
    if options.stop_after_first_match
        && !options.capture_records
        && !multiline
        && needle.len() <= SOURCE_CHUNK_BYTES
        && decoder_bytes >= 2 * SOURCE_CHUNK_BYTES
    {
        return exists(reader, &finder, result);
    }
    let mut state = BatchState::default();
    let mut previous_match_line = None;
    let mut store = options.capture_records.then(SourceStore::default);
    let diagnostics = SearchDiagnostics::default();
    let stopped = Cell::new(false);
    let mut process = |source: &[u8], offset, more, mut store: Option<&mut SourceStore>| {
        state.position.bytes = offset;
        let mut consumed = if more {
            source.len().saturating_sub(needle.len() - 1)
        } else {
            source.len()
        };
        let mut scan_from = 0;
        let mut line = state.position.lines;
        for start in finder.find_iter(source) {
            if start >= consumed {
                break;
            }
            let end = start + needle.len();
            consumed = consumed.max(end);
            if options.capture_records {
                continue;
            }
            if options.stop_after_first_match {
                result.matching_lines = 1;
                result.progress.enumeration = SearchEnumeration::Limited;
                stopped.set(true);
                return PrefixAction::Stop;
            }
            line += memchr_iter(b'\n', &source[scan_from..start]).count();
            if previous_match_line.is_none_or(|previous: usize| line > previous + 1) {
                result.matching_lines += 1;
            }
            let end_line = line + memchr_iter(b'\n', &source[start..end - 1]).count();
            previous_match_line = Some(end_line);
            line = end_line + usize::from(source[end - 1] == b'\n');
            scan_from = end;
        }
        let batch = &source[..consumed];
        if options.capture_records {
            let capture = Capture {
                options,
                state: &mut state,
                store: store
                    .as_deref()
                    .expect("record capture retains decoded source"),
                emit: &mut emit,
                result: &mut result,
            };
            if !capture.matches_grouped(batch, more, true, &diagnostics, |records| {
                let finished = matcher.standard().visit_raw_matches_from(
                    batch,
                    0,
                    &diagnostics,
                    false,
                    |matched, _, _| {
                        let routed = raw::shifted(
                            RoutedMatch {
                                matched,
                                query_atom_indices: Vec::new(),
                            },
                            offset,
                        );
                        records.push(ProjectedMatch {
                            routed,
                            fragments: Vec::new(),
                            atoms: Vec::new(),
                            recovered: false,
                            recoveries: Vec::new(),
                            precision: Vec::new(),
                            alternatives: Vec::new(),
                        })
                    },
                );
                (finished, SearchStatus::Complete)
            }) {
                stopped.set(true);
                return PrefixAction::Stop;
            }
            if let Err(error) = state.advance_capture(batch, store.as_deref_mut()) {
                return PrefixAction::Error(error.into());
            }
        } else if !options.stop_after_first_match {
            state.position.lines = line + memchr_iter(b'\n', &source[scan_from..consumed]).count();
        }
        if consumed == 0 {
            PrefixAction::Keep
        } else {
            PrefixAction::Discard(consumed)
        }
    };
    let tail = decoder::search(
        reader,
        decoder::Window {
            limit: decoder_bytes,
            incremental: true,
            intra_line: true,
            probe_bytes: if options.stop_after_first_match && multiline {
                needle.len()
            } else {
                SOURCE_CHUNK_BYTES
            },
            markdown_replay: false,
            auto: false,
            parser_space: 0,
            cancelled: None,
        },
        store.as_mut(),
        |prefix, line_end, offset, store, _| {
            let bytes = prefix.bytes();
            if !multiline && line_end != 0 {
                process(&bytes[..line_end], offset, false, store)
            } else {
                process(bytes, offset, true, store)
            }
        },
    )?;
    if !stopped.get() {
        let initial_binary = multiline
            && tail
                .binary_offset
                .is_some_and(|offset| offset < SOURCE_CHUNK_BYTES as u64);
        if !initial_binary
            && let PrefixAction::Error(error) =
                process(&tail.bytes, tail.offset, false, store.as_mut())
        {
            return Err(error);
        }
        if let Some(offset) = tail.binary_offset {
            result.binary_byte_offset = Some(offset);
            if multiline || !stopped.get() {
                result.progress.enumeration = SearchEnumeration::Stopped;
            }
        }
    }
    state.check_record_workspace()?;
    Ok(result)
}

// Keep the same decode and binary checkpoints as the line-oriented visitor.
// The pending suffix is shorter than a chunk, so reads fit without growing.
fn exists(
    reader: &mut impl Read,
    finder: &memmem::Finder<'_>,
    mut result: FileSearchResult,
) -> Result<FileSearchResult, InputSearchError> {
    let mut buf = [0; 2 * SOURCE_CHUNK_BYTES];
    let mut used = 0;
    let mut offset = 0;
    let mut last_line = 0;
    loop {
        let len = match reader.read(&mut buf[used..used + SOURCE_CHUNK_BYTES]) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            read => read?,
        };
        profile::record(Stage::Decode, len);
        let added = &buf[used..used + len];
        let nul = memchr::memchr(0, added);
        let added = &added[..nul.unwrap_or(len)];
        if let Some(end) = memchr::memrchr(b'\n', added) {
            last_line = used + end + 1;
        }
        used += added.len();
        if nul.is_some() {
            result.binary_byte_offset = Some(offset + used as u64);
            if finder.find(&buf[..last_line]).is_some() {
                result.matching_lines = 1;
                result.progress.enumeration = SearchEnumeration::Limited;
            } else {
                result.progress.enumeration = SearchEnumeration::Stopped;
            }
            return Ok(result);
        }
        while used >= SOURCE_CHUNK_BYTES || len == 0 {
            let end = if last_line == 0 { used } else { last_line };
            if finder.find(&buf[..end]).is_some()
                || len == 0 && finder.find(&buf[end..used]).is_some()
            {
                result.matching_lines = 1;
                result.progress.enumeration = SearchEnumeration::Limited;
                return Ok(result);
            }
            if len == 0 {
                return Ok(result);
            }
            let discard = if last_line == 0 {
                used - (finder.needle().len() - 1)
            } else {
                last_line
            };
            buf.copy_within(discard..used, 0);
            used -= discard;
            last_line = 0;
            offset += discard as u64;
        }
    }
}
