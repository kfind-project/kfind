use std::borrow::Cow;
use std::ops::{ControlFlow, Range};

use kfind_query::RoutedMatch;

use crate::structured_profile::{self as profile, Stage};

/// Discontinuous source segments of a matched atom, in UTF-8 bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AtomFragments {
    pub core: Vec<Range<usize>>,
    pub token: Vec<Range<usize>>,
}

/// A match with physical covering spans and optional discontinuous source fragments.
///
/// An empty fragment list uses the corresponding continuous covering span.
/// `atoms` is empty when all atoms have continuous source spans.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedMatch {
    pub routed: RoutedMatch,
    pub fragments: Vec<Range<usize>>,
    pub atoms: Vec<AtomFragments>,
    pub recovered: bool,
    pub recoveries: Vec<ProjectedRecovery>,
    pub precision: Vec<ProjectedPrecision>,
    pub alternatives: Vec<ProjectedAnalysis>,
}

impl ProjectedMatch {
    pub(super) fn merge_analysis(&mut self, mut other: Self, detailed: bool) {
        debug_assert_eq!(self.routed.matched.span, other.routed.matched.span);
        let rank = |hit: &Self| {
            (
                !hit.recovered,
                !hit.fragments.is_empty() || !hit.atoms.is_empty(),
            )
        };
        if rank(&other) > rank(self) {
            std::mem::swap(self, &mut other);
        }
        for alternative in other.alternatives.drain(..) {
            if !self.alternatives.contains(&alternative) {
                self.alternatives.push(alternative);
            }
        }
        if self.recovered == other.recovered
            && self.fragments == other.fragments
            && self.atoms == other.atoms
            && self.routed.query_atom_indices == other.routed.query_atom_indices
            && self.routed.matched.atoms.len() == other.routed.matched.atoms.len()
            && self
                .routed
                .matched
                .atoms
                .iter()
                .zip(&other.routed.matched.atoms)
                .all(|(left, right)| left.core == right.core && left.token == right.token)
            && self.recoveries == other.recoveries
            && self.precision == other.precision
        {
            for (primary, additional) in self
                .routed
                .matched
                .atoms
                .iter_mut()
                .zip(other.routed.matched.atoms)
            {
                crate::morph::merge_origins(&mut primary.origins, additional.origins);
            }
        } else if detailed {
            let alternate = ProjectedAnalysis::from(other);
            if !self.alternatives.contains(&alternate) {
                self.alternatives.push(alternate);
            }
        }
    }
}

/// Additional analysis at the same physical search location.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedAnalysis {
    pub routed: RoutedMatch,
    pub fragments: Vec<Range<usize>>,
    pub atoms: Vec<AtomFragments>,
    pub recovered: bool,
    pub recoveries: Vec<ProjectedRecovery>,
    pub precision: Vec<ProjectedPrecision>,
}

impl From<ProjectedMatch> for ProjectedAnalysis {
    fn from(hit: ProjectedMatch) -> Self {
        Self {
            routed: hit.routed,
            fragments: hit.fragments,
            atoms: hit.atoms,
            recovered: hit.recovered,
            recoveries: hit.recoveries,
            precision: hit.precision,
        }
    }
}

impl From<RoutedMatch> for ProjectedAnalysis {
    fn from(routed: RoutedMatch) -> Self {
        Self {
            routed,
            fragments: Vec::new(),
            atoms: Vec::new(),
            recovered: false,
            recoveries: Vec::new(),
            precision: Vec::new(),
        }
    }
}

/// Optional local observations for one query atom, in physical UTF-8 coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedPrecision {
    pub query_atom_index: usize,
    pub verification: crate::SearchStatus,
    pub alternatives: Vec<ProjectedAlternative>,
}

/// A syntactic interpretation that the local verifier considered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedAlternative {
    pub role: &'static str,
    pub predicate: Option<Box<str>>,
    pub predicate_pos: Option<&'static str>,
    pub supports_query_origin: Option<bool>,
    pub frame_support: &'static str,
    pub subjects: Vec<Vec<Range<usize>>>,
    pub objects: Vec<Vec<Range<usize>>>,
}

