use kfind_matcher::structured::{
    InputView, OwnedReferenceCatalog, ReferenceScan, RootPresentation, SearchProgram,
    collect_reference_labels, reference_root_block,
};

const PARSER_SPACE: usize = 16 * 1024 * 1024;

/// A protocol error leaves the active phase unchanged. Resource and position
/// errors stop enumeration and close the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SessionError {
    Closed,
    ScanNotRequested,
    ScanPending,
    ReferenceWindow,
    ReferenceParser,
    InputWindow,
    PositionOverflow,
}

impl SessionError {
    fn message(self) -> &'static str {
        match self {
            Self::Closed => "search session is closed",
            Self::ScanNotRequested => "reference scan was not requested",
            Self::ScanPending => "finish reference scan before replay",
            Self::ReferenceWindow => "reference input window exceeds workspace",
            Self::ReferenceParser => "reference parser exceeds workspace",
            Self::InputWindow => "search input window exceeds workspace",
            Self::PositionOverflow => "UTF-8 position overflow",
        }
    }
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for SessionError {}

enum Phase {
    Reading(String),
    Collecting(String, ReferenceScan),
    Replaying(Option<OwnedReferenceCatalog>),
    Closed,
}

use crate::{
    ProjectedMatch, SearchDiagnostics, SearchEnumeration, SearchMatcher, SearchProgress,
    SourceOptions,
};

/// A single decoded input. Match ranges are relative to the callback window.
pub struct SearchSession {
    program: SearchProgram,
    view: InputView<'static>,
    details: bool,
    remaining: Option<usize>,
    progress: SearchProgress,
    source: String,
    workspace: usize,
    offset: u64,
    discard: usize,
    at: usize,
    probe: usize,
    auto: bool,
    phase: Phase,
    presentation: RootPresentation,
}

impl SearchMatcher {
    /// Starts a session with a caller-supplied UTF-8 input window budget.
    /// Feed at most workspace minus pending_bytes() bytes per push or scan.
    /// Parser, reference index, verification and caller output are separate.
    #[must_use]
    pub fn session(&self, options: SourceOptions<'_>, workspace: usize) -> SearchSession {
        SearchSession {
            program: self.program.clone(),
            view: options.scope.for_extension(options.extension),
            details: options.details,
            remaining: options.limit,
            progress: SearchProgress::new(
                SearchEnumeration::Complete,
                self.program.initial_status(),
                self.program.precision_profile(),
            ),
            source: String::new(),
            workspace,
            offset: 0,
            discard: 0,
            at: 0,
            probe: 0,
            auto: options.scope == crate::InputScope::Auto,
            phase: Phase::Reading(String::new()),
            presentation: RootPresentation::new(options.scope == crate::InputScope::Text),
        }
    }
}

impl SearchSession {
    /// Moves the unresolved prefix to a caller-owned replay store when
    /// document-wide reference resolution blocks incremental presentation.
    pub fn take_replay_prefix(&mut self) -> Option<String> {
        if !self.view.has_root_markdown()
            || self.pending_bytes() < self.workspace.div_ceil(2).clamp(1, PARSER_SPACE)
            || self
                .view
                .uses_raw_source(self.program.standard().plan().explicit_literal)
        {
            return None;
        }
        let Phase::Reading(labels) = &mut self.phase else {
            return None;
        };
        self.source.drain(..self.discard);
        self.discard = 0;
        self.probe = 0;
        self.phase = Phase::Collecting(std::mem::take(labels), ReferenceScan::default());
        Some(std::mem::take(&mut self.source))
    }

