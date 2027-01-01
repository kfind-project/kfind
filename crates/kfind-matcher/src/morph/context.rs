use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use kfind_data::DataFinePos;
use kfind_morph::{
    BoundedTokenContext, CandidateSpans, ConstraintDecision, ConstraintResolver, MorphContinuation,
    ParticleMatch, ParticleVerifier, PreparedStructuralContext, QueryMorphPattern,
};
use kfind_query::VerifiedSpan;
use unicode_normalization::{UnicodeNormalization, is_nfc};

use super::{PreparedExactTokenGraphs, valid_utf8_prefix};
use crate::window::{AnalysisWindowRef, nfc_status_and_scalar_count};
use crate::{DEFAULT_ANALYSIS_WINDOW_LIMITS, SearchDiagnostics, is_token_character};

const MAX_PREPARED_CONTEXT_CACHE_ENTRIES: usize = 256;

#[derive(Default)]
pub(super) struct StructuralCache<'a> {
    #[cfg(feature = "structured-profile")]
    pub(super) observation: Option<String>,
    diagnostics: Option<&'a SearchDiagnostics>,
    structural: Option<StructuralWindows<'a>>,
    pub(super) vowel_topic: Option<VowelTopic>,
    pub(super) consumption: Consumption<'a>,
    connective_endings: HashMap<ConnectiveKey<'a>, Option<&'static str>>,
}

#[derive(Hash, Eq, PartialEq)]
struct ConnectiveKey<'a> {
    atom: usize,
    program: usize,
    token: &'a str,
    anchor_bytes: usize,
}

#[derive(Default)]
struct StructuralWindows<'a> {
    token: Range<usize>,
    // 지정사와 파생 허용 여부로 직접 조회한다. 분석 불가도 한 번만 계산한다.
    windows: [[std::cell::OnceCell<Option<PreparedStructuralContextAnalysis<'a>>>; 2]; 2],
    prepared_contexts: PreparedStructuralContextCache<'a>,
}

pub(super) struct VowelTopic {
    host: Box<str>,
    pub(super) independent_nominal_head: bool,
    pub(super) particle: ParticleMatch,
}

impl<'a> StructuralCache<'a> {
    // One search owns this cache. Context, diagnostics and offsets are resolved at each hit.
    pub(super) fn connective_ending(
        &mut self,
        program: &super::ProgramRef,
        token: &'a str,
        anchor_bytes: usize,
        verify: impl FnOnce() -> Option<&'static str>,
    ) -> Option<&'static str> {
        let key = ConnectiveKey {
            atom: program.atom_index,
            program: program.program_index,
            token,
            anchor_bytes,
        };
        if let Some(result) = self.connective_endings.get(&key) {
            crate::structured_profile::record(
                crate::structured_profile::Stage::ConnectiveReuse,
                token.len(),
            );
            return *result;
        }
        crate::structured_profile::record(
            crate::structured_profile::Stage::ConnectiveVerification,
            token.len(),
        );
        let result = verify();
        if self.connective_endings.len() < MAX_PREPARED_CONTEXT_CACHE_ENTRIES {
            self.connective_endings.insert(key, result);
        }
        result
    }

    pub(super) fn new(diagnostics: Option<&'a SearchDiagnostics>) -> Self {
        Self {
            diagnostics,
            ..Self::default()
        }
    }

    pub(super) fn clear_windows(&mut self) {
        if let Some(structural) = &mut self.structural {
            structural.windows = Default::default();
        }
    }

    pub(super) fn vowel_topic<'c>(
        cached: &'c mut Option<VowelTopic>,
        resolver: &ConstraintResolver,
        verifier: &ParticleVerifier,
        text: &str,
    ) -> Option<&'c VowelTopic> {
        if cached.as_ref().is_none_or(|facts| &*facts.host != text) {
            *cached = Some(VowelTopic {
                host: text.into(),
                independent_nominal_head: resolver.has_independent_nominal_head(text),
                particle: verifier.verify_auxiliary_exact(text, "는")?,
            });
        }
        cached.as_ref()
    }

    pub(super) fn prepare(
        &mut self,
        haystack: &'a [u8],
        window: &Range<usize>,
        preparation: StructuralPreparation<'_>,
        patterns: &[QueryMorphPattern],
    ) -> Option<&PreparedStructuralContextAnalysis<'a>> {
        let structural = self
            .structural
            .get_or_insert_with(StructuralWindows::default);
        if structural.token != *window {
            structural.windows = Default::default();
            structural.token = window.clone();
        }
        let windows = &structural.windows[usize::from(preparation.include_nominal_copula)];
        // 파생 명사 접두 목록은 대명사와 체언 조사 경로에서만 읽는다.
        // 그 외의 후보는 지정사 조건이 같은 앞선 체언의 그래프를 공유한다.
        let derivation = preparation.include_nominal_derivation_predicate
            || (windows[1].get().is_some_and(Option::is_some)
                && !patterns.iter().any(|pattern| {
                    pattern.fine_pos == DataFinePos::Np
                        || (pattern.fine_pos.is_nominal()
                            && matches!(pattern.continuation, MorphContinuation::NominalParticles))
                }));
        windows[usize::from(derivation)]
            .get_or_init(|| {
                PreparedStructuralContextAnalysis::extract(
                    haystack,
                    window.clone(),
                    preparation,
                    &mut structural.prepared_contexts,
                )
            })
            .as_ref()
    }

    pub(super) fn record_unavailable(&self) {
        if let Some(diagnostics) = self.diagnostics {
            diagnostics.record_unavailable();
        }
    }
}