/// An edit used to recover one query atom. Source ranges use UTF-8 bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedRecovery {
    pub query_atom_index: usize,
    pub rule: &'static str,
    pub supporting_rules: Vec<&'static str>,
    pub cost: u8,
    pub observed: String,
    pub corrected: String,
    pub source_edits: Vec<Range<usize>>,
    pub verification: &'static str,
    pub contextual_incomplete: bool,
    pub contextual_ranges: Vec<Range<usize>>,
    #[cfg(feature = "contextual-evidence")]
    pub construction: Option<ProjectedConstruction>,
}

/// The observed local construction supporting recovery, in physical UTF-8 coordinates.
#[cfg(feature = "contextual-evidence")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedConstruction {
    pub requirement: crate::ContextualConstructionRequirement,
    pub support: crate::ContextualConstructionSupport,
    pub anchor: Vec<Range<usize>>,
    pub analyzed: Vec<Range<usize>>,
}

/// One independent logical search region and its physical coordinate map.
pub struct LogicalRegion<'a> {
    text: &'a str,
    runs: Cow<'a, [SourceMapping]>,
    source_offset: usize,
}

/// Correspondence between logical and physical UTF-8 byte ranges.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceMapping {
    pub logical: Range<usize>,
    pub source: Range<usize>,
    /// Copied text maps by offset. A replacement maps to its entire source range.
    pub verbatim: bool,
}

impl<'a> LogicalRegion<'a> {
    pub(super) fn logical_start_at_source(&self, start: usize) -> usize {
        if self.runs.is_empty() {
            return start
                .saturating_sub(self.source_offset)
                .min(self.text.len());
        }
        let start = start.saturating_sub(self.source_offset);
        let index = self.runs.partition_point(|run| run.source.end <= start);
        let Some(run) = self.runs.get(index) else {
            return self.text.len();
        };
        if start <= run.source.start {
            run.logical.start
        } else if run.verbatim {
            run.logical.start + start - run.source.start
        } else {
            run.logical.end
        }
    }

    pub(super) fn identity(text: &'a str, start: usize) -> Self {
        profile::record(Stage::IdentityRegion, text.len());
        Self {
            text,
            runs: Cow::Borrowed(&[]),
            source_offset: start,
        }
    }

    pub(super) fn around_gap(text: &'a str, suffix: usize, omitted: usize) -> Self {
        Self {
            text,
            runs: Cow::Owned(vec![
                SourceMapping {
                    logical: 0..suffix,
                    source: 0..suffix,
                    verbatim: true,
                },
                SourceMapping {
                    logical: suffix..text.len(),
                    source: suffix + omitted..text.len() + omitted,
                    verbatim: true,
                },
            ]),
            source_offset: 0,
        }
    }

    pub fn text(&self) -> &str {
        self.text
    }

    pub(super) fn shift_source(&mut self, offset: usize) {
        self.source_offset += offset;
    }

