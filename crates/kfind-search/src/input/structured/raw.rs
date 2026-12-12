use kfind_matcher::structured::{
    InputFormat, InputView, ProjectedMatch, RawPrefixProgress, SearchEnumeration, SearchProgram,
};
use kfind_matcher::{SearchDiagnostics, SearchStatus};
use kfind_query::RoutedMatch;

use super::{BatchPosition, Capture, FileSearchResult, InputOptions, OpenLine, PrefixAction};

pub(super) fn capture_hidden_prefix(
    matcher: &SearchProgram,
    source: &str,
    at: usize,
    records: Capture<'_>,
) -> PrefixAction {
    let advanced = matcher.is_advanced();
    let bounds = if advanced {
        matcher.advanced_raw_frontier(source, at)
    } else {
        matcher.standard_raw_frontier(source.as_bytes(), at)
    };
    let Some(bounds) = bounds else {
        return PrefixAction::Keep;
    };
    let Capture {
        state,
        options,
        store,
        emit,
        result,
    } = records;
    let offset = state.position.bytes;
    let batch = Capture {
        state: &mut *state,
        options,
        store,
        emit: &mut *emit,
        result: &mut *result,
    };
    let starts = at..bounds.end;
    let (finished, next) = if advanced {
        capture_advanced_prefix(matcher, source, InputFormat::Raw.into(), starts, batch)
    } else {
        capture(matcher, source.as_bytes(), starts, true, batch)
    };
    if !finished {
        return PrefixAction::Stop;
    }
    state.position.raw_start = offset + next;
    PrefixAction::Discard(bounds.start)
}

pub(super) fn summarize_hidden_prefix(
    matcher: &SearchProgram,
    source: &str,
    at: usize,
    options: InputOptions,
    position: &mut BatchPosition,
    result: &mut FileSearchResult,
) -> PrefixAction {
    let progress = matcher.raw_prefix_progress(
        source,
        at,
        InputFormat::Raw.into(),
        position.tail_line == OpenLine::Counted,
        options.stop_after_first_match,
    );
    let (matched, bounds) = match progress {
        Some(RawPrefixProgress::Advance {
            discard,
            next_start,
            matched,
            verification,
        }) => {
            position.pending_verification = position.pending_verification.max(verification);
            (matched, Some(discard..next_start))
        }
        Some(RawPrefixProgress::Match) => {
            (true, matcher.standard_raw_frontier(source.as_bytes(), at))
        }
        _ => return PrefixAction::Keep,
    };
    if matched && position.tail_line == OpenLine::Unmatched {
        result.matching_lines += 1;
        position.tail_line = OpenLine::Counted;
        if options.stop_after_first_match {
            result.progress.enumeration = SearchEnumeration::Limited;
            return PrefixAction::Stop;
        }
    }
    if let Some(bounds) = bounds {
        position.raw_start = position.bytes + bounds.end;
        PrefixAction::Discard(bounds.start)
    } else {
        PrefixAction::Keep
    }
}

pub(super) fn summarize_bytes(
    matcher: &SearchProgram,
    bytes: &[u8],
    position: &mut BatchPosition,
    options: InputOptions,
    result: &mut FileSearchResult,
) -> bool {
    let diagnostics = SearchDiagnostics::default();
    let at = position.raw_start.saturating_sub(position.bytes);
    let mut stop = false;
    for (index, line) in bytes.split_inclusive(|&byte| byte == b'\n').enumerate() {
        let start = if index == 0 { at } else { 0 };
        if (index > 0 || position.tail_line == OpenLine::Unmatched)
            && matcher
                .standard()
                .find_span_at_with_diagnostics(line, start, &diagnostics)
                .is_some()
        {
            result.matching_lines += 1;
            if options.stop_after_first_match {
                result.progress.enumeration = SearchEnumeration::Limited;
                stop = true;
                break;
            }
        }
    }
    position.tail_line = OpenLine::Unmatched;
    result
        .progress
        .observe_verification(matcher.initial_status(), &diagnostics);
    stop
}

pub(super) fn capture_advanced_prefix(
    matcher: &SearchProgram,
    bytes: &str,
    format: InputView,
    starts: Range<usize>,
    capture: Capture<'_>,
) -> (bool, usize) {
    capture_advanced_window(
        matcher,
        bytes,
        bytes.as_bytes(),
        format,
        starts,
        true,
        capture,
    )
}

pub(super) fn capture_advanced_window(
    matcher: &SearchProgram,
    source: &str,
    display: &[u8],
    format: InputView,
    starts: Range<usize>,
    more: bool,
    capture: Capture<'_>,
) -> (bool, usize) {
    let offset = capture.state.position.bytes;
    let frontier = offset + starts.end;
    let lower = offset + starts.start;
    let diagnostics = SearchDiagnostics::with_verification_starts(lower..frontier);
    let details = capture.options.capture_details;
    let plan = matcher.standard().plan();
    let consumes_phrase = plan.atoms.len() > 1 || plan.graph.is_some();
    let format = format.at(offset).with_raw_match_start(lower);
    let mut next = frontier;
    let finished = capture.matches(display, more, &diagnostics, |records| {
        let mut consumer_open = true;
        let mut visit = |matched: ProjectedMatch| {
            if matched.routed.matched.span.start >= frontier {
                return false;
            }
            if consumes_phrase {
                next = next.max(matched.routed.matched.span.end);
            }
            consumer_open = records.push(matched);
            consumer_open
        };
        let (_, status) = if details {
            matcher.visit_source_matches(source, format, &diagnostics, true, &mut visit)
        } else {
            matcher.visit_matches(source, format, &diagnostics, &mut visit)
        };
        (consumer_open, status)
    });
    (finished, next - offset)
}