#[derive(Default)]
pub(super) struct Consumption<'a> {
    remaining: Option<&'a [u8]>,
    prefix: &'a str,
    mixed: Option<Cow<'a, str>>,
    decomposed: Option<Cow<'a, str>>,
}

impl<'a> Consumption<'a> {
    pub(super) fn text(
        &mut self,
        remaining: &'a [u8],
        canonical: bool,
        nfc_anchor: bool,
    ) -> (&'a str, &Cow<'a, str>) {
        if self
            .remaining
            .is_none_or(|previous| !std::ptr::eq(previous, remaining))
        {
            self.remaining = Some(remaining);
            self.prefix = valid_utf8_prefix(remaining);
            self.mixed = None;
            self.decomposed = None;
        }
        let raw = self.prefix;
        let tail = if nfc_anchor {
            self.mixed.get_or_insert_with(|| {
                if canonical && memchr::memchr(0xe1, raw.as_bytes()).is_some() {
                    super::mixed::compose_tail(raw)
                } else {
                    Cow::Borrowed(raw)
                }
            })
        } else {
            self.decomposed.get_or_insert_with(|| normalize_token(raw))
        };
        (raw, tail)
    }
}

pub(super) fn needs_nominal_derivation(patterns: &[QueryMorphPattern]) -> bool {
    patterns.iter().any(|pattern| {
        pattern.fine_pos.is_nominal()
            && matches!(pattern.continuation, MorphContinuation::NominalParticles)
            && pattern.component_capability.allows_runtime()
    })
}

#[derive(Debug)]
pub(super) struct PreparedStructuralContextAnalysis<'a> {
    current: AnalysisWindowRef<'a>,
    prepared: Arc<PreparedStructuralContext>,
}

type PreparedStructuralContextCache<'a> =
    HashMap<ContextKey<'a>, Option<Arc<PreparedStructuralContext>>>;

#[derive(Hash, Eq, PartialEq)]
struct ContextKey<'a> {
    raw_context: &'a [u8],
    current: Range<usize>,
    node_limit: usize,
    include_nominal_copula: bool,
    include_nominal_derivation_predicate: bool,
}

pub(super) struct StructuralRequest<'a> {
    pub(super) candidate: &'a VerifiedSpan,
    pub(super) anchor: Range<usize>,
    pub(super) consumed: Range<usize>,
    pub(super) patterns: &'a [QueryMorphPattern],
}

pub(super) struct StructuralPreparation<'a> {
    pub(super) resolver: &'a ConstraintResolver,
    pub(super) node_limit: usize,
    pub(super) include_nominal_copula: bool,
    pub(super) include_nominal_derivation_predicate: bool,
    pub(super) prepared_exact_tokens: &'a PreparedExactTokenGraphs,
}