    /// Scan the saved prefix and remaining input in order. After EOF, replay
    /// exactly these same decoded scalars through push.
    pub fn scan_references(&mut self, chunk: &str, eof: bool) -> Result<(), &'static str> {
        self.try_scan_references(chunk, eof)
            .map_err(SessionError::message)
    }

    /// Like `scan_references`, with typed protocol and resource errors.
    pub fn try_scan_references(&mut self, chunk: &str, eof: bool) -> Result<(), SessionError> {
        if matches!(self.phase, Phase::Closed) {
            return Err(SessionError::Closed);
        }
        let Phase::Collecting(labels, scan) = &mut self.phase else {
            return Err(SessionError::ScanNotRequested);
        };
        if chunk.len() > self.workspace - self.source.len() {
            self.stop();
            return Err(SessionError::ReferenceWindow);
        }
        self.source.push_str(chunk);
        if !eof && self.source.len() < self.probe {
            return Ok(());
        }
        let Some(consumed) =
            scan.consume(&self.source, eof, self.auto, PARSER_SPACE, labels, |s| {
                s.contains("]:")
            })
        else {
            self.stop();
            return Err(SessionError::ReferenceParser);
        };
        self.source.drain(..consumed);
        if eof {
            self.phase = Phase::Replaying(
                (!labels.is_empty()).then(|| OwnedReferenceCatalog::new(std::mem::take(labels))),
            );
            self.probe = 0;
        } else {
            self.probe = self.source.len().saturating_mul(2).min(self.workspace);
        }
        Ok(())
    }

    #[must_use]
    pub fn progress(&self) -> SearchProgress {
        self.progress
    }

    #[must_use]
    pub fn pending_bytes(&self) -> usize {
        self.source.len() - self.discard
    }

    fn stop(&mut self) {
        self.phase = Phase::Closed;
        self.progress.enumeration = SearchEnumeration::Stopped;
    }

    /// Feeds complete Unicode scalars. The callback receives the absolute byte
    /// base, the verification window and a window-relative match. Returning
    /// false cancels enumeration. The returned prefix leaves the next window.
    pub fn push(
        &mut self,
        chunk: &str,
        eof: bool,
        mut emit: impl FnMut(u64, &str, ProjectedMatch) -> bool,
    ) -> Result<&str, &'static str> {
        self.push_with_prefix(chunk, eof, |base, _, window, hit| emit(base, window, hit))
    }

    /// Also supplies the prefix processed earlier in this call for hosts
    /// tracking positions in a different character encoding.
    #[doc(hidden)]
    pub fn push_with_prefix(
        &mut self,
        chunk: &str,
        eof: bool,
        emit: impl FnMut(u64, &str, &str, ProjectedMatch) -> bool,
    ) -> Result<&str, &'static str> {
        self.feed(chunk, eof, emit).map_err(SessionError::message)
    }

    /// Like `push`, with typed protocol, resource and position errors.
    pub fn try_push(
        &mut self,
        chunk: &str,
        eof: bool,
        mut emit: impl FnMut(u64, &str, ProjectedMatch) -> bool,
    ) -> Result<&str, SessionError> {
        self.feed(chunk, eof, |base, _, window, hit| emit(base, window, hit))
    }

    fn feed(
        &mut self,
        chunk: &str,
        eof: bool,
        mut emit: impl FnMut(u64, &str, &str, ProjectedMatch) -> bool,
    ) -> Result<&str, SessionError> {
        if matches!(self.phase, Phase::Closed) {
            return Err(SessionError::Closed);
        }
        if matches!(self.phase, Phase::Collecting(..)) {
            return Err(SessionError::ScanPending);
        }
        if self.remaining == Some(0) {
            self.progress.enumeration = SearchEnumeration::Limited;
            self.phase = Phase::Closed;
            return Ok("");
        }
        if chunk.len() > self.workspace - self.pending_bytes() {
            self.stop();
            return Err(SessionError::InputWindow);
        }
        if self
            .offset
            .checked_add((self.pending_bytes() + chunk.len()) as u64)
            .is_none()
        {
            self.stop();
            return Err(SessionError::PositionOverflow);
        }
        self.source.drain(..self.discard);
        self.discard = 0;
        self.source.push_str(chunk);
        let raw = self
            .view
            .uses_raw_source(self.program.standard().plan().explicit_literal);
        if !eof && self.source.len() < self.probe && !(raw && chunk.contains('\n')) {
            return Ok("");
        }
        let replay = matches!(self.phase, Phase::Replaying(_));
        let final_catalog;
        let (view, mut previous) = match &mut self.phase {
            Phase::Replaying(None) => (self.view.without_reference_definitions(), None),
            Phase::Replaying(Some(catalog)) => (self.view.with_reference_catalog(catalog), None),
            Phase::Reading(labels) if eof && !labels.is_empty() => {
                final_catalog = OwnedReferenceCatalog::new(std::mem::take(labels));
                (self.view.with_reference_catalog(&final_catalog), None)
            }
            Phase::Reading(labels) => (self.view, Some(labels)),
            Phase::Closed | Phase::Collecting(..) => unreachable!(),
        };
        loop {
            let (prefix, source) = self.source.split_at(self.discard);
            let len = source.len();
            let lines = if raw || eof {
                source
            } else {
                source.rfind('\n').map_or("", |i| &source[..=i])
            };
            let block = if replay && !lines.is_empty() {
                self.presentation.prefix(lines, view, true, !eof)
            } else {
                None
            };
            let (discard, frontier, end, view) = if let Some((end, block_view)) = block {
                if block_view.is_none() && !self.auto {
                    self.offset += end as u64;
                    self.discard += end;
                    self.probe = 0;
                    if end == 0 || end == len {
                        break;
                    }
                    continue;
                }
                (
                    end,
                    end,
                    end,
                    block_view.unwrap_or_else(|| crate::InputScope::Raw.for_extension("")),
                )
            } else if eof {
                (len, len, len, view)
            } else if raw {
                let Some((discard, frontier, end)) = self.program.raw_window(source, self.at)
                else {
                    // A wrapped ending can settle as soon as the next word arrives.
                    self.probe = if self.program.uses_wrapped_context() && source.contains('\n') {
                        0
                    } else {
                        len.saturating_mul(2).min(self.workspace)
                    };
                    break;
                };
                (discard, frontier, end, self.view)
            } else {
                let Some((end, view)) = self
                    .program
                    .independent_presentation_prefix(lines, view)
                    .or_else(|| {
                        if !replay || self.auto {
                            return None;
                        }
                        let (start, _) = reference_root_block(lines, PARSER_SPACE)?;
                        Some((lines[..start].rfind('\n')? + 1, view))
                    })
                else {
                    self.probe = len.saturating_mul(2).min(self.workspace);
                    break;
                };
                (end, end, end, view)
            };
            let window = &source[..end];
            if !raw
                && !eof
                && self.view.has_root_markdown()
                && let Some(labels) = previous.as_deref_mut()
                && window.contains("]:")
                && !collect_reference_labels(window, self.auto, PARSER_SPACE, labels, |s| {
                    s.contains("]:")
                })
            {
                self.stop();
                return Err(SessionError::ReferenceParser);
            }
            let view = view.with_preceding_line(!raw && self.offset != 0);
            let diagnostics = SearchDiagnostics::with_verification_starts(self.at..frontier);
            let mut next = frontier;
            let consumes = raw && self.program.consumes_raw_span();
            let (_, status) = self.program.visit_source_matches(
                window,
                view.with_raw_match_start(self.at),
                &diagnostics,
                self.details,
                |hit| {
                    let span = &hit.routed.matched.span;
                    if span.start >= frontier {
                        return false;
                    }
                    if consumes {
                        next = next.max(span.end);
                    }
                    if !emit(self.offset, prefix, window, hit) {
                        self.progress.enumeration = SearchEnumeration::Stopped;
                        return false;
                    }
                    if let Some(remaining) = &mut self.remaining {
                        *remaining -= 1;
                        if *remaining == 0 {
                            self.progress.enumeration = SearchEnumeration::Limited;
                            return false;
                        }
                    }
                    true
                },
            );
            self.progress.observe_verification(status, &diagnostics);
            self.at = next - discard;
            self.discard += discard;
            self.offset += discard as u64;
            self.probe = 0;
            if !replay
                || discard == 0
                || discard == len
                || self.progress.enumeration != SearchEnumeration::Complete
            {
                break;
            }
        }
        if eof || self.progress.enumeration != SearchEnumeration::Complete {
            self.phase = Phase::Closed;
        }
        Ok(&self.source[..self.discard])
    }
}

