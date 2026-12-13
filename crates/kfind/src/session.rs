use kfind_matcher::structured::{InputView, SearchProgram};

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
    closed: bool,
}

impl SearchMatcher {
    /// Starts a session with a caller-supplied UTF-8 input window budget.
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
            closed: false,
        }
    }
}

impl SearchSession {
    #[must_use]
    pub fn progress(&self) -> SearchProgress {
        self.progress
    }

    #[must_use]
    pub fn pending_bytes(&self) -> usize {
        self.source.len() - self.discard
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
        if self.closed {
            return Err("search session is closed");
        }
        if self.remaining == Some(0) {
            self.progress.enumeration = SearchEnumeration::Limited;
            self.closed = true;
            return Ok("");
        }
        if chunk.len() > self.workspace - self.pending_bytes() {
            self.closed = true;
            return Err("search input window exceeds workspace");
        }
        self.source.drain(..self.discard);
        self.discard = 0;
        self.source.push_str(chunk);
        let source = &self.source;
        let len = source.len();
        self.closed = eof;
        let raw = self
            .view
            .uses_raw_source(self.program.standard().plan().explicit_literal);
        if !eof && len < self.probe && !(raw && chunk.contains('\n')) {
            return Ok("");
        }
        let (discard, frontier, end, view) = if eof {
            (len, len, len, self.view)
        } else if raw {
            let Some((discard, frontier, end)) = self.program.raw_window(source, self.at) else {
                // A wrapped ending can settle as soon as the next word arrives.
                self.probe = if self.program.uses_wrapped_context() && source.contains('\n') {
                    0
                } else {
                    len.saturating_mul(2).min(self.workspace)
                };
                return Ok("");
            };
            (discard, frontier, end, self.view)
        } else {
            let lines = source.rfind('\n').map_or("", |i| &source[..=i]);
            let Some((end, view)) = self
                .program
                .independent_presentation_prefix(lines, self.view)
            else {
                self.probe = len.saturating_mul(2).min(self.workspace);
                return Ok("");
            };
            (end, end, end, view)
        };
        let window = &source[..end];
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
                if !emit(self.offset, window, hit) {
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
        self.closed |= self.progress.enumeration != SearchEnumeration::Complete;
        self.at = next - discard;
        self.discard = discard;
        self.offset += discard as u64;
        self.probe = 0;
        Ok(&source[..discard])
    }
}

#[cfg(test)]
mod tests {
    use crate::{Engine, InputScope, SearchEnumeration, SearchQueryOptions, SourceOptions};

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
    }
}