impl<'a> PreparedStructuralContextAnalysis<'a> {
    fn extract(
        haystack: &'a [u8],
        current_span: Range<usize>,
        preparation: StructuralPreparation<'_>,
        prepared_cache: &mut PreparedStructuralContextCache<'a>,
    ) -> Option<Self> {
        let StructuralPreparation {
            resolver,
            node_limit,
            include_nominal_copula,
            include_nominal_derivation_predicate,
            prepared_exact_tokens,
        } = preparation;
        // The caller has already found both token boundaries. A decomposed
        // syllable may need three jamo before the normalized budget applies.
        if current_span.len() > DEFAULT_ANALYSIS_WINDOW_LIMITS.raw_sentence_bytes() {
            return None;
        }
        let previous_span = adjacent_token_span(
            haystack,
            current_span.start,
            Direction::Previous,
            DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes,
        )
        .ok()?;
        let next_span = adjacent_token_span(
            haystack,
            current_span.end,
            Direction::Next,
            DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes,
        )
        .ok()?;
        let context_span = previous_span
            .as_ref()
            .map_or(current_span.start, |span| span.start)
            ..next_span.as_ref().map_or(current_span.end, |span| span.end);
        let raw_context = haystack.get(context_span.clone())?;
        let current_text = std::str::from_utf8(haystack.get(current_span.clone())?).ok()?;
        let relative_current = current_span.start.checked_sub(context_span.start)?
            ..current_span.end.checked_sub(context_span.start)?;
        let key = ContextKey {
            raw_context,
            current: relative_current,
            node_limit,
            include_nominal_copula,
            include_nominal_derivation_predicate,
        };
        if let Some(prepared) = prepared_cache.get(&key) {
            let current = AnalysisWindowRef::from_raw(
                current_span,
                current_text,
                DEFAULT_ANALYSIS_WINDOW_LIMITS.max_normalized_scalars,
            )
            .ok()?;
            return prepared.clone().map(|prepared| Self { current, prepared });
        }
        let next_separated_by_list_punctuation = next_span.as_ref().is_some_and(|span| {
            std::str::from_utf8(&haystack[current_span.end..span.start])
                .is_ok_and(|separator| separator.contains([',', '·']))
        });
        let context_text = std::str::from_utf8(raw_context).ok()?;
        let (context_is_nfc, scalar_count) = nfc_status_and_scalar_count(context_text);
        let (current, previous, next) = if context_is_nfc {
            let previous = previous_span
                .as_ref()
                .and_then(|span| haystack.get(span.clone()))
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .map(Cow::Borrowed);
            let next = next_span
                .as_ref()
                .and_then(|span| haystack.get(span.clone()))
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .map(Cow::Borrowed);
            (
                AnalysisWindowRef::from_nfc(current_span, current_text),
                previous,
                next,
            )
        } else {
            (
                AnalysisWindowRef::from_raw(
                    current_span,
                    current_text,
                    DEFAULT_ANALYSIS_WINDOW_LIMITS.max_normalized_scalars,
                )
                .ok()?,
                previous_span.and_then(|span| normalized_token(haystack, span)),
                next_span.and_then(|span| normalized_token(haystack, span)),
            )
        };
        let scalar_limit = DEFAULT_ANALYSIS_WINDOW_LIMITS.max_normalized_scalars;
        if scalar_count > scalar_limit
            && [
                Some(current.normalized()),
                previous.as_deref(),
                next.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(|token| token.chars().count() > scalar_limit)
        {
            return None;
        }
        let context = BoundedTokenContext {
            previous: previous.as_deref(),
            current: current.normalized(),
            next: next.as_deref(),
            next_separated_by_list_punctuation,
        };
        let prepared = prepared_exact_tokens
            .get_or_prepare(
                current.normalized(),
                include_nominal_copula,
                include_nominal_derivation_predicate,
                resolver,
                node_limit,
            )
            .and_then(|token| {
                resolver
                    .prepare_context_with_token_graph(context, token)
                    .ok()
            })
            .or_else(|| {
                resolver
                    .prepare_context_for_candidate(
                        context,
                        node_limit,
                        include_nominal_copula,
                        include_nominal_derivation_predicate,
                    )
                    .ok()
            })
            .map(Arc::new);
        if prepared_cache.len() < MAX_PREPARED_CONTEXT_CACHE_ENTRIES {
            prepared_cache.insert(key, prepared.clone());
        }
        prepared.map(|prepared| Self { current, prepared })
    }

    pub(super) fn resolve(&self, request: StructuralRequest<'_>) -> Option<ConstraintDecision> {
        let core = self
            .current
            .normalized_span(request.candidate.core.clone())?;
        let anchor = self.current.normalized_span(request.anchor)?;
        let consumed = self.current.normalized_span(request.consumed)?;
        let token = 0..self.current.normalized().len();
        let spans = CandidateSpans {
            core,
            anchor,
            consumed,
            token,
        };
        Some(self.prepared.resolve_candidate(spans, request.patterns))
    }

    pub(super) fn has_nominal_derivation_base(&self, span: Range<usize>) -> bool {
        self.current
            .normalized_span(span)
            .is_some_and(|span| self.prepared.has_nominal_derivation_base(&span))
    }

    pub(super) fn has_nonfinal_phrase_component(&self, core: Range<usize>) -> bool {
        self.current
            .normalized_span(core)
            .is_some_and(|span| self.prepared.has_nonfinal_phrase_component(&span))
    }

    pub(super) fn has_nominal_copula_host(&self, span: Range<usize>) -> bool {
        self.current
            .normalized_span(span)
            .is_some_and(|span| self.prepared.has_nominal_copula_host(&span))
    }

    pub(super) fn has_compound_nominal_prefix(
        &self,
        span: Range<usize>,
        consumed_particle: bool,
    ) -> bool {
        self.current.normalized_span(span).is_some_and(|span| {
            if consumed_particle {
                self.prepared
                    .has_compound_nominal_prefix_after_partial_particle(&span)
            } else {
                self.prepared.has_bare_compound_nominal_prefix(&span)
            }
        })
    }

    pub(super) fn has_aligned_nominal_prefix_before(
        &self,
        core: Range<usize>,
        consumed: Range<usize>,
        allow_common_noun: bool,
    ) -> bool {
        self.current
            .normalized_span(core)
            .zip(self.current.normalized_span(consumed))
            .is_some_and(|(core, consumed)| {
                (allow_common_noun
                    && self
                        .prepared
                        .has_aligned_nominal_prefix_before(&core, consumed.end))
                    || self
                        .prepared
                        .has_aligned_proper_name_prefix_before(&core, consumed.end)
            })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Previous,
    Next,
}

pub(super) fn ends_adjacent_token_context(character: char) -> bool {
    matches!(
        character,
        '\r' | '\n' | '.' | '?' | '!' | '。' | '．' | '？' | '！'
    )
}

pub(crate) fn adjacent_token_span(
    bytes: &[u8],
    at: usize,
    direction: Direction,
    max_raw_bytes: usize,
) -> Result<Option<Range<usize>>, ()> {
    match structural_neighbor(bytes, at, direction, max_raw_bytes) {
        Ok(span) => Ok(span),
        Err(crate::AnalysisWindowError::RawBytes { .. }) => Ok(None),
        Err(_) => Err(()),
    }
}

// A decomposed Hangul syllable can occupy six more bytes than its NFC form.
// Include one UTF-8 separator to confirm the far boundary.
pub(super) const NEIGHBOR_EXTRA: usize = DEFAULT_ANALYSIS_WINDOW_LIMITS.max_normalized_scalars
    * (2 * '\u{1100}'.len_utf8())
    + char::MAX.len_utf8();

fn structural_neighbor(
    bytes: &[u8],
    at: usize,
    direction: Direction,
    budget: usize,
) -> Result<Option<Range<usize>>, crate::AnalysisWindowError> {
    let Some(span) = scan_neighbor::<true>(bytes, at, direction, budget)? else {
        return Ok(None);
    };
    let gap = match direction {
        Direction::Previous => at - span.end,
        Direction::Next => span.start - at,
    };
    if gap + span.len() > budget {
        let word = std::str::from_utf8(&bytes[span.clone()])
            .map_err(|_| crate::AnalysisWindowError::InvalidUtf8)?;
        let length = gap + word.nfc().map(char::len_utf8).sum::<usize>();
        if length > budget {
            return Err(crate::AnalysisWindowError::RawBytes {
                minimum: length,
                limit: budget,
            });
        }
    }
    Ok(Some(span))
}

#[cfg(feature = "robust")]
pub(crate) fn checked_adjacent_token_span(
    bytes: &[u8],
    at: usize,
    direction: Direction,
    max_raw_bytes: usize,
) -> Result<Option<Range<usize>>, crate::AnalysisWindowError> {
    scan_neighbor::<false>(bytes, at, direction, max_raw_bytes)
}

fn scan_neighbor<const STRUCTURAL: bool>(
    bytes: &[u8],
    at: usize,
    direction: Direction,
    max_raw_bytes: usize,
) -> Result<Option<Range<usize>>, crate::AnalysisWindowError> {
    use crate::AnalysisWindowError;
    let within_limit = |length, decomposed| {
        let limit = if STRUCTURAL && decomposed {
            max_raw_bytes.saturating_add(NEIGHBOR_EXTRA)
        } else {
            max_raw_bytes
        };
        if length > limit {
            Err(AnalysisWindowError::RawBytes {
                minimum: length,
                limit,
            })
        } else {
            Ok(())
        }
    };
    match direction {
        Direction::Previous => {
            let mut end = at;
            while let Some((start, character)) =
                previous_character(bytes, end).map_err(|()| AnalysisWindowError::InvalidUtf8)?
            {
                if ends_adjacent_token_context(character) {
                    return Ok(None);
                }
                within_limit(at.saturating_sub(start), false)?;
                if is_token_character(character) {
                    break;
                }
                end = start;
            }
            let mut start = end;
            let mut decomposed = false;
            while let Some((previous, character)) =
                previous_character(bytes, start).map_err(|()| AnalysisWindowError::InvalidUtf8)?
            {
                if STRUCTURAL && !is_token_character(character) {
                    break;
                }
                decomposed |= matches!(character, '\u{1100}'..='\u{11ff}');
                within_limit(at.saturating_sub(previous), decomposed)?;
                if !STRUCTURAL && !is_token_character(character) {
                    break;
                }
                start = previous;
            }
            Ok((start < end).then_some(start..end))
        }
        Direction::Next => {
            let mut start = at;
            while let Some((end, character)) =
                next_character(bytes, start).map_err(|()| AnalysisWindowError::InvalidUtf8)?
            {
                if ends_adjacent_token_context(character) {
                    return Ok(None);
                }
                within_limit(end.saturating_sub(at), false)?;
                if is_token_character(character) {
                    break;
                }
                start = end;
            }
            let mut end = start;
            let mut decomposed = false;
            while let Some((next, character)) =
                next_character(bytes, end).map_err(|()| AnalysisWindowError::InvalidUtf8)?
            {
                if STRUCTURAL && !is_token_character(character) {
                    break;
                }
                decomposed |= matches!(character, '\u{1100}'..='\u{11ff}');
                within_limit(next.saturating_sub(at), decomposed)?;
                if !STRUCTURAL && !is_token_character(character) {
                    break;
                }
                end = next;
            }
            Ok((start < end).then_some(start..end))
        }
    }
}

pub(super) fn previous_word(bytes: &[u8], at: usize) -> Option<Cow<'_, str>> {
    previous_word_with_start(bytes, at).map(|(_, word)| word)
}

pub(super) fn previous_word_on_line(bytes: &[u8], at: usize) -> Option<(usize, Cow<'_, str>)> {
    let (start, word) = previous_word_with_start(bytes, at)?;
    (!bytes[start..at]
        .iter()
        .any(|byte| matches!(byte, b'\r' | b'\n')))
    .then_some((start, word))
}

pub(super) fn previous_word_with_start(bytes: &[u8], at: usize) -> Option<(usize, Cow<'_, str>)> {
    checked_previous_word_with_start(bytes, at).ok().flatten()
}

pub(super) fn checked_previous_word_with_start(
    bytes: &[u8],
    at: usize,
) -> Result<Option<(usize, Cow<'_, str>)>, crate::AnalysisWindowError> {
    let Some(span) = structural_neighbor(
        bytes,
        at,
        Direction::Previous,
        DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes,
    )?
    else {
        return Ok(None);
    };
    let separator = std::str::from_utf8(&bytes[span.end..at])
        .map_err(|_| crate::AnalysisWindowError::InvalidUtf8)?;
    if !separator.chars().all(char::is_whitespace) {
        return Ok(None);
    }
    let start = span.start;
    let word = normalized_token(bytes, span).ok_or(crate::AnalysisWindowError::InvalidUtf8)?;
    let limit = DEFAULT_ANALYSIS_WINDOW_LIMITS.max_normalized_scalars;
    if word.len() > limit
        && let actual = word.chars().count()
        && actual > limit
    {
        return Err(crate::AnalysisWindowError::NormalizedScalars { actual, limit });
    }
    Ok(Some((start, word)))
}

pub(super) fn next_word(bytes: &[u8], at: usize) -> Option<Cow<'_, str>> {
    next_word_with_end(bytes, at).map(|(_, word)| word)
}