#[cfg(test)]
mod tests {
    use crate::{Engine, InputScope, SearchEnumeration, SearchQueryOptions, SourceOptions};

    #[test]
    fn discarded_definition_resolves_later_label() {
        let matcher = Engine::with_component_resource(crate::tests::component_resource())
            .unwrap()
            .compile("권한", Default::default())
            .unwrap();
        for scope in [InputScope::Text, InputScope::Auto] {
            let options = SourceOptions {
                scope,
                extension: "md",
                details: true,
                ..Default::default()
            };
            let prefix = "[권한]: /documentation\n\n일반적인 문서 내용입니다.\n\n";
            let link = "[표시][권한]";
            let expected = matcher.search(&format!("{prefix}{link}"), options);
            let mut session = matcher.session(options, 131072);
            let mut hits = vec![];
            let mut collect = |base: u64, _: &str, mut hit: crate::ProjectedMatch| {
                let offset = usize::try_from(base).unwrap();
                let shift = |range: &mut std::ops::Range<usize>| {
                    range.start += offset;
                    range.end += offset;
                };
                shift(&mut hit.routed.matched.span);
                for atom in &mut hit.routed.matched.atoms {
                    shift(&mut atom.token);
                    shift(&mut atom.core);
                }
                hits.push(hit);
                true
            };
            let discarded = session.push(prefix, false, &mut collect).unwrap();
            assert!(discarded.contains("[권한]"), "{scope:?} {discarded:?}");
            session.push(link, true, collect).unwrap();
            assert_eq!(hits, expected.matches, "{scope:?}");
        }
    }