    /// Visits map entries in increasing logical and source order.
    pub fn mappings(&self) -> impl Iterator<Item = SourceMapping> + '_ {
        let identity = self.runs.is_empty().then_some(SourceMapping {
            logical: 0..self.text.len(),
            source: 0..self.text.len(),
            verbatim: true,
        });
        identity
            .into_iter()
            .chain(self.runs.iter().cloned())
            .map(|mut run| {
                run.source.start += self.source_offset;
                run.source.end += self.source_offset;
                run
            })
    }

    /// Projects a logical UTF-8 byte range to ordered physical byte ranges.
    ///
    /// Returns `None` for reversed, out-of-bounds, or non-character boundaries.
    pub fn source_ranges(&self, logical: Range<usize>) -> Option<Vec<Range<usize>>> {
        self.text.get(logical.clone())?;
        let (cover, fragments) = self.project(logical);
        Some(if fragments.is_empty() {
            vec![cover]
        } else {
            fragments
        })
    }

    /// Rebases an inner transformation while retaining holes from both maps.
    pub(super) fn compose<'b>(&self, mut inner: LogicalRegion<'b>) -> LogicalRegion<'b> {
        if self.runs.is_empty() {
            inner.shift_source(self.source_offset);
            return inner;
        }
        let mut runs = Vec::new();
        for run in inner.mappings() {
            if !run.verbatim {
                runs.push(SourceMapping {
                    logical: run.logical,
                    source: self.cover(run.source),
                    verbatim: false,
                });
                continue;
            }
            let first = self
                .runs
                .partition_point(|outer| outer.logical.end <= run.source.start);
            for outer in self.runs[first..]
                .iter()
                .take_while(|outer| outer.logical.start < run.source.end)
            {
                let start = outer.logical.start.max(run.source.start);
                let end = outer.logical.end.min(run.source.end);
                let logical_start = run.logical.start + (start - run.source.start);
                runs.push(SourceMapping {
                    logical: logical_start..logical_start + (end - start),
                    source: if outer.verbatim {
                        let start_at = outer.source.start + self.source_offset;
                        start_at + (start - outer.logical.start)
                            ..start_at + (end - outer.logical.start)
                    } else {
                        outer.source.start + self.source_offset
                            ..outer.source.end + self.source_offset
                    },
                    verbatim: outer.verbatim,
                });
            }
        }
        inner.runs = Cow::Owned(runs);
        inner.source_offset = 0;
        inner
    }

    /// Projects a match produced by a matcher running on this region.
    pub fn project_match(&self, mut routed: RoutedMatch) -> ProjectedMatch {
        profile::record(Stage::ProjectedMatch, routed.matched.span.len());
        let (span, fragments) = self.project(routed.matched.span);
        routed.matched.span = span;
        let mut atoms = Vec::new();
        for (index, atom) in routed.matched.atoms.iter_mut().enumerate() {
            let (core, core_parts) = self.project(atom.core.clone());
            let (token, token_parts) = self.project(atom.token.clone());
            atom.core = core;
            atom.token = token;
            if !(core_parts.is_empty() && token_parts.is_empty()) || !atoms.is_empty() {
                atoms.resize_with(index, || AtomFragments {
                    core: Vec::new(),
                    token: Vec::new(),
                });
                atoms.push(AtomFragments {
                    core: core_parts,
                    token: token_parts,
                });
            }
        }
        ProjectedMatch {
            routed,
            fragments,
            atoms,
            recovered: false,
            recoveries: Vec::new(),
            precision: Vec::new(),
            alternatives: Vec::new(),
        }
    }

    #[cfg(all(feature = "robust", feature = "contextual-evidence"))]
    pub(super) fn retain_links(
        &self,
        span: &mut kfind_query::VerifiedSpan,
        observation: &crate::robust::PrecisionObservation,
    ) {
        if !crate::morph::ProofScope::active() {
            return;
        }
        let mut links = crate::MorphMatcher::observed_links(span, &observation.alternatives);
        links.retain_mut(|link| {
            let (host, h) = self.project(link.host.clone());
            let (auxiliary, a) = self.project(link.auxiliary.clone());
            if !h.is_empty() || !a.is_empty() || auxiliary.start < host.end {
                return false;
            }
            link.auxiliary = auxiliary.start - host.start..auxiliary.end - host.start;
            link.host = 0..host.len();
            true
        });
        if let Some(rule) = span
            .origins
            .iter_mut()
            .find_map(|o| o.rule_path.first_mut())
        {
            rule.retain_links(links.into());
        }
    }

    #[cfg(all(feature = "robust", feature = "contextual-evidence"))]
    pub(super) fn project_precision(
        &self,
        query_atom_index: usize,
        observation: &crate::robust::PrecisionObservation,
    ) -> ProjectedPrecision {
        use crate::FrameSupport;
        use kfind_morph::LocalSyntaxRole;
        let mut verification = observation.status;
        let mut arguments = |ranges: &[Range<usize>]| {
            ranges
                .iter()
                .cloned()
                .filter_map(|range| {
                    let projected = self.source_ranges(range);
                    if projected.is_none() {
                        verification = verification.max(crate::SearchStatus::Partial);
                    }
                    projected
                })
                .collect()
        };
        let alternatives = observation
            .alternatives
            .iter()
            .map(|alternative| {
                let (predicate, predicate_pos) = alternative
                    .predicate
                    .as_ref()
                    .map_or((None, None), |identity| {
                        (Some(identity.lemma.clone()), Some(identity.pos.as_str()))
                    });
                ProjectedAlternative {
                    role: match alternative.role {
                        LocalSyntaxRole::Subject => "subject",
                        LocalSyntaxRole::Object => "object",
                        LocalSyntaxRole::Genitive => "genitive",
                        LocalSyntaxRole::Nominal => "nominal",
                        LocalSyntaxRole::Adverbial => "adverbial",
                        LocalSyntaxRole::Determiner => "determiner",
                        LocalSyntaxRole::Adnominal => "adnominal",
                        LocalSyntaxRole::Connective => "connective",
                        LocalSyntaxRole::Final => "final",
                        LocalSyntaxRole::Auxiliary => "auxiliary",
                        LocalSyntaxRole::UnresolvedPredicate => "unresolved-predicate",
                        LocalSyntaxRole::UnresolvedParticle => "unresolved-particle",
                    },
                    predicate,
                    predicate_pos,
                    supports_query_origin: alternative.supports_query_origin,
                    frame_support: match alternative.frame_support {
                        FrameSupport::ResourceUnavailable => "resource-unavailable",
                        FrameSupport::IdentityUnresolved => "identity-unresolved",
                        FrameSupport::NoRecordedPattern => "no-recorded-pattern",
                        FrameSupport::NoObservedCase => "no-observed-case",
                        FrameSupport::Partial => "partial",
                        FrameSupport::ObservedCasesSupported => "observed-cases-supported",
                        FrameSupport::ObservedCasesUnrecorded => "observed-cases-unrecorded",
                    },
                    subjects: arguments(&alternative.observed_subjects),
                    objects: arguments(&alternative.observed_objects),
                }
            })
            .collect();
        ProjectedPrecision {
            query_atom_index,
            verification,
            alternatives,
        }
    }

    #[cfg(feature = "robust")]
    pub(super) fn project_recovery(
        &self,
        query_atom_index: usize,
        observed: Range<usize>,
        evidence: &crate::robust::RecoveryEvidence,
    ) -> ProjectedRecovery {
        use crate::robust::{RecoveryRule, RecoveryVerification};
        let (observed, corrected) = if evidence.rule == RecoveryRule::RepeatedCopulaEnding {
            // The nominal ends before the edit, which belongs to the copula.
            (
                evidence.raw_window.clone(),
                evidence.analysis_input.as_str(),
            )
        } else {
            (
                observed,
                &evidence.analysis_input[evidence.analysis_match.span.clone()],
            )
        };
        ProjectedRecovery {
            query_atom_index,
            rule: evidence.rule.id(),
            supporting_rules: evidence
                .supporting_rules
                .iter()
                .map(|rule| rule.id())
                .collect(),
            cost: evidence.edit_cost,
            observed: self.text[observed].to_owned(),
            corrected: corrected.to_owned(),
            source_edits: self
                .source_ranges(evidence.raw_edit.clone())
                .unwrap_or_default(),
            verification: match evidence.verification {
                RecoveryVerification::Morphology => "morphology",
                RecoveryVerification::SyntaxPrecision => "syntax",
                RecoveryVerification::FramePrecision => "syntax-and-frames",
            },
            contextual_incomplete: evidence.contextual_incomplete,
            contextual_ranges: evidence
                .raw_contextual_range
                .as_ref()
                .and_then(|range| self.source_ranges(range.clone()))
                .unwrap_or_default(),
            #[cfg(feature = "contextual-evidence")]
            construction: evidence.raw_construction.as_ref().and_then(|construction| {
                Some(ProjectedConstruction {
                    requirement: construction.requirement,
                    support: construction.support,
                    anchor: self.source_ranges(construction.anchor.clone())?,
                    analyzed: self.source_ranges(construction.analyzed.clone())?,
                })
            }),
        }
    }

    pub(super) fn cover(&self, logical: Range<usize>) -> Range<usize> {
        if self.runs.is_empty() {
            return logical.start + self.source_offset..logical.end + self.source_offset;
        }
        if logical.is_empty() {
            return self.project(logical).0;
        }
        let first = &self.runs[self
            .runs
            .partition_point(|run| run.logical.end <= logical.start)];
        let last = &self.runs[self
            .runs
            .partition_point(|run| run.logical.end < logical.end)];
        let start = if first.verbatim {
            first.source.start + (logical.start - first.logical.start)
        } else {
            first.source.start
        };
        let end = if last.verbatim {
            last.source.start + (logical.end - last.logical.start)
        } else {
            last.source.end
        };
        start + self.source_offset..end + self.source_offset
    }

    fn project(&self, logical: Range<usize>) -> (Range<usize>, Vec<Range<usize>>) {
        if self.runs.is_empty() {
            return (
                logical.start + self.source_offset..logical.end + self.source_offset,
                Vec::new(),
            );
        }
        let index = self
            .runs
            .partition_point(|run| run.logical.end <= logical.start);
        if logical.is_empty() {
            let position = match self.runs.get(index) {
                Some(run) if run.verbatim => run.source.start + logical.start - run.logical.start,
                Some(run) => run.source.start,
                None => self.runs.last().expect("nonempty runs").source.end,
            };
            let position = position + self.source_offset;
            return (position..position, Vec::new());
        }
        let mut pieces = self.runs[index..]
            .iter()
            .take_while(|run| run.logical.start < logical.end)
            .map(|run| {
                let source = run.source.start + self.source_offset;
                if !run.verbatim {
                    return source..run.source.end + self.source_offset;
                }
                let start = run.logical.start.max(logical.start) - run.logical.start;
                let end = run.logical.end.min(logical.end) - run.logical.start;
                source + start..source + end
            });
        let mut current = pieces.next().expect("nonempty ranges intersect a run");
        let cover_start = current.start;
        let mut fragments = Vec::new();
        for next in pieces {
            if current.end >= next.start {
                current.end = current.end.max(next.end);
            } else {
                fragments.push(current);
                current = next;
            }
        }
        let cover = cover_start..current.end;
        if !fragments.is_empty() {
            fragments.push(current);
            for fragment in &fragments {
                profile::record(Stage::ProjectedFragment, fragment.len());
            }
        }
        (cover, fragments)
    }
}