pub(super) fn accepts_pronoun_object(
    haystack: &[u8],
    span: &Range<usize>,
    resolver: &ConstraintResolver,
) -> bool {
    crate::boundary::is_boundary_before(haystack, span.start)
        && crate::boundary::is_boundary_after(haystack, span.end)
        && normalized_token(haystack, span.clone())
            .is_some_and(|token| resolver.has_pronoun_object_contraction(&token))
}

pub(super) fn accepts_pronoun_topic(
    haystack: &[u8],
    span: &Range<usize>,
    resolver: &ConstraintResolver,
) -> bool {
    crate::boundary::is_boundary_before(haystack, span.start)
        && crate::boundary::is_boundary_after(haystack, span.end)
        && normalized_token(haystack, span.clone())
            .is_some_and(|token| resolver.has_pronoun_topic_contraction(&token))
}

pub(super) fn accepts_attributive_pronoun(
    haystack: &[u8],
    span: &Range<usize>,
    resolver: &ConstraintResolver,
) -> bool {
    crate::boundary::is_boundary_before(haystack, span.start)
        && crate::boundary::is_boundary_after(haystack, span.end)
        && next_word(haystack, span.end)
            .is_some_and(|next| resolver.has_independent_nominal_head(&next))
}

pub(super) fn connector_ni(host: &str) -> Option<&'static str> {
    static RULE: std::sync::LazyLock<&kfind_data::ParticleTransitionRule> =
        std::sync::LazyLock::new(|| {
            kfind_morph::EMBEDDED_RULES
                .as_ref()
                .expect("validated embedded rules")
                .particles
                .iter()
                .find(|r| r.id == "particle.connector-ni")
                .expect("enumeration particle")
        });
    let last = host.chars().next_back()?;
    Some(&RULE.forms[usize::from(!kfind_morph::has_final(last))])
}