    #[test]
    fn mixed_hangul_splits_keep_source_ranges() {
        let matcher = Engine::new()
            .unwrap()
            .compile("v:걷다", Default::default())
            .unwrap();
        let opts = SourceOptions {
            scope: InputScope::Raw,
            details: true,
            ..Default::default()
        };
        let text = "😀 걸었다\r\n걸었다 걸었다";
        let expected = matcher.search(text, opts);
        assert_eq!(expected.matches.len(), 3);
        for split in (0..=text.len()).filter(|&i| text.is_char_boundary(i)) {
            let mut session = matcher.session(opts, 65536);
            let mut hits = Vec::new();
            let mut collect = |base: u64, _: &str, hit: crate::ProjectedMatch| {
                let offset = usize::try_from(base).unwrap();
                let span = hit.routed.matched.span;
                hits.push(span.start + offset..span.end + offset);
                true
            };
            session.push(&text[..split], false, &mut collect).unwrap();
            session.push(&text[split..], true, collect).unwrap();
            assert_eq!(hits, vec![5..23, 25..40, 41..56]);
        }
    }

    #[test]
    fn replay_protocol_and_exhaustion() {
        use super::SessionError;
        let matcher = Engine::new()
            .unwrap()
            .compile("v:걷다", Default::default())
            .unwrap();
        let mut session = matcher.session(
            SourceOptions {
                scope: InputScope::Text,
                ..Default::default()
            },
            128 << 10,
        );
        assert_eq!(
            session.try_scan_references("", false),
            Err(SessionError::ScanNotRequested)
        );
        let unresolved = "[걸][id]었다.\n\n".repeat(4000);
        session
            .try_push(&unresolved, false, |_, _, _| panic!())
            .unwrap();
        assert_eq!(session.take_replay_prefix().unwrap(), unresolved);
        assert_eq!(
            session.try_push("", false, |_, _, _| panic!()),
            Err(SessionError::ScanPending)
        );
        assert_eq!(
            session.try_scan_references(&unresolved.repeat(2), false),
            Err(SessionError::ReferenceWindow)
        );
        assert_eq!(session.progress().enumeration, SearchEnumeration::Stopped);
        assert_eq!(
            session.try_scan_references("", true),
            Err(SessionError::Closed)
        );
    }

    #[test]
    fn long_line_preserves_phrase_starts_and_absolute_byte_positions() {
        let matcher = Engine::with_component_resource(crate::tests::component_resource())
            .unwrap()
            .compile("(n:길|n:산) v:걷다", SearchQueryOptions::default())
            .unwrap();
        let options = SourceOptions {
            scope: InputScope::Raw,
            details: true,
            ..Default::default()
        };
        let source = "😀 길을 걸었다. 산을 걸었다. ".repeat(4000);
        let expected = matcher.search(&source, options);
        assert!(!expected.matches.is_empty());
        let mut session = matcher.session(options, 65536);
        let mut actual = Vec::new();
        let mut start = 0;
        while start < source.len() {
            let end = source.floor_char_boundary((start + 4093).min(source.len()));
            session
                .push(&source[start..end], end == source.len(), |base, _, hit| {
                    let span = hit.routed.matched.span;
                    actual.push((base + span.start as u64)..(base + span.end as u64));
                    true
                })
                .unwrap();
            start = end;
        }
        assert_eq!(session.progress(), expected.progress);
        assert_eq!(actual.len(), expected.matches.len());
        for (range, hit) in actual.into_iter().zip(expected.matches) {
            let span = hit.routed.matched.span;
            assert_eq!(range, span.start as u64..span.end as u64);
        }
    }

    #[test]
    fn cancellation_limit_and_exhaustion_close_the_session() {
        let matcher = Engine::new()
            .unwrap()
            .compile("v:걷다", Default::default())
            .unwrap();
        let mut options = SourceOptions {
            scope: InputScope::Raw,
            ..Default::default()
        };
        for (limit, result) in [
            (None, SearchEnumeration::Stopped),
            (Some(1), SearchEnumeration::Limited),
        ] {
            options.limit = limit;
            let mut session = matcher.session(options, 1024);
            session
                .push("걸었다.\n걸었다.\n", false, |_, _, _| limit.is_some())
                .unwrap();
            assert_eq!(session.progress().enumeration, result);
            assert_eq!(
                session.push("", true, |_, _, _| true),
                Err("search session is closed")
            );
        }
        let mut session = matcher.session(options, 4);
        assert_eq!(
            session.push("걸었다", false, |_, _, _| true),
            Err("search input window exceeds workspace")
        );
        assert_eq!(session.progress().enumeration, SearchEnumeration::Stopped);
        let mut session = matcher.session(options, 1024);
        session.offset = u64::MAX - 1;
        assert_eq!(
            session.push("길", true, |_, _, _| panic!("invalid offset")),
            Err("UTF-8 position overflow")
        );
        assert_eq!(session.progress().enumeration, SearchEnumeration::Stopped);
        assert_eq!(
            session.push("", true, |_, _, _| true),
            Err("search session is closed")
        );
    }
}