pub(super) fn capture(
    matcher: &SearchProgram,
    bytes: &[u8],
    starts: Range<usize>,
    more: bool,
    capture: Capture<'_>,
) -> (bool, usize) {
    let mut position = 0;
    let lines = bytes.split_inclusive(|&byte| byte == b'\n').map(|line| {
        let start = position;
        position += line.len();
        (start, line.strip_suffix(b"\n").unwrap_or(line))
    });
    capture_standard_windows(matcher, bytes, lines, starts, more, capture)
}

pub(super) fn capture_standard_windows<'a>(
    matcher: &SearchProgram,
    display: &[u8],
    windows: impl IntoIterator<Item = (usize, &'a [u8])>,
    starts: Range<usize>,
    more: bool,
    capture: Capture<'_>,
) -> (bool, usize) {
    let at = starts.start;
    let frontier = starts.end;
    let offset = capture.state.position.bytes;
    let options = capture.options;
    let diagnostics = if frontier < display.len() {
        SearchDiagnostics::with_verification_starts(starts)
    } else {
        SearchDiagnostics::default()
    };
    let mut next = frontier;
    let finished = capture.matches(display, more, &diagnostics, |records| {
        for (position, line_text) in windows {
            if position >= frontier {
                break;
            }
            let relative_start = at.saturating_sub(position);
            let mut settled = true;
            matcher.standard().visit_raw_matches_from(
                line_text,
                relative_start,
                &diagnostics,
                options.capture_details,
                |matched, mut route, alternatives| {
                    if position + matched.span.start >= frontier {
                        return false;
                    }
                    next = next.max(position + matched.span.end);
                    if matcher.standard().plan().graph.is_none() {
                        route.clear();
                    }
                    let base = offset + position;
                    let routed = shifted(
                        RoutedMatch {
                            matched,
                            query_atom_indices: route,
                        },
                        base,
                    );
                    settled = records.push(ProjectedMatch {
                        routed,
                        fragments: Vec::new(),
                        atoms: Vec::new(),
                        recovered: false,
                        recoveries: Vec::new(),
                        precision: Vec::new(),
                        alternatives: alternatives
                            .into_iter()
                            .map(|route| shifted(route, base).into())
                            .collect(),
                    });
                    settled
                },
            );
            if !settled {
                return (false, SearchStatus::Complete);
            }
        }
        (true, SearchStatus::Complete)
    });
    (finished, next)
}

pub(super) fn summarize_context(
    matcher: &SearchProgram,
    source: &[u8],
    starts: Range<usize>,
    settled_line: bool,
    position: &mut BatchPosition,
    options: InputOptions,
    result: &mut FileSearchResult,
) -> Result<(bool, usize), super::InputSearchError> {
    let offset = position.bytes;
    let mut next = starts.end;
    let mut counted_until = if position.tail_line == OpenLine::Counted {
        physical_line_end(source, starts.start)
    } else {
        0
    };
    let diagnostics =
        SearchDiagnostics::with_verification_starts(offset + starts.start..offset + starts.end);
    let mut stop = false;
    let single_open_line = memchr::memchr(b'\n', source).is_none() && !matcher.is_advanced();
    let mut observe = |matched: Range<usize>| {
        let start = matched.start - offset;
        if start >= starts.end {
            return false;
        }
        next = next.max(matched.end - offset);
        if start >= counted_until {
            result.matching_lines += 1;
            counted_until = physical_line_end(source, start);
        }
        stop = options.stop_after_first_match;
        !stop && !single_open_line
    };
    let status = if matcher.is_advanced() {
        let text = std::str::from_utf8(source)
            .map_err(|error| super::InputSearchError::Encoding(error.to_string()))?;
        let view = InputView::from(InputFormat::Raw)
            .at(offset)
            .with_raw_match_start(offset + starts.start);
        matcher.visit_spans(text, view, &diagnostics, observe).1
    } else {
        matcher.visit_standard_raw_spans_from(source, starts.start, &diagnostics, |span| {
            observe(offset + span.start..offset + span.end)
        });
        SearchStatus::Complete
    };
    position.tail_line = if counted_until > starts.end {
        OpenLine::Counted
    } else {
        OpenLine::Unmatched
    };
    let status = if diagnostics.structural_verification_incomplete() {
        status.max(SearchStatus::Partial)
    } else {
        status
    };
    if settled_line || stop {
        let status = status.max(std::mem::take(&mut position.pending_verification));
        result.progress.observe_verification(status, &diagnostics);
    } else {
        position.pending_verification = position.pending_verification.max(status);
    }
    if stop {
        result.progress.enumeration = SearchEnumeration::Limited;
    }
    Ok((!stop, next))
}

fn physical_line_end(source: &[u8], at: usize) -> usize {
    memchr::memchr(b'\n', &source[at..]).map_or(source.len() + 1, |end| at + end + 1)
}

pub(super) fn shifted(mut route: RoutedMatch, offset: usize) -> RoutedMatch {
    route.matched.span.start += offset;
    route.matched.span.end += offset;
    for atom in &mut route.matched.atoms {
        atom.core.start += offset;
        atom.core.end += offset;
        atom.token.start += offset;
        atom.token.end += offset;
    }
    route
}
use std::ops::Range;