pub(super) fn has_parallel_nominal(
    bytes: &[u8],
    token: Range<usize>,
    resolver: Option<&ConstraintResolver>,
) -> bool {
    for (direction, start) in [
        (Direction::Previous, token.start),
        (Direction::Next, token.end),
    ] {
        let mut at = start;
        let mut remaining = DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes;
        // 한글 한 음절은 초·중·종성 세 자모까지 펼쳐진다. 예비 탐색만
        // 분해 길이를 허용하고 실제 거리는 간격과 NFC 어절로 계산한다.
        let limit = remaining * 3;
        // 두 이형태가 공유하는 끝음절이 있는 쪽에서만 체언 경로를 조회한다.
        let window = match direction {
            Direction::Previous => &bytes[start.saturating_sub(limit)..start],
            Direction::Next => &bytes[start..bytes.len().min(start.saturating_add(limit))],
        };
        if memchr::memmem::find(window, "니".as_bytes()).is_none()
            && memchr::memmem::find(window, "니".as_bytes()).is_none()
        {
            continue;
        }
        while let Ok(Some(span)) = adjacent_token_span(bytes, at, direction, remaining) {
            let (gap, next) = match direction {
                Direction::Previous => (at - span.end, span.start),
                Direction::Next => (span.start - at, span.end),
            };
            let Some(word) = normalized_token(bytes, span) else {
                break;
            };
            let Some(rest) = remaining.checked_sub(gap + word.len()) else {
                break;
            };
            remaining = rest;
            at = next;
            // 사과니 배니, 공부니 운동이니, 노트북이니 전공 서적이니.
            for suffix in ["이니", "니"] {
                if let Some(host) = word.strip_suffix(suffix).filter(|s| !s.is_empty())
                    && connector_ni(host) == Some(suffix)
                    && resolver.is_none_or(|r| r.has_complete_nominal_surface(host))
                {
                    return true;
                }
            }
            if !resolver.is_some_and(|r| {
                r.has_whole_modifier_or_exact_nominal(&word)
                    || r.has_complete_nominal_surface(&word)
            }) {
                break;
            }
        }
    }
    false
}