pub(super) struct RegionBuilder<'a> {
    source: &'a str,
    borrowed: Option<Range<usize>>,
    text: String,
    runs: Vec<SourceMapping>,
    space: Option<Range<usize>>,
    sentence_break: bool,
}

impl<'a> RegionBuilder<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            borrowed: None,
            text: String::new(),
            runs: Vec::new(),
            space: None,
            sentence_break: false,
        }
    }

    pub(super) fn source(&mut self, range: Range<usize>) {
        self.source_with_gaps(range, |_, _| false);
    }

    pub(super) fn source_with_gaps(
        &mut self,
        range: Range<usize>,
        mut sentence_break: impl FnMut(&str, bool) -> bool,
    ) {
        profile::record(Stage::ProjectionSource, range.len());
        let text = &self.source[range.clone()];
        let bytes = text.as_bytes();
        let mut start = range.start;
        let mut word = 0;
        let mut offset = 0;
        while let Some(&byte) = bytes.get(offset) {
            let width = whitespace_width(text, offset, byte);
            if width == 0 {
                offset += 1;
                continue;
            }
            let gap_start = offset;
            let is_break = sentence_break(&text[word..gap_start], true);
            offset += width;
            while let Some(&next) = bytes.get(offset) {
                let width = whitespace_width(text, offset, next);
                if width == 0 {
                    break;
                }
                offset += width;
            }
            let physical = range.start + gap_start..range.start + offset;
            if is_break
                || physical.start == start
                || physical.end == range.end
                || &text[gap_start..offset] != " "
            {
                if start < physical.start {
                    self.push(start..physical.start, None);
                }
                if is_break {
                    self.sentence_break(physical.clone());
                } else {
                    self.space(physical.clone());
                }
                start = physical.end;
            }
            word = offset;
        }
        sentence_break(&text[word..], false);
        if start < range.end {
            self.push(start..range.end, None);
        }
    }

    pub(super) fn slice(&self, range: Range<usize>) -> &'a str {
        &self.source[range]
    }

    pub(super) fn verbatim(&mut self, range: Range<usize>) {
        if !range.is_empty() {
            self.append(range, None);
        }
    }

    pub(super) fn space(&mut self, range: Range<usize>) {
        if let Some(space) = &mut self.space {
            // Keep the physical whitespace contiguous, even across erased markup.
            if space.end == range.start {
                space.end = range.end;
            }
        } else if self.borrowed.is_some() || !self.runs.is_empty() {
            self.space = Some(range);
        }
    }

    pub(super) fn sentence_break(&mut self, range: Range<usize>) {
        self.space(range);
        self.sentence_break = self.space.is_some();
    }

    pub(super) fn replacement(&mut self, range: Range<usize>, text: &str) {
        if text.chars().all(char::is_whitespace) {
            self.space(range);
        } else {
            self.push(range, Some(text));
        }
    }

    fn push(&mut self, range: Range<usize>, replacement: Option<&str>) {
        if let Some(space) = self.space.take() {
            let whitespace = if std::mem::take(&mut self.sentence_break) {
                "\n"
            } else {
                " "
            };
            let replacement = (self.source[space.clone()] != *whitespace).then_some(whitespace);
            self.append(space, replacement);
        }
        self.append(range, replacement);
    }

    fn append(&mut self, range: Range<usize>, replacement: Option<&str>) {
        if replacement.is_none() && self.runs.is_empty() {
            match &mut self.borrowed {
                Some(previous) if previous.end == range.start => {
                    previous.end = range.end;
                    return;
                }
                None => {
                    self.borrowed = Some(range);
                    return;
                }
                _ => {}
            }
        }
        if let Some(borrowed) = self.borrowed.take() {
            self.append_mapped(borrowed, None);
        }
        self.append_mapped(range, replacement);
    }

    fn append_mapped(&mut self, range: Range<usize>, replacement: Option<&str>) {
        let verbatim = replacement.is_none();
        let start = self.text.len();
        self.text
            .push_str(replacement.unwrap_or(&self.source[range.clone()]));
        let end = self.text.len();
        profile::record(Stage::ProjectionCopy, end - start);
        if verbatim
            && let Some(last) = self.runs.last_mut()
            && last.verbatim
            && last.source.end == range.start
        {
            last.source.end = range.end;
            last.logical.end = end;
        } else {
            profile::record(Stage::SourceMapping, end - start);
            self.runs.push(SourceMapping {
                logical: start..end,
                source: range,
                verbatim,
            });
        }
    }

    pub(super) fn flush<B>(
        &mut self,
        visit: &mut impl FnMut(LogicalRegion<'_>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        self.space = None;
        self.sentence_break = false;
        if let Some(range) = self.borrowed.take() {
            return visit(LogicalRegion::identity(
                &self.source[range.clone()],
                range.start,
            ));
        }
        if self.runs.is_empty() {
            return ControlFlow::Continue(());
        }
        profile::record(Stage::OwnedRegion, self.text.len());
        let control = visit(LogicalRegion {
            text: &self.text,
            runs: Cow::Borrowed(&self.runs),
            source_offset: 0,
        });
        self.text.clear();
        self.runs.clear();
        control
    }
}

fn whitespace_width(text: &str, offset: usize, byte: u8) -> usize {
    match byte {
        b' ' | b'\t'..=b'\r' => 1,
        // Unicode White_Space outside ASCII starts with one of these UTF-8 bytes.
        0xc2 | 0xe1 | 0xe2 | 0xe3 => text[offset..]
            .chars()
            .next()
            .filter(|ch| ch.is_whitespace())
            .map_or(0, char::len_utf8),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::whitespace_width;

    #[test]
    fn whitespace_width_agrees_with_unicode_for_every_scalar() {
        let mut buffer = [0; 4];
        for ch in (0..=0x10ffff).filter_map(char::from_u32) {
            let text = ch.encode_utf8(&mut buffer);
            let expected = if ch.is_whitespace() { ch.len_utf8() } else { 0 };
            assert_eq!(whitespace_width(text, 0, text.as_bytes()[0]), expected);
        }
    }
}