pub(super) fn has_preceding_subject_or_topic(
    haystack: &[u8],
    at: usize,
    resolver: &ConstraintResolver,
) -> bool {
    let limit = at.saturating_sub(DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes);
    let mut before = at;
    while let Some((start, word)) = previous_word_with_start(haystack, before) {
        if start < limit {
            return false;
        }
        if resolver.has_subject_marked_nominal(&word) || resolver.has_topic_marked_nominal(&word) {
            return true;
        }
        if !resolver.has_exact_adverb_surface(&word) {
            return false;
        }
        before = start;
    }
    false
}

pub(super) fn has_following_final_predicate(
    haystack: &[u8],
    at: usize,
    resolver: &ConstraintResolver,
) -> bool {
    let limit = at.saturating_add(DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes);
    let mut before = at;
    while let Some((end, word)) = next_word_on_line(haystack, before) {
        if end > limit {
            return false;
        }
        if crate::boundary::is_sentence_end_after(haystack, end) {
            return resolver.has_independent_final_predicate(&word)
                || resolver.has_final_adjective_by_ending(&word);
        }
        if !resolver.has_exact_adverb_surface(&word) {
            return false;
        }
        before = end;
    }
    false
}

pub(super) fn next_word_with_end(bytes: &[u8], at: usize) -> Option<(usize, Cow<'_, str>)> {
    let span = adjacent_token_span(
        bytes,
        at,
        Direction::Next,
        DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes,
    )
    .ok()??;
    let separator = std::str::from_utf8(bytes.get(at..span.start)?).ok()?;
    if separator.is_empty() || !separator.chars().all(char::is_whitespace) {
        return None;
    }
    let end = span.end;
    normalized_token(bytes, span).map(|word| (end, word))
}

pub(super) fn next_word_on_line(bytes: &[u8], at: usize) -> Option<(usize, Cow<'_, str>)> {
    let (end, word) = next_word_with_end(bytes, at)?;
    (!bytes[at..end]
        .iter()
        .any(|byte| matches!(byte, b'\r' | b'\n')))
    .then_some((end, word))
}

pub(super) fn normalized_token(bytes: &[u8], span: Range<usize>) -> Option<Cow<'_, str>> {
    let token = std::str::from_utf8(bytes.get(span)?).ok()?;
    Some(normalize_token(token))
}

pub(super) fn normalize_token(token: &str) -> Cow<'_, str> {
    if token.as_bytes().first() == Some(&0xe1)
        && token
            .chars()
            .all(|ch| matches!(ch, '가'..='힣' | '\u{1100}'..='\u{11ff}'))
    {
        super::mixed::compose_tail(token)
    } else if crate::window::ascii_hangul_count(token).is_some() || is_nfc(token) {
        Cow::Borrowed(token)
    } else {
        Cow::Owned(token.nfc().collect())
    }
}

fn previous_character(bytes: &[u8], at: usize) -> Result<Option<(usize, char)>, ()> {
    if at == 0 {
        return Ok(None);
    }
    let mut start = at - 1;
    while start > at.saturating_sub(4) && is_utf8_continuation(bytes[start]) {
        start -= 1;
    }
    let text = std::str::from_utf8(bytes.get(start..at).ok_or(())?).map_err(|_| ())?;
    let mut characters = text.chars();
    let character = characters.next().ok_or(())?;
    if characters.next().is_some() {
        return Err(());
    }
    Ok(Some((start, character)))
}

fn next_character(bytes: &[u8], at: usize) -> Result<Option<(usize, char)>, ()> {
    let Some(&first) = bytes.get(at) else {
        return Ok(None);
    };
    let width = utf8_width(first).ok_or(())?;
    let end = at
        .checked_add(width)
        .filter(|&end| end <= bytes.len())
        .ok_or(())?;
    let text = std::str::from_utf8(&bytes[at..end]).map_err(|_| ())?;
    let character = text.chars().next().ok_or(())?;
    Ok(Some((end, character)))
}

fn utf8_width(first: u8) -> Option<usize> {
    match first {
        0x00..=0x7f => Some(1),
        0xc2..=0xdf => Some(2),
        0xe0..=0xef => Some(3),
        0xf0..=0xf4 => Some(4),
        _ => None,
    }
}

fn is_utf8_continuation(byte: u8) -> bool {
    byte & 0b1100_0000 == 0b1000_0000
}

#[cfg(test)]
mod tests {
    use super::{Direction, adjacent_token_span};

    #[test]
    fn parallel_nominal_budget_counts_normalized_neighbors_in_both_directions() {
        use unicode_normalization::UnicodeNormalization;
        for (current, neighbor) in [("가방이니", "모자니"), ("배니", "책이니")] {
            let limit = super::DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes - neighbor.len();
            for word in [
                neighbor.to_owned(),
                neighbor.nfd().collect(),
                neighbor.replace('니', "니"),
            ] {
                for (gap, expected) in [(limit, true), (limit + 1, false)] {
                    let spaces = " ".repeat(gap);
                    for text in [
                        format!("{current}{spaces}{word}"),
                        format!("{word}{spaces}{current}"),
                    ] {
                        let start = text.find(current).unwrap();
                        assert_eq!(
                            super::has_parallel_nominal(
                                text.as_bytes(),
                                start..start + current.len(),
                                None
                            ),
                            expected,
                            "{text:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn structural_slots_follow_token_boundaries_and_preparation_flags() {
        let resolver = super::ConstraintResolver::new(std::sync::Arc::new(
            super::super::tests::component_resource(),
        ));
        let graphs = super::PreparedExactTokenGraphs::default();
        let prepare = |copula, derived| super::StructuralPreparation {
            resolver: &resolver,
            node_limit: 4096,
            include_nominal_copula: copula,
            include_nominal_derivation_predicate: derived,
            prepared_exact_tokens: &graphs,
        };
        let mut cache = super::StructuralCache::default();
        let text = "학교 권한".as_bytes();
        for copula in [false, true] {
            for derived in [false, true] {
                let window = cache
                    .prepare(text, &(0..6), prepare(copula, derived), &[])
                    .unwrap();
                assert_eq!(window.current.normalized(), "학교");
                let slots = &cache.structural.as_ref().unwrap().windows;
                assert!(
                    slots[usize::from(copula)][usize::from(derived)]
                        .get()
                        .is_some()
                );
            }
        }
        // 같은 지정사 조건에서만 파생 그래프를 재사용한다.
        for copula in [false, true] {
            let derived = cache
                .prepare(text, &(0..6), prepare(copula, true), &[])
                .unwrap()
                .prepared
                .clone();
            let next = cache
                .prepare(text, &(0..6), prepare(copula, false), &[])
                .unwrap();
            assert!(std::sync::Arc::ptr_eq(&derived, &next.prepared));
        }
        let next = cache
            .prepare(text, &(7..13), prepare(false, false), &[])
            .unwrap();
        assert_eq!(next.current.normalized(), "권한");
        let slots = &cache.structural.as_ref().unwrap().windows;
        assert_eq!(
            slots
                .iter()
                .flatten()
                .filter(|slot| slot.get().is_some())
                .count(),
            1
        );
        cache.clear_windows();
        assert!(
            cache
                .structural
                .as_ref()
                .unwrap()
                .windows
                .iter()
                .flatten()
                .all(|slot| slot.get().is_none())
        );
    }

    #[test]
    fn prepared_context_reuses_equal_bytes_only_under_the_same_constraints() {
        let text = "길 길";
        let copy = text.to_owned();
        let key = super::ContextKey {
            raw_context: text.as_bytes(),
            current: 0..3,
            node_limit: 1,
            include_nominal_copula: false,
            include_nominal_derivation_predicate: false,
        };
        let mut cache = super::PreparedStructuralContextCache::default();
        // 노드 한도에서 분석을 만들지 못한 결과도 같은 조건에 한해 재사용한다.
        cache.insert(key, None);
        let mut probe = super::ContextKey {
            raw_context: copy.as_bytes(),
            current: 0..3,
            node_limit: 1,
            include_nominal_copula: false,
            include_nominal_derivation_predicate: false,
        };
        assert!(matches!(cache.get(&probe), Some(None)));
        probe.current = 4..7;
        assert!(!cache.contains_key(&probe));
        probe.current = 0..3;
        probe.node_limit = 2;
        assert!(!cache.contains_key(&probe));
        probe.node_limit = 1;
        probe.include_nominal_copula = true;
        assert!(!cache.contains_key(&probe));
        probe.include_nominal_copula = false;
        probe.include_nominal_derivation_predicate = true;
        assert!(!cache.contains_key(&probe));
        probe.include_nominal_derivation_predicate = false;
        probe.raw_context = "길 눈".as_bytes();
        assert!(!cache.contains_key(&probe));
    }

    #[test]
    fn connective_cache_scopes_misses_to_one_program_and_anchor() {
        let mut cache = super::StructuralCache::default();
        let mut program = super::super::ProgramRef {
            atom_index: 0,
            program_index: 0,
            policy: Default::default(),
        };
        let text = "걸어다녔다";
        let anchor = "걸어".len();
        assert_eq!(
            cache.connective_ending(&program, text, anchor, || None),
            None
        );
        assert_eq!(
            cache.connective_ending(&program, text, anchor, || panic!("repeated miss")),
            None
        );
        program.program_index += 1;
        let rule = Some("structural.compound-verb");
        assert_eq!(
            cache.connective_ending(&program, text, anchor, || rule),
            rule
        );
        assert_eq!(
            cache.connective_ending(&program, text, anchor, || panic!("repeated hit")),
            rule
        );
        assert_eq!(
            cache.connective_ending(&program, text, "걸".len(), || None),
            None
        );
        program.atom_index += 1;
        assert_eq!(
            cache.connective_ending(&program, text, anchor, || None),
            None
        );
        let unique = (0..=super::MAX_PREPARED_CONTEXT_CACHE_ENTRIES)
            .map(|i| format!("{text}{i}"))
            .collect::<Vec<_>>();
        for token in &unique {
            assert_eq!(
                cache.connective_ending(&program, token, anchor, || rule),
                rule
            );
        }
        assert_eq!(
            cache.connective_endings.len(),
            super::MAX_PREPARED_CONTEXT_CACHE_ENTRIES
        );
    }

    #[test]
    fn neighbors_keep_raw_coordinates_across_normalization() {
        use unicode_normalization::UnicodeNormalization;
        for count in [28, 29, 64] {
            let word = "각".repeat(count);
            for raw in [
                word.clone(),
                word.nfd().collect(),
                format!("각{}", word[3..].nfd().collect::<String>()),
            ] {
                for gap in [" ", ", "] {
                    let text = format!("!{raw}{gap}건{gap}{raw}!");
                    let left = 1 + raw.len() + gap.len();
                    let right = left + "건".len();
                    let previous =
                        adjacent_token_span(text.as_bytes(), left, Direction::Previous, 256)
                            .unwrap();
                    let next =
                        adjacent_token_span(text.as_bytes(), right, Direction::Next, 256).unwrap();
                    assert_eq!(previous, Some(1..1 + raw.len()));
                    assert_eq!(next, Some(right + gap.len()..text.len() - 1));
                }
            }
        }
    }

    #[test]
    fn only_same_sentence_tokens_enter_structural_context() {
        for (separator, expected) in [
            (" ", true),
            (", ", true),
            ("?” ", false),
            (". ", false),
            ("！ ", false),
            ("\n", false),
        ] {
            let text = format!("안{separator}잠");
            let first_end = "안".len();
            let last_start = first_end + separator.len();
            let previous =
                adjacent_token_span(text.as_bytes(), last_start, Direction::Previous, 64).unwrap();
            let next =
                adjacent_token_span(text.as_bytes(), first_end, Direction::Next, 64).unwrap();
            assert_eq!(previous, expected.then_some(0..first_end), "{text}");
            assert_eq!(next, expected.then_some(last_start..text.len()), "{text}");
        }
    }
}
