//! Optional, query-conditioned recovery of nonstandard source text.

mod aspiration;
mod competition;
use competition::{NominalPolicy, SourceEvidence};
#[cfg(feature = "contextual-evidence")]
mod contextual;
#[cfg(feature = "contextual-evidence")]
pub(crate) use contextual::{PrecisionEvidence, PrecisionObservation, PrecisionObservations};
mod coordinates;
mod dubeolsik;
mod particles;
mod plan;
mod reuse;
mod spacing;
mod surface;
mod trace;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use kfind_data::ComponentResource;
use kfind_morph::{CoarsePos, ConstraintResolver, Judgment};
use kfind_query::{BoundaryPolicy, PhraseMatch, VerifiedSpan};

use self::coordinates::RecoveredWindow;
use self::plan::{RecoveryBranch, RobustPlan};
use self::reuse::VerificationReuse;
use self::spacing::WordBreak;
use self::trace::RecoveryTrace;
pub use self::trace::{RecoveryTraceEvent, RecoveryTraceStage};
use crate::boundary::{is_boundary_after, is_boundary_before};
use crate::window::AnalysisWindowRef;
use crate::{AnalysisWindowError, AnchorBuildError, DEFAULT_ANALYSIS_WINDOW_LIMITS, MorphMatcher};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RobustnessPolicy {
    #[default]
    Off,
    Exploratory,
    HighRecall,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RecoveryRule {
    InsertWordSpace,
    RemoveInternalSpace,
    NegativeCopulaConditional,
    PredicateEndingHarmony,
    RepairParticleAllomorph,
    OeAdnominalVowelConfusion,
    WiPastContraction,
    CollapseRepeatedSyllable,
    RepeatedCopulaEnding,
    CollapseLengthenedVowel,
    TransposeAdjacentSyllables,
    RemoveIntrusivePunctuation,
    ReplaceJamo,
    InsertJamo,
    RemoveJamo,
    DubeolsikMissingKey,
    DubeolsikDuplicateKey,
    DubeolsikExtraKey,
    DubeolsikSubstituteKey,
    DubeolsikTransposeKeys,
    RegionalPoliteEnding,
    DubeolsikRepeatedEndingKeys,
    AspiratedPredicateEnding,
    ChangeTwoJamo,
    IrregularBieupEnding,
    RegularizedBieupPast,
    RieulFormal,
    RieulFormalVowel,
    NameAlternative,
    ConjunctiveVowel,
    RestoreRepeatedSyllable,
    RemoveEchoSyllable,
}

impl RecoveryRule {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::InsertWordSpace => "spacing-merge.insert-word-space",
            Self::RemoveInternalSpace => "spacing-split.remove-internal-space",
            Self::NegativeCopulaConditional => "nonstandard-morphology.negative-copula-conditional",
            Self::PredicateEndingHarmony => "nonstandard-morphology.predicate-ending-harmony",
            Self::RepairParticleAllomorph => "nonstandard-morphology.particle-allomorph",
            Self::OeAdnominalVowelConfusion => "orthographic-confusion.oe-adnominal-vowel",
            Self::WiPastContraction => "orthographic-confusion.wi-past-contraction",
            Self::CollapseRepeatedSyllable => "repetition.collapse-repeated-syllable",
            Self::RepeatedCopulaEnding => "repetition.copula-ending",
            Self::CollapseLengthenedVowel => "repetition.collapse-lengthened-vowel",
            Self::TransposeAdjacentSyllables => "hangul-typo.transpose-adjacent-syllables",
            Self::RemoveIntrusivePunctuation => "punctuation-intrusion.remove-internal-separator",
            Self::ReplaceJamo => "hangul-typo.replace-jamo",
            Self::InsertJamo => "hangul-typo.insert-jamo",
            Self::RemoveJamo => "hangul-typo.remove-jamo",
            Self::DubeolsikMissingKey => "dubeolsik.missing-key",
            Self::DubeolsikDuplicateKey => "dubeolsik.duplicate-key",
            Self::DubeolsikExtraKey => "dubeolsik.extra-key",
            Self::DubeolsikSubstituteKey => "dubeolsik.substitute-key",
            Self::DubeolsikTransposeKeys => "dubeolsik.transpose-keys",
            Self::RegionalPoliteEnding => "regional-morphology.polite-ending",
            Self::DubeolsikRepeatedEndingKeys => "dubeolsik.repeated-ending-keys",
            Self::AspiratedPredicateEnding => "phonetic-spelling.aspirated-predicate-ending",
            Self::ChangeTwoJamo => "hangul-typo.change-two-jamo",
            Self::IrregularBieupEnding => "nonstandard-morphology.irregular-bieup-ending",
            Self::RegularizedBieupPast => "nonstandard-morphology.regularized-bieup-past",
            Self::RieulFormal => "nonstandard-morphology.rieul-formal",
            Self::RieulFormalVowel => "nonstandard-morphology.rieul-formal-vowel",
            Self::NameAlternative => "alternative.proper-name-particle",
            Self::ConjunctiveVowel => "alternative.conjunctive-vowel",
            Self::RestoreRepeatedSyllable => "repetition.restore-repeated-syllable",
            Self::RemoveEchoSyllable => "repetition.remove-echo-syllable",
        }
    }

    const fn edit_cost(self) -> u8 {
        match self {
            Self::ChangeTwoJamo
            | Self::IrregularBieupEnding
            | Self::RieulFormalVowel
            | Self::RegularizedBieupPast => 2,
            _ => 1,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecoveryEvidence {
    pub rule: RecoveryRule,
    pub supporting_rules: Vec<RecoveryRule>,
    pub edit_cost: u8,
    pub raw_window: Range<usize>,
    pub raw_edit: Range<usize>,
    pub analysis_edit: Range<usize>,
    pub analysis_input: String,
    pub analysis_match: PhraseMatch,
    pub verification: RecoveryVerification,
    pub contextual_incomplete: bool,
    pub raw_contextual_range: Option<Range<usize>>,
    #[cfg(feature = "contextual-evidence")]
    pub raw_construction: Option<crate::ContextualConstructionEvidence>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryVerification {
    Morphology,
    SyntaxPrecision,
    FramePrecision,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RobustMatch {
    pub matched: PhraseMatch,
    pub recovery: Option<RecoveryEvidence>,
}

#[derive(Debug, Default, Eq, PartialEq)]
pub struct RecoveryDiagnostics {
    pub anchor_hits: usize,
    pub verification_attempts: usize,
    pub window_rejections: usize,
    pub competing_surface_windows: usize,
    pub plan_limit_reached: bool,
    pub spacing_context_unavailable: bool,
    pub contextual_window_rejections: usize,
}

pub use crate::SearchStatus as RecoverySearchStatus;

#[derive(Debug)]
pub struct RecoverySearchReport {
    pub status: RecoverySearchStatus,
    pub diagnostics: RecoveryDiagnostics,
}

pub(crate) struct RecoveryWorkspace {
    remaining: usize,
    minimum_remaining: usize,
    exhausted: bool,
}

impl RecoveryWorkspace {
    pub(crate) fn new(bytes: usize) -> Self {
        Self {
            remaining: bytes,
            minimum_remaining: bytes,
            exhausted: false,
        }
    }

    pub(crate) fn exhausted(&self) -> bool {
        self.exhausted
    }

    pub(crate) fn reserved_from(&self, total: usize) -> usize {
        total - self.minimum_remaining
    }

    fn reserve(&mut self, bytes: usize) -> bool {
        if let Some(remaining) = self.remaining.checked_sub(bytes) {
            self.remaining = remaining;
            self.minimum_remaining = self.minimum_remaining.min(remaining);
            true
        } else {
            self.exhausted = true;
            false
        }
    }

    // The old payload is replaced in this batch. At most one replacement
    // coexists with its predecessor in the verifier's local scratch space.
    fn replace(&mut self, previous: usize, next: usize) -> bool {
        if next > previous {
            self.reserve(next - previous)
        } else {
            self.remaining += previous - next;
            true
        }
    }
}

struct RetainedRecoveries<'a> {
    matches: BTreeMap<(usize, usize), RobustMatch>,
    workspace: Option<&'a mut RecoveryWorkspace>,
}

#[cfg(test)]
mod workspace_tests {
    use super::RecoveryWorkspace;

    #[test]
    fn replacing_evidence_reuses_capacity_and_preserves_peak() {
        let mut workspace = RecoveryWorkspace::new(100);
        assert!(workspace.reserve(80));
        assert!(workspace.replace(60, 72));
        assert!(workspace.replace(72, 12));
        assert_eq!(workspace.reserved_from(100), 92);
        assert!(workspace.reserve(60));
        assert!(!workspace.reserve(9));
        assert!(workspace.exhausted());
    }
}

impl RetainedRecoveries<'_> {
    fn exhausted(&self) -> bool {
        self.workspace
            .as_ref()
            .is_some_and(|workspace| workspace.exhausted())
    }
}

/// Competition checks to disable in a recovery evaluation.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RecoveryAblation {
    pub attested_source: bool,
    pub local_standard: bool,
}

#[derive(Debug)]
pub struct RobustMatcher {
    allow_name_alternatives: bool,
    matcher: Arc<MorphMatcher>,
    recovery: RecoveryPlanState,
    resolver: Option<ConstraintResolver>,
}

#[derive(Debug)]
enum RecoveryPlanState {
    Skipped,
    Unsupported,
    Ready(RobustPlan),
    Failed(AnchorBuildError),
}

impl RecoveryPlanState {
    fn limit_reached(&self) -> bool {
        match self {
            Self::Ready(plan) => plan.limited,
            Self::Failed(
                AnchorBuildError::TooManyAnchors { .. } | AnchorBuildError::MemoryLimit { .. },
            ) => true,
            _ => false,
        }
    }
}

impl RobustMatcher {
    pub(crate) fn skips_recovery(&self) -> bool {
        matches!(self.recovery, RecoveryPlanState::Skipped)
    }

    pub(crate) fn has_recovery_anchor(&self, source: &[u8]) -> bool {
        if let RecoveryPlanState::Ready(plan) = &self.recovery
            && let Some(anchors) = &plan.anchors
        {
            return anchors.hits(source, 0).next().is_some();
        }
        false
    }

    pub fn new(
        matcher: impl Into<Arc<MorphMatcher>>,
        policy: RobustnessPolicy,
        component: Option<Arc<ComponentResource>>,
    ) -> Self {
        let matcher = matcher.into();
        let recovery = if policy != RobustnessPolicy::Off {
            match RobustPlan::compile(
                matcher.plan(),
                component.is_some(),
                component.is_some() || policy == RobustnessPolicy::HighRecall,
            ) {
                Ok(Some(plan)) => RecoveryPlanState::Ready(plan),
                Ok(None) => RecoveryPlanState::Unsupported,
                Err(error) => RecoveryPlanState::Failed(error),
            }
        } else {
            RecoveryPlanState::Skipped
        };
        Self {
            allow_name_alternatives: policy == RobustnessPolicy::HighRecall,
            matcher,
            recovery,
            resolver: component.map(ConstraintResolver::new),
        }
    }

    pub fn find_all(&self, input: &str) -> (Vec<RobustMatch>, RecoveryDiagnostics) {
        let (matches, report) = self.find_all_with_report(input);
        (matches, report.diagnostics)
    }

    /// Returns matches, recovery counters, and completion status for this input.
    pub fn find_all_with_report(&self, input: &str) -> (Vec<RobustMatch>, RecoverySearchReport) {
        let canonical = self.matcher.find_all_with_meta(input.as_bytes());
        self.find_with_canonical::<true, true>(input, canonical, &(), &|_| true)
    }

    pub(crate) fn find_all_with_structural_diagnostics(
        &self,
        input: &str,
        diagnostics: &crate::SearchDiagnostics,
        observe_status: &impl Fn(usize) -> bool,
    ) -> (Vec<RobustMatch>, RecoverySearchReport) {
        let mut canonical = Vec::new();
        self.matcher.visit_matches(
            input.as_bytes(),
            crate::morph::MatchMetadata::Provenance,
            diagnostics,
            |matched, _| {
                canonical.push(matched);
                true
            },
        );
        self.find_with_canonical::<true, true>(input, canonical, &(), observe_status)
    }

    /// Returns recovery availability before any source text is examined.
    #[must_use]
    pub fn initial_recovery_status(&self) -> RecoverySearchStatus {
        if self.recovery.limit_reached() {
            return RecoverySearchStatus::VerificationLimit;
        }
        match self.recovery {
            RecoveryPlanState::Unsupported => RecoverySearchStatus::Unsupported,
            RecoveryPlanState::Failed(_) => RecoverySearchStatus::Failed,
            RecoveryPlanState::Ready(_)
                if self.allow_name_alternatives && self.resolver.is_none() =>
            {
                RecoverySearchStatus::MissingResource
            }
            _ => RecoverySearchStatus::Complete,
        }
    }

    /// Returns the underlying error when the recovery searcher could not initialize.
    #[must_use]
    pub fn recovery_plan_error(&self) -> Option<&AnchorBuildError> {
        match &self.recovery {
            RecoveryPlanState::Failed(error) => Some(error),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn find_all_ablation(
        &self,
        input: &str,
        ablation: RecoveryAblation,
    ) -> (Vec<RobustMatch>, RecoveryDiagnostics) {
        let canonical = self.matcher.find_all_with_meta(input.as_bytes());
        let (matches, report) = match (ablation.attested_source, ablation.local_standard) {
            (false, false) => {
                self.find_with_canonical::<true, true>(input, canonical, &(), &|_| true)
            }
            (true, false) => {
                self.find_with_canonical::<false, true>(input, canonical, &(), &|_| true)
            }
            (false, true) => {
                self.find_with_canonical::<true, false>(input, canonical, &(), &|_| true)
            }
            (true, true) => {
                self.find_with_canonical::<false, false>(input, canonical, &(), &|_| true)
            }
        };
        (matches, report.diagnostics)
    }

    #[doc(hidden)]
    pub fn find_all_traced(
        &self,
        input: &str,
    ) -> (
        Vec<RobustMatch>,
        RecoveryDiagnostics,
        Vec<RecoveryTraceEvent>,
    ) {
        let canonical = self.matcher.find_all_with_meta(input.as_bytes());
        let trace = std::cell::RefCell::default();
        let (matches, report) =
            self.find_with_canonical::<true, true>(input, canonical, &trace, &|_| true);
        (matches, report.diagnostics, trace.into_inner())
    }

    #[doc(hidden)]
    pub fn recovery_anchor_count(&self) -> usize {
        match &self.recovery {
            RecoveryPlanState::Ready(plan) => plan.branch_ids.len(),
            _ => 0,
        }
    }

    #[doc(hidden)]
    pub fn recovery_program_count(&self) -> usize {
        match &self.recovery {
            RecoveryPlanState::Ready(plan) => {
                plan.branches.iter().map(|branches| branches.len()).sum()
            }
            _ => 0,
        }
    }

    #[must_use]
    pub fn plan(&self) -> &kfind_query::QueryPlan {
        self.matcher.plan()
    }

    pub(crate) fn standard(&self) -> &MorphMatcher {
        &self.matcher
    }

    /// Measures the unchanged canonical verifier for comparison with recovery diagnostics.
    pub fn canonical_work(&self, input: &str) -> crate::VerificationCounters {
        self.matcher.verification_counters(input.as_bytes())
    }

    pub(crate) fn search_atom_candidates(
        &self,
        input: &str,
        candidates: Vec<PhraseMatch>,
        observe_status: &impl Fn(usize) -> bool,
        workspace: &mut RecoveryWorkspace,
    ) -> (Vec<RobustMatch>, RecoverySearchReport) {
        self.find_with_recovery_workspace::<true, true>(
            input,
            candidates,
            &(),
            observe_status,
            Some(workspace),
        )
    }

    fn find_with_canonical<const CHECK_SOURCE: bool, const CHECK_LOCAL: bool>(
        &self,
        input: &str,
        canonical: Vec<PhraseMatch>,
        trace: &impl RecoveryTrace,
        observe_status: &impl Fn(usize) -> bool,
    ) -> (Vec<RobustMatch>, RecoverySearchReport) {
        self.find_with_recovery_workspace::<CHECK_SOURCE, CHECK_LOCAL>(
            input,
            canonical,
            trace,
            observe_status,
            None,
        )
    }

    fn find_with_recovery_workspace<const CHECK_SOURCE: bool, const CHECK_LOCAL: bool>(
        &self,
        input: &str,
        canonical: Vec<PhraseMatch>,
        trace: &impl RecoveryTrace,
        observe_status: &impl Fn(usize) -> bool,
        workspace: Option<&mut RecoveryWorkspace>,
    ) -> (Vec<RobustMatch>, RecoverySearchReport) {
        let matcher = &self.matcher;
        let mut status = self.initial_recovery_status();
        let mut diagnostics = RecoveryDiagnostics {
            plan_limit_reached: self.recovery.limit_reached(),
            ..RecoveryDiagnostics::default()
        };
        let mut recovered = RetainedRecoveries {
            matches: BTreeMap::new(),
            workspace,
        };
        let mut trailing_jamo_window_start = None;
        let mut predicate_variant_window_start = None;
        if let RecoveryPlanState::Ready(plan) = &self.recovery
            && let Some(anchors) = &plan.anchors
        {
            let standard = StandardSpans::new(&canonical);
            let component = self.resolver.as_ref().map(ConstraintResolver::resource);
            let source_resolver = self.resolver.as_ref().filter(|_| {
                CHECK_SOURCE
                    && (!plan.particle_keys.is_empty()
                        || plan.predicate_ending_variants
                        || plan.whole_transpositions
                        || plan.short_jamo)
            });
            let mut verification_reuse = VerificationReuse::default();
            if let Some(resolver) = &self.resolver {
                for matched in &canonical {
                    if recovered.exhausted() {
                        break;
                    }
                    let Some((window, gap)) =
                        spacing::particle_window(matcher, resolver, input, matched)
                    else {
                        continue;
                    };
                    let Ok(repair) = RecoveredWindow::new(&window, gap, "") else {
                        continue;
                    };
                    let site = RecoverySite {
                        anchor: &matched.span,
                        input,
                        trace,
                        component,
                        resolver: Some(resolver),
                    };
                    diagnostics.verification_attempts += 1;
                    let (matches, _) = verification_reuse.matches(matcher, &repair);
                    verify_repair::<CHECK_SOURCE>(
                        matcher,
                        &standard,
                        &site,
                        (&repair, matches, EditTarget::JoinedParticle),
                        RecoveryRule::RemoveInternalSpace,
                        None,
                        &mut recovered,
                    );
                }
            }
            let mut last_range = None;
            let mut evidence = SourceEvidence::default();
            for hit in anchors.hits(input.as_bytes(), 0) {
                if recovered.exhausted() {
                    break;
                }
                diagnostics.anchor_hits += 1;
                let site = RecoverySite {
                    anchor: &hit.span,
                    input,
                    trace,
                    component,
                    resolver: self.resolver.as_ref().filter(|_| CHECK_SOURCE),
                };
                site.record_anchor(RecoveryTraceStage::Anchor);
                let branches = &plan.branches[plan.branch_ids[hit.anchor_index]];
                let whole_standard = standard.token_contains(input, &hit.span);
                if whole_standard
                    && !branches
                        .iter()
                        .any(RecoveryBranch::may_return_inside_a_standard_token)
                {
                    site.record_anchor(RecoveryTraceStage::StandardCoverage);
                    continue;
                }
                let window = match AnalysisWindowRef::extract(
                    input.as_bytes(),
                    hit.span.clone(),
                    DEFAULT_ANALYSIS_WINDOW_LIMITS,
                ) {
                    Ok(window) => window,
                    Err(error) => {
                        diagnostics.window_rejections += 1;
                        let reason = match error {
                            AnalysisWindowError::RawBytes { .. }
                            | AnalysisWindowError::NormalizedScalars { .. } => {
                                RecoverySearchStatus::VerificationLimit
                            }
                            _ => RecoverySearchStatus::Partial,
                        };
                        if observe_status(hit.span.start) {
                            status = status.max(reason);
                        }
                        site.record_anchor(RecoveryTraceStage::WindowLimit);
                        continue;
                    }
                };
                let Some(anchor) = window.normalized_span(hit.span.clone()) else {
                    site.record_anchor(RecoveryTraceStage::AnchorProjection);
                    continue;
                };
                let raw = window.raw_span();
                if last_range.as_ref() != Some(&raw) {
                    last_range = Some(raw.clone());
                    evidence = SourceEvidence::default();
                }
                let mut competing_surface = false;
                let mut standard_local_surface = false;
                let mut competing_edit = false;
                let mut has_source_competitor = || {
                    competing_surface = *evidence.lexical_or_negative.get_or_init(|| {
                        if !CHECK_SOURCE {
                            return false;
                        }
                        let Some(resource) = component else {
                            return false;
                        };
                        matcher.has_attested_competing_surface(resource, window.normalized())
                            || source_resolver.is_some_and(|resolver| {
                                MorphMatcher::has_supported_negative_construction(
                                    input,
                                    window.normalized(),
                                    raw.end,
                                    resolver,
                                )
                            })
                    });
                    competing_surface
                };
                let mut verify = |edit: Range<usize>,
                                  replacement: &str,
                                  rule,
                                  word_break: Option<WordBreak>,
                                  target| {
                    let internal_offset = match target {
                        EditTarget::NominalParticle { stem_end }
                        | EditTarget::PredicateBoundary { stem_end } => Some(stem_end - edit.start),
                        _ => None,
                    };
                    let Ok(repair) = RecoveredWindow::for_edit(
                        &window,
                        edit.clone(),
                        replacement,
                        rule,
                        internal_offset,
                    ) else {
                        diagnostics.window_rejections += 1;
                        site.record_window(RecoveryTraceStage::EditedWindow, rule, &window, edit);
                        return;
                    };
                    diagnostics.verification_attempts += 1;
                    let (matches, reused) = verification_reuse.matches(matcher, &repair);
                    if reused {
                        site.record_window(
                            RecoveryTraceStage::ReusedVerification,
                            rule,
                            &window,
                            edit,
                        );
                    }
                    verify_repair::<CHECK_SOURCE>(
                        matcher,
                        &standard,
                        &site,
                        (&repair, matches, target),
                        rule,
                        word_break,
                        &mut recovered,
                    );
                };
                for branch in branches {
                    if whole_standard && !branch.may_return_inside_a_standard_token() {
                        continue;
                    }
                    match branch {
                        RecoveryBranch::BoundaryEdit => {
                            let text = window.normalized();
                            if plan.predicate_ending_variants
                                && anchor.start == 0
                                && predicate_variant_window_start != Some(hit.span.start)
                            {
                                predicate_variant_window_start = Some(hit.span.start);
                                let regional_ending = text
                                    .strip_suffix('유')
                                    .filter(|host| anchor.end <= host.len())
                                    .map(|host| {
                                        (
                                            host.len()..text.len(),
                                            "요",
                                            RecoveryRule::RegionalPoliteEnding,
                                        )
                                    });
                                let repeated_keys = dubeolsik::repeated_prefix_ranges(
                                    text, anchor.end,
                                )
                                .map(|edit| (edit, "", RecoveryRule::DubeolsikRepeatedEndingKeys));
                                for (edit, replacement, rule) in
                                    regional_ending.into_iter().chain(repeated_keys)
                                {
                                    if has_source_competitor() {
                                        site.record_window(
                                            RecoveryTraceStage::AttestedSourceCompetition,
                                            rule,
                                            &window,
                                            edit,
                                        );
                                    } else {
                                        verify(
                                            edit,
                                            replacement,
                                            rule,
                                            None,
                                            EditTarget::PredicateEnding,
                                        );
                                    }
                                }
                                if component.is_some() {
                                    dubeolsik::extra_ending_keys(
                                        text,
                                        anchor.end,
                                        |edit, replacement, rule| {
                                            if has_source_competitor()
                                                || source_resolver.is_some_and(|resolver| {
                                                    evidence.supports_form(
                                                        resolver,
                                                        text,
                                                        NominalPolicy::OptionalParticles,
                                                    )
                                                })
                                            {
                                                site.record_window(
                                                    RecoveryTraceStage::AttestedSourceCompetition,
                                                    rule,
                                                    &window,
                                                    edit,
                                                );
                                                false
                                            } else {
                                                verify(
                                                    edit,
                                                    replacement,
                                                    rule,
                                                    None,
                                                    EditTarget::PredicateEnding,
                                                );
                                                true
                                            }
                                        },
                                    );
                                }
                            }
                            if anchor.start == 0
                                && trailing_jamo_window_start != Some(hit.span.start)
                                && let Some(edit) = surface::trailing_compatibility_jamo(text)
                                    .or_else(|| {
                                        plan.predicate_ending_variants
                                            .then(|| surface::internal_jamo_run(text))
                                            .flatten()
                                    })
                            {
                                trailing_jamo_window_start = Some(hit.span.start);
                                if edit.len() == 'ㄱ'.len_utf8() {
                                    verify(
                                        edit,
                                        "",
                                        RecoveryRule::RemoveJamo,
                                        None,
                                        EditTarget::Match,
                                    );
                                } else if plan.predicate_ending_variants {
                                    let separator = if edit.end == text.len() { "" } else { " " };
                                    verify(
                                        edit,
                                        separator,
                                        RecoveryRule::RemoveJamo,
                                        None,
                                        EditTarget::PredicateEnding,
                                    );
                                }
                            }
                            if standard.overlaps(&hit.span) {
                                site.record_anchor(RecoveryTraceStage::StandardOverlap);
                                continue;
                            }
                            let Some(resolver) = self.resolver.as_ref() else {
                                diagnostics.spacing_context_unavailable = true;
                                if observe_status(hit.span.start) {
                                    status = status.max(RecoverySearchStatus::MissingResource);
                                }
                                site.record_anchor(RecoveryTraceStage::MissingComponent);
                                continue;
                            };
                            let cuts_after = text[anchor.end..]
                                .char_indices()
                                .map(|(offset, _)| anchor.end + offset);
                            for cut in std::iter::once(anchor.start).chain(cuts_after) {
                                if let Some(word_break) =
                                    WordBreak::new(resolver, text, cut, cut == anchor.start)
                                {
                                    if has_source_competitor()
                                        || (CHECK_SOURCE
                                            && word_break.crosses_inflection(
                                                text,
                                                resolver,
                                                matcher.particle_verifier(),
                                            ))
                                    {
                                        site.record_window(
                                            RecoveryTraceStage::AttestedSourceCompetition,
                                            RecoveryRule::InsertWordSpace,
                                            &window,
                                            cut..cut,
                                        );
                                        break;
                                    }
                                    verify(
                                        cut..cut,
                                        " ",
                                        RecoveryRule::InsertWordSpace,
                                        Some(word_break),
                                        EditTarget::Match,
                                    );
                                }
                            }
                        }
                        RecoveryBranch::ShortPast(syllable) => {
                            if anchor.end < window.normalized().len()
                                && (anchor.start == 0
                                    || (component.is_some()
                                        // A vowel connective cannot end in a coda.
                                        && !window.normalized()[..anchor.start].ends_with(kfind_morph::has_final)
                                        && matcher.plan().atoms[0].analyses.iter().any(
                                            |analysis| {
                                                analysis.fine_pos
                                                    == kfind_morph::FinePos::AuxiliaryVerb
                                            },
                                        )))
                                && !has_source_competitor()
                            {
                                verify(
                                    anchor.clone(),
                                    syllable.encode_utf8(&mut [0; 4]),
                                    RecoveryRule::ReplaceJamo,
                                    None,
                                    EditTarget::ShortPast,
                                );
                            }
                        }
                        RecoveryBranch::Edit(edit) => {
                            let start = anchor.start + edit.offset;
                            if matches!(
                                edit.rule,
                                RecoveryRule::RegularizedBieupPast
                                    | RecoveryRule::WiPastContraction
                            ) {
                                if anchor.start != 0
                                    || (edit.rule == RecoveryRule::RegularizedBieupPast
                                        && component.is_none())
                                {
                                    continue;
                                }
                                if has_source_competitor()
                                    || (edit.rule == RecoveryRule::WiPastContraction
                                        && source_resolver.is_some_and(|resolver| {
                                            resolver.has_yeo_past_family(
                                                window.normalized(),
                                                &window.normalized()[anchor.clone()],
                                            )
                                        }))
                                {
                                    site.record_window(
                                        RecoveryTraceStage::AttestedSourceCompetition,
                                        edit.rule,
                                        &window,
                                        start..start + edit.observed_bytes,
                                    );
                                    continue;
                                }
                            }
                            if edit.rule == RecoveryRule::RemoveInternalSpace
                                && component.is_some_and(|resource| {
                                    let text = window.normalized();
                                    spacing::has_separate_marked_nominal(
                                        matcher,
                                        resource,
                                        &text[..start],
                                        &text[start + edit.observed_bytes..],
                                    )
                                })
                            {
                                site.record_window(
                                    RecoveryTraceStage::SeparateMarkedNominal,
                                    edit.rule,
                                    &window,
                                    start..start + edit.observed_bytes,
                                );
                                continue;
                            }
                            verify(
                                start..start + edit.observed_bytes,
                                &edit.replacement,
                                edit.rule,
                                None,
                                EditTarget::Match,
                            );
                        }
                        RecoveryBranch::ShortJamo { canonical, rule } => {
                            if anchor.start != 0 {
                                continue;
                            }
                            let text = window.normalized();
                            if has_source_competitor()
                                || source_resolver.is_some_and(|resolver| {
                                    evidence.supports_form(
                                        resolver,
                                        text,
                                        NominalPolicy::OptionalParticles,
                                    ) || component.is_some_and(|resource| {
                                        surface::has_uninflected_competitor(resource, text)
                                    })
                                })
                            {
                                site.record_window(
                                    RecoveryTraceStage::AttestedSourceCompetition,
                                    *rule,
                                    &window,
                                    anchor.clone(),
                                );
                                continue;
                            }
                            verify(
                                anchor.clone(),
                                canonical.encode_utf8(&mut [0; 4]),
                                *rule,
                                None,
                                EditTarget::Match,
                            );
                        }
                        RecoveryBranch::RieulFormal { formal, vowel_edit } => {
                            if anchor.start != 0 {
                                continue;
                            }
                            let Some(resolver) = self.resolver.as_ref() else {
                                if observe_status(hit.span.start) {
                                    status = status.max(RecoverySearchStatus::MissingResource);
                                }
                                continue;
                            };
                            let text = window.normalized();
                            let end = anchor.end - '니'.len_utf8();
                            let edit = end - 2 * formal.len_utf8()..end;
                            let rule = if *vowel_edit {
                                RecoveryRule::RieulFormalVowel
                            } else {
                                RecoveryRule::RieulFormal
                            };
                            if has_source_competitor()
                                || (*vowel_edit
                                    && evidence.supports_form(
                                        resolver,
                                        text,
                                        NominalPolicy::VerifiedParticles,
                                    ))
                                || surface::has_uninflected_competitor(resolver.resource(), text)
                            {
                                site.record_window(
                                    RecoveryTraceStage::AttestedSourceCompetition,
                                    rule,
                                    &window,
                                    edit,
                                );
                                continue;
                            }
                            verify(
                                edit,
                                formal.encode_utf8(&mut [0; 4]),
                                rule,
                                None,
                                EditTarget::Formal,
                            );
                        }
                        RecoveryBranch::WholeTransposition(replacement) => {
                            if anchor.start != 0 {
                                continue;
                            }
                            if component.is_none() {
                                if observe_status(hit.span.start) {
                                    status = status.max(RecoverySearchStatus::MissingResource);
                                }
                                continue;
                            }
                            let text = window.normalized();
                            let rule = RecoveryRule::DubeolsikTransposeKeys;
                            if has_source_competitor()
                                || source_resolver.is_some_and(|resolver| {
                                    evidence.supports_form(
                                        resolver,
                                        text,
                                        NominalPolicy::OptionalParticles,
                                    )
                                })
                            {
                                site.record_window(
                                    RecoveryTraceStage::AttestedSourceCompetition,
                                    rule,
                                    &window,
                                    anchor.clone(),
                                );
                            } else {
                                verify(anchor.clone(), replacement, rule, None, EditTarget::Match);
                            }
                        }
                        RecoveryBranch::AspiratedEnding(standard_final)
                        | RecoveryBranch::IrregularBieupEnding(standard_final) => {
                            if anchor.start != 0 {
                                continue;
                            }
                            let text = window.normalized();
                            let (stem_end, standard_ending, rule) =
                                if matches!(branch, RecoveryBranch::IrregularBieupEnding(_)) {
                                    (
                                        anchor.end - '웁'.len_utf8(),
                                        '습',
                                        RecoveryRule::IrregularBieupEnding,
                                    )
                                } else {
                                    let Some(ending) = text[anchor.end..]
                                        .chars()
                                        .next()
                                        .and_then(aspiration::standard_ending)
                                    else {
                                        continue;
                                    };
                                    (anchor.end, ending, RecoveryRule::AspiratedPredicateEnding)
                                };
                            if component.is_none() {
                                if observe_status(hit.span.start) {
                                    status = status.max(RecoverySearchStatus::MissingResource);
                                }
                                continue;
                            }
                            let edit = stem_end - standard_final.len_utf8()
                                ..stem_end + standard_ending.len_utf8();
                            if has_source_competitor()
                                || source_resolver.is_some_and(|resolver| {
                                    evidence.supports_form(
                                        resolver,
                                        text,
                                        NominalPolicy::VerifiedParticles,
                                    )
                                })
                            {
                                site.record_window(
                                    RecoveryTraceStage::AttestedSourceCompetition,
                                    rule,
                                    &window,
                                    edit,
                                );
                                continue;
                            }
                            let mut replacement = String::new();
                            replacement.push(*standard_final);
                            replacement.push(standard_ending);
                            verify(
                                edit,
                                &replacement,
                                rule,
                                None,
                                EditTarget::PredicateBoundary { stem_end },
                            );
                        }
                        RecoveryBranch::ParticleTail => {
                            if standard.contains_span(&window.raw_span()) {
                                continue;
                            }
                            if let Some(resolver) = source_resolver
                                && let Some((edit, replacement)) = particles::repeated_copula_ending(
                                    window.normalized(),
                                    &anchor,
                                    resolver,
                                )
                                && !has_source_competitor()
                            {
                                verify(
                                    edit,
                                    replacement,
                                    RecoveryRule::RepeatedCopulaEnding,
                                    None,
                                    EditTarget::CopulaEnding {
                                        stem_end: anchor.end,
                                    },
                                );
                            }
                            particles::repair_particle(
                                matcher,
                                window.normalized(),
                                &anchor,
                                &plan.particle_keys,
                                source_resolver,
                                |edit, replacement, rule| {
                                    if has_source_competitor()
                                        || source_resolver.is_some_and(|resolver| {
                                            competition::comitative_compound(
                                                matcher,
                                                resolver,
                                                window.normalized(),
                                                anchor.end,
                                                &input[raw.end..],
                                            )
                                        })
                                    {
                                        site.record_window(
                                            RecoveryTraceStage::AttestedSourceCompetition,
                                            rule,
                                            &window,
                                            edit,
                                        );
                                    } else {
                                        verify(edit, replacement, rule, None, EditTarget::Match);
                                    }
                                },
                            );
                        }
                        RecoveryBranch::Local(branch) => {
                            if !plan.particle_keys.is_empty()
                                && let Some(resolver) = self.resolver.as_ref()
                                && let Some((edit, replacement, rule)) = branch.repeated_nominal(
                                    window.normalized(),
                                    &anchor,
                                    matcher,
                                    resolver,
                                )
                                && !has_source_competitor()
                                && !evidence.supports_form(
                                    resolver,
                                    window.normalized(),
                                    NominalPolicy::VerifiedParticles,
                                )
                            {
                                verify(
                                    edit,
                                    replacement,
                                    rule,
                                    None,
                                    EditTarget::RepeatedNoun {
                                        stem_end: branch.canonical_len(),
                                    },
                                );
                            }
                            branch.repairs(
                                window.normalized(),
                                &anchor,
                                |edit, replacement, rule| {
                                    if rule == RecoveryRule::ChangeTwoJamo && component.is_none() {
                                        if observe_status(hit.span.start) {
                                            status =
                                                status.max(RecoverySearchStatus::MissingResource);
                                        }
                                        site.record_window(
                                            RecoveryTraceStage::MissingComponent,
                                            rule,
                                            &window,
                                            edit,
                                        );
                                        return;
                                    }
                                    let source_competitor = has_source_competitor()
                                        || (rule == RecoveryRule::ReplaceJamo
                                            && edit.end == window.normalized().len()
                                            && source_resolver.is_some_and(|resolver| {
                                                competition::comitative_correction(
                                                    matcher,
                                                    resolver,
                                                    window.normalized(),
                                                    edit.start,
                                                    replacement,
                                                    &input[raw.end..],
                                                )
                                            }));
                                    let copula_boundary = !source_competitor
                                        && CHECK_SOURCE
                                        && rule == RecoveryRule::CollapseRepeatedSyllable
                                        && component.is_some_and(|resource| {
                                            surface::has_nominal_copula_boundary(
                                                resource,
                                                window.normalized(),
                                                edit.start + replacement.len(),
                                            )
                                        });
                                    let modifier = !source_competitor
                                        && CHECK_SOURCE
                                        && rule == RecoveryRule::RemoveJamo
                                        && &window.normalized()[edit.end..] == "는"
                                        && *evidence.verb_modifier.get_or_init(|| {
                                            self.resolver.as_ref().is_some_and(|resolver| {
                                                resolver.has_verb_adnominal_analysis(
                                                    window.normalized(),
                                                )
                                            })
                                        });
                                    competing_edit |= copula_boundary || modifier;
                                    let alternative = if source_competitor {
                                        self.resolver.as_ref().and_then(|resolver| {
                                            branch.alternative(
                                                matcher,
                                                resolver,
                                                window.normalized(),
                                                &edit,
                                                rule,
                                                self.allow_name_alternatives,
                                            )
                                        })
                                    } else {
                                        None
                                    };
                                    if (source_competitor && alternative.is_none())
                                        || copula_boundary
                                        || modifier
                                    {
                                        site.record_window(
                                            RecoveryTraceStage::AttestedSourceCompetition,
                                            rule,
                                            &window,
                                            edit,
                                        );
                                    } else if *evidence.local_match.get_or_init(|| {
                                        let raw = window.normalized();
                                        CHECK_LOCAL
                                            && matcher.find_span_at(raw.as_bytes(), 0)
                                                == Some(0..raw.len())
                                    }) {
                                        standard_local_surface = true;
                                        site.record_window(
                                            RecoveryTraceStage::LocalStandardCompetition,
                                            rule,
                                            &window,
                                            edit,
                                        );
                                    } else {
                                        if let Some(target) = alternative {
                                            verify(edit, replacement, rule, None, target);
                                            return;
                                        }
                                        if anchor.start == 0
                                            && matches!(
                                                rule,
                                                RecoveryRule::InsertJamo | RecoveryRule::RemoveJamo
                                            )
                                            && let Some(nominal) = branch.final_syllable_host()
                                            && let Some(resolver) = self.resolver.as_ref()
                                            && let Some(pair) =
                                                particles::changed_coda_particle::<CHECK_SOURCE>(
                                                    matcher,
                                                    resolver,
                                                    window.normalized(),
                                                    nominal,
                                                )
                                        {
                                            verify(
                                                edit.start..window.normalized().len(),
                                                &pair,
                                                RecoveryRule::ChangeTwoJamo,
                                                None,
                                                EditTarget::NominalParticle {
                                                    stem_end: nominal.len(),
                                                },
                                            );
                                        }
                                        verify(edit, replacement, rule, None, EditTarget::Match);
                                    }
                                },
                            );
                        }
                    }
                }
                diagnostics.competing_surface_windows +=
                    usize::from(competing_surface || standard_local_surface || competing_edit);
            }
        }

        if recovered.exhausted() {
            return (
                Vec::new(),
                RecoverySearchReport {
                    status,
                    diagnostics,
                },
            );
        }
        let mut matches: Vec<_> = canonical
            .into_iter()
            .map(|matched| RobustMatch {
                matched,
                recovery: None,
            })
            .chain(recovered.matches.into_values())
            .collect();
        matches.sort_unstable_by_key(|result| (result.matched.span.start, result.matched.span.end));
        (
            matches,
            RecoverySearchReport {
                status,
                diagnostics,
            },
        )
    }
}

struct RecoverySite<'a, T> {
    anchor: &'a Range<usize>,
    input: &'a str,
    trace: &'a T,
    component: Option<&'a ComponentResource>,
    resolver: Option<&'a ConstraintResolver>,
}

impl<T: RecoveryTrace> RecoverySite<'_, T> {
    fn supports_nominal_copula_edit<const CHECK_SOURCE: bool>(
        &self,
        matcher: &MorphMatcher,
        repair: &RecoveredWindow<'_>,
        matched: &PhraseMatch,
        edit: &Range<usize>,
    ) -> bool {
        let Some(resource) = self.component else {
            return false;
        };
        let span = &matched.span;
        // A syllable-to-syllable edit preserves the byte boundary before the copula.
        span.start == 0
            && edit.end <= span.end
            && repair.source().get(span.end..) == repair.analysis().get(span.end..)
            && matched.atoms.iter().any(|atom| {
                atom.core == *span
                    && atom.origins.iter().any(|origin| {
                        let analysis =
                            &matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)];
                        matches!(
                            analysis.coarse_pos,
                            CoarsePos::Noun | CoarsePos::Pronoun | CoarsePos::Numeral
                        )
                    })
            })
            && repair.analysis()[span.clone()]
                .chars()
                .next_back()
                .is_some_and(|last| {
                    kfind_morph::verify_copula_surface_after_nominal(
                        last,
                        &repair.analysis()[span.end..],
                    )
                })
            && (!CHECK_SOURCE
                || !surface::has_nominal_copula_boundary(resource, repair.source(), span.end))
    }

    fn record_anchor(&self, stage: RecoveryTraceStage) {
        self.trace
            .record(|| RecoveryTraceEvent::new(self.anchor, stage));
    }

    fn record_window(
        &self,
        stage: RecoveryTraceStage,
        rule: RecoveryRule,
        window: &AnalysisWindowRef<'_>,
        edit: Range<usize>,
    ) {
        self.trace.record(|| RecoveryTraceEvent {
            rule: Some(rule),
            raw_window: Some(window.raw_span()),
            raw_edit: window.original_span(edit),
            ..RecoveryTraceEvent::new(self.anchor, stage)
        });
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum EditTarget {
    ShortPast,
    JoinedParticle,
    Conjunction,
    CopulaEnding { stem_end: usize },
    Formal,
    MarkedNoun { stem_end: usize },
    RepeatedNoun { stem_end: usize },
    Match,
    PredicateEnding,
    NominalParticle { stem_end: usize },
    PredicateBoundary { stem_end: usize },
}

fn verify_repair<const CHECK_SOURCE: bool>(
    matcher: &MorphMatcher,
    standard: &StandardSpans<'_>,
    site: &RecoverySite<'_, impl RecoveryTrace>,
    verification: (&RecoveredWindow<'_>, &[PhraseMatch], EditTarget),
    rule: RecoveryRule,
    word_break: Option<WordBreak>,
    recovered: &mut RetainedRecoveries<'_>,
) {
    if recovered.exhausted() {
        return;
    }
    let (repair, analysis_matches, target) = verification;
    let edit = repair.analysis_edit();
    let record = |stage, candidate: Option<&Range<usize>>| {
        site.trace.record(|| RecoveryTraceEvent {
            rule: Some(rule),
            raw_window: Some(repair.raw_window()),
            raw_edit: Some(repair.raw_edit()),
            raw_candidate: candidate.cloned(),
            analysis_input: Some(repair.analysis().to_owned()),
            ..RecoveryTraceEvent::new(site.anchor, stage)
        });
    };
    if analysis_matches.is_empty() {
        record(RecoveryTraceStage::QueryMatch, None);
    } else if rule == RecoveryRule::ChangeTwoJamo
        && site.resolver.is_some_and(|resolver| {
            matches!(
                resolver.shared_derivation(repair.source(), repair.analysis(), edit.end),
                Judgment::Satisfied(_)
            )
        })
    {
        record(RecoveryTraceStage::AttestedSourceCompetition, None);
        return;
    }
    for analysis_match in analysis_matches {
        let span = &analysis_match.span;
        let uses_edit = match (target, rule) {
            (EditTarget::ShortPast, _) if edit.start > 0 => {
                span == &(edit.start..repair.analysis().len())
                    && analysis_match.atoms.iter().any(|atom| {
                        atom.core == edit
                            && atom.origins.iter().any(|origin| {
                                let analysis = &matcher.plan().atoms[0].analyses
                                    [usize::from(origin.analysis_index)];
                                analysis.fine_pos == kfind_morph::FinePos::AuxiliaryVerb
                                    && site.resolver.is_some_and(|resolver| {
                                        resolver.has_verb_auxiliary_pair(
                                            &repair.analysis()[..span.start],
                                            &repair.analysis()[span.clone()],
                                            &analysis.lemma,
                                        )
                                    })
                            })
                    })
            }
            (EditTarget::ShortPast, _) if span.end < repair.analysis().len() => {
                span.start == 0
                    && edit.end < span.end
                    && site.resolver.is_some_and(|resolver| {
                        matches!(
                            WordBreak::new(resolver, repair.analysis(), span.end, false),
                            Some(WordBreak::AfterAdnominal)
                        ) && WordBreak::AfterAdnominal.supports(
                            matcher.plan(),
                            analysis_match,
                            &(span.end..span.end),
                        )
                    })
            }
            (EditTarget::JoinedParticle, _) => {
                span == &(0..repair.analysis().len())
                    && analysis_match
                        .atoms
                        .iter()
                        .any(|atom| atom.core.end <= edit.start && atom.token == *span)
            }
            (EditTarget::Formal, _) | (_, RecoveryRule::RegularizedBieupPast) => {
                span == &(0..repair.analysis().len())
                    && analysis_match.atoms.iter().any(|atom| {
                        atom.core == (0..edit.end)
                            && atom.origins.iter().any(|origin| {
                                let analysis = &matcher.plan().atoms[0].analyses
                                    [usize::from(origin.analysis_index)];
                                matches!(
                                    analysis.coarse_pos,
                                    CoarsePos::Verb | CoarsePos::Adjective
                                ) && if rule == RecoveryRule::RegularizedBieupPast {
                                    plan::bieup_past(analysis).is_some_and(|(stem, past)| {
                                        repair.source().starts_with(stem)
                                            && repair.analysis()[edit.clone()].ends_with(past)
                                    })
                                } else {
                                    analysis
                                        .lemma
                                        .strip_suffix('다')
                                        .and_then(|stem| stem.chars().next_back())
                                        .is_some_and(kfind_morph::hangul::has_rieul_final)
                                }
                            })
                    })
            }
            (EditTarget::Conjunction, _) => {
                span == &(0..repair.analysis().len())
                    && analysis_match.atoms.iter().any(|atom| {
                        atom.origins.iter().any(|origin| {
                            matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)]
                                .coarse_pos
                                == CoarsePos::Adverb
                        })
                    })
            }
            (
                EditTarget::NominalParticle { stem_end }
                | EditTarget::RepeatedNoun { stem_end }
                | EditTarget::MarkedNoun { stem_end }
                | EditTarget::CopulaEnding { stem_end },
                _,
            ) => {
                span.start == 0
                    && span.end
                        == if matches!(target, EditTarget::CopulaEnding { .. }) {
                            stem_end
                        } else {
                            repair.analysis().len()
                        }
                    && analysis_match.atoms.iter().any(|atom| {
                        atom.core == (0..stem_end)
                            && atom.origins.iter().any(|origin| {
                                matches!(
                                    matcher.plan().atoms[0].analyses
                                        [usize::from(origin.analysis_index)]
                                    .coarse_pos,
                                    CoarsePos::Noun | CoarsePos::Pronoun | CoarsePos::Numeral
                                )
                            })
                    })
            }
            (EditTarget::PredicateBoundary { stem_end }, _) => {
                let [atom] = analysis_match.atoms.as_slice() else {
                    continue;
                };
                span.start == 0
                    && span.end == repair.analysis().len()
                    && atom.core.end == stem_end
                    && atom.origins.iter().any(|origin| {
                        let analysis =
                            &matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)];
                        if rule == RecoveryRule::IrregularBieupEnding {
                            plan::irregular_bieup_stem(analysis)
                                == Some(&repair.analysis()[..stem_end])
                        } else {
                            matches!(analysis.coarse_pos, CoarsePos::Verb | CoarsePos::Adjective)
                        }
                    })
            }
            (EditTarget::PredicateEnding, _) => {
                span.start == 0
                    && span.end
                        == if rule == RecoveryRule::RemoveJamo {
                            edit.start
                        } else {
                            repair.analysis().len()
                        }
                    && analysis_match.atoms.iter().any(|atom| {
                        atom.core.end <= edit.start
                            && (rule != RecoveryRule::RemoveJamo || atom.core.end < edit.start)
                            && atom.origins.iter().any(|origin| {
                                let analysis = &matcher.plan().atoms[0].analyses
                                    [usize::from(origin.analysis_index)];
                                matches!(
                                    analysis.coarse_pos,
                                    CoarsePos::Verb | CoarsePos::Adjective
                                )
                            })
                    })
            }
            (_, RecoveryRule::InsertWordSpace) => word_break
                .is_some_and(|boundary| boundary.supports(matcher.plan(), analysis_match, &edit)),
            (_, RecoveryRule::RemoveInternalSpace | RecoveryRule::RemoveIntrusivePunctuation) => {
                span.start < edit.start && edit.end < span.end
            }
            (
                _,
                RecoveryRule::NegativeCopulaConditional
                | RecoveryRule::PredicateEndingHarmony
                | RecoveryRule::OeAdnominalVowelConfusion,
            ) => span.start <= edit.start && edit.end <= span.end,
            (
                _,
                RecoveryRule::ReplaceJamo
                | RecoveryRule::InsertJamo
                | RecoveryRule::RemoveJamo
                | RecoveryRule::ChangeTwoJamo
                | RecoveryRule::DubeolsikMissingKey
                | RecoveryRule::DubeolsikDuplicateKey
                | RecoveryRule::DubeolsikExtraKey
                | RecoveryRule::DubeolsikSubstituteKey
                | RecoveryRule::DubeolsikTransposeKeys,
            ) if span.end < repair.analysis().len() => site
                .supports_nominal_copula_edit::<CHECK_SOURCE>(
                    matcher,
                    repair,
                    analysis_match,
                    &edit,
                ),
            _ => span.start == 0 && span.end == repair.analysis().len(),
        };
        if !uses_edit {
            record(RecoveryTraceStage::EditSupport, None);
            continue;
        }
        if let Some(resolver) = site.resolver {
            let source = repair.source();
            if rule == RecoveryRule::RemoveInternalSpace
                && span != &(0..repair.analysis().len())
                && let Some((left, right)) = source.split_once(' ')
                && ((span.start > 0
                    && resolver.has_exact_nominal_surface(&left[..span.start])
                    && matcher
                        .particle_verifier()
                        .verify_exact(&left[..span.start], &left[span.start..])
                        .is_some())
                    || (matches!(
                        competition::independent_word(resolver, left),
                        Judgment::Satisfied(())
                    ) && matches!(
                        competition::independent_word(resolver, right),
                        Judgment::Satisfied(())
                    )))
            {
                record(RecoveryTraceStage::AttestedSourceCompetition, None);
                continue;
            }
            if let [atom] = analysis_match.atoms.as_slice()
                && atom.core.start == 0
                && atom.origins.iter().all(|origin| {
                    matches!(
                        matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)]
                            .coarse_pos,
                        CoarsePos::Verb | CoarsePos::Adjective
                    )
                })
                && let Some(end) = competition::competing_stem_end(repair, rule, atom)
                && source
                    .get(..end)
                    .is_some_and(|stem| resolver.has_exact_non_copula_predicate_surface(stem))
                && resolver.has_attested_predicate_ending_path(source)
            {
                record(RecoveryTraceStage::AttestedSourceCompetition, None);
                continue;
            }
            if matches!(
                rule,
                RecoveryRule::ReplaceJamo | RecoveryRule::ChangeTwoJamo
            ) && let [atom] = analysis_match.atoms.as_slice()
                && atom.core == atom.token
                && atom.origins.iter().any(|origin| {
                    matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)].coarse_pos
                        == CoarsePos::Noun
                })
                && atom.origins.iter().all(|origin| {
                    matches!(
                        matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)]
                            .coarse_pos,
                        CoarsePos::Noun | CoarsePos::Adverb
                    )
                })
                && resolver.has_attested_predicate_ending_path(source)
            {
                record(RecoveryTraceStage::AttestedSourceCompetition, None);
                continue;
            }
        }
        let analysis_match = match repair.raw_span(span.clone()) {
            Some(raw) if repair.raw_edit().start >= raw.start => {
                let Some(matched) = matcher.verify_recovered_possibility_subject(
                    site.input.as_bytes(),
                    raw.start,
                    analysis_match,
                ) else {
                    record(RecoveryTraceStage::QueryMatch, Some(&raw));
                    continue;
                };
                matched
            }
            _ => Cow::Borrowed(analysis_match),
        };
        let analysis_match = analysis_match.as_ref();
        let Some(matched) = project_match(repair, analysis_match, rule) else {
            record(RecoveryTraceStage::SourceProjection, None);
            continue;
        };
        let span = &matched.span;
        if span.start > site.anchor.start || span.end < site.anchor.end {
            record(RecoveryTraceStage::AnchorCoverage, Some(span));
            continue;
        }
        if matcher.plan().atoms[0].boundary == BoundaryPolicy::Token
            && (!is_boundary_before(site.input.as_bytes(), span.start)
                || !is_boundary_after(site.input.as_bytes(), span.end))
        {
            record(RecoveryTraceStage::WordBoundary, Some(span));
            continue;
        }
        if standard.contains_span(span) {
            record(RecoveryTraceStage::StandardSpan, Some(span));
            continue;
        }
        record(RecoveryTraceStage::Verified, Some(span));
        let RetainedRecoveries { matches, workspace } = recovered;
        let result = matches.entry((span.start, span.end));
        let support = match target {
            EditTarget::MarkedNoun { .. } => Some(RecoveryRule::NameAlternative),
            EditTarget::Conjunction => Some(RecoveryRule::ConjunctiveVowel),
            _ => None,
        };
        let payload = || {
            repair.analysis().len()
                + retained_phrase_bytes(&matched)
                + retained_phrase_bytes(analysis_match)
                + (1 + usize::from(support.is_some())) * size_of::<RecoveryRule>()
        };
        let evidence = || RecoveryEvidence {
            rule,
            supporting_rules: match support {
                Some(reason) => vec![rule, reason],
                None => vec![rule],
            },
            edit_cost: rule.edit_cost(),
            raw_window: repair.raw_window(),
            raw_edit: repair.raw_edit(),
            analysis_edit: edit.clone(),
            analysis_input: repair.analysis().to_owned(),
            analysis_match: analysis_match.clone(),
            verification: RecoveryVerification::Morphology,
            contextual_incomplete: false,
            raw_contextual_range: None,
            #[cfg(feature = "contextual-evidence")]
            raw_construction: None,
        };
        match result {
            std::collections::btree_map::Entry::Vacant(entry) => {
                if workspace.as_deref_mut().is_some_and(|space| {
                    !space.reserve(4 * size_of::<((usize, usize), RobustMatch)>() + payload())
                }) {
                    return;
                }
                entry.insert(RobustMatch {
                    matched,
                    recovery: Some(evidence()),
                });
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                let previous = entry.get_mut();
                let current = previous
                    .recovery
                    .as_mut()
                    .expect("recovery map stores repaired candidates");
                if current.raw_window == repair.raw_window()
                    && current.raw_edit == repair.raw_edit()
                    && current.analysis_edit == edit
                    && current.analysis_input == repair.analysis()
                    && current.analysis_match == *analysis_match
                {
                    if let Err(index) = current.supporting_rules.binary_search(&rule) {
                        let capacity = current.supporting_rules.capacity();
                        if current.supporting_rules.len() == capacity
                            && workspace.as_deref_mut().is_some_and(|space| {
                                !space.reserve(capacity.max(4) * size_of::<RecoveryRule>())
                            })
                        {
                            return;
                        }
                        current.supporting_rules.insert(index, rule);
                    }
                    current.rule = current.rule.min(rule);
                    current.edit_cost = current.rule.edit_cost();
                } else if (
                    rule.edit_cost(),
                    rule,
                    repair.raw_edit().start,
                    repair.analysis(),
                ) < (
                    current.edit_cost,
                    current.rule,
                    current.raw_edit.start,
                    current.analysis_input.as_str(),
                ) {
                    if workspace.as_deref_mut().is_some_and(|space| {
                        !space.replace(
                            retained_phrase_bytes(&previous.matched) + recovery_payload(current),
                            payload(),
                        )
                    }) {
                        return;
                    }
                    *previous = RobustMatch {
                        matched,
                        recovery: Some(evidence()),
                    };
                }
            }
        }
    }
}

fn recovery_payload(evidence: &RecoveryEvidence) -> usize {
    evidence.analysis_input.capacity()
        + retained_phrase_bytes(&evidence.analysis_match)
        + evidence.supporting_rules.capacity() * size_of::<RecoveryRule>()
}

pub(crate) fn retained_phrase_bytes(matched: &PhraseMatch) -> usize {
    matched.atoms.capacity() * size_of::<VerifiedSpan>()
        + matched
            .atoms
            .iter()
            .map(|span| retained_origin_bytes(&span.origins))
            .sum::<usize>()
}

pub(crate) fn retained_origin_bytes(origins: &Vec<kfind_query::Origin>) -> usize {
    origins.capacity() * size_of::<kfind_query::Origin>()
        + origins
            .iter()
            .map(|origin| {
                origin.rule_path.capacity() * size_of::<kfind_morph::RuleId>()
                    + origin
                        .rule_path
                        .iter()
                        .map(kfind_morph::RuleId::owned_capacity)
                        .sum::<usize>()
            })
            .sum::<usize>()
}

struct StandardSpans<'a> {
    matches: &'a [PhraseMatch],
    furthest_ends: Vec<usize>,
}

impl<'a> StandardSpans<'a> {
    fn new(matches: &'a [PhraseMatch]) -> Self {
        let mut furthest_ends = Vec::new();
        if !matches.is_sorted_by_key(|hit| hit.span.end) {
            let mut end = 0;
            furthest_ends.extend(matches.iter().map(|hit| {
                end = end.max(hit.span.end);
                end
            }));
        }
        Self {
            matches,
            furthest_ends,
        }
    }

    fn first_crossing(&self, start: usize) -> usize {
        if self.furthest_ends.is_empty() {
            self.matches.partition_point(|hit| hit.span.end <= start)
        } else {
            self.furthest_ends.partition_point(|&end| end <= start)
        }
    }

    fn overlaps(&self, span: &Range<usize>) -> bool {
        self.matches
            .get(self.first_crossing(span.start))
            .is_some_and(|hit| hit.span.start < span.end)
    }

    fn contains_span(&self, span: &Range<usize>) -> bool {
        let first = self
            .matches
            .partition_point(|hit| hit.span.start < span.start);
        self.matches[first..]
            .iter()
            .take_while(|hit| hit.span.start == span.start)
            .any(|hit| hit.span == *span)
    }

    fn token_contains(&self, input: &str, anchor: &Range<usize>) -> bool {
        let first = self.first_crossing(anchor.start);
        self.matches[first..]
            .iter()
            .take_while(|hit| hit.span.start <= anchor.start)
            .any(|hit| {
                hit.span.end >= anchor.end
                    && is_boundary_before(input.as_bytes(), hit.span.start)
                    && is_boundary_after(input.as_bytes(), hit.span.end)
            })
    }
}

fn project_match(
    repair: &RecoveredWindow<'_>,
    matched: &PhraseMatch,
    rule: RecoveryRule,
) -> Option<PhraseMatch> {
    let attach_trailing_jamo =
        rule == RecoveryRule::RemoveJamo && repair.removes_compatibility_consonant();
    if attach_trailing_jamo && matched.span.end != repair.analysis_edit().start {
        return None;
    }
    let attach_trailing_keys = matches!(
        rule,
        RecoveryRule::DubeolsikDuplicateKey
            | RecoveryRule::DubeolsikExtraKey
            | RecoveryRule::DubeolsikRepeatedEndingKeys
    ) && repair.analysis_edit() == (matched.span.end..matched.span.end)
        && repair.ends_at_raw_token_boundary();
    let project_token = |range: Range<usize>| {
        let mut raw = repair.raw_span(range.clone())?;
        if (attach_trailing_jamo || attach_trailing_keys) && range.end == matched.span.end {
            raw.end = repair.raw_edit().end;
        }
        Some(raw)
    };
    let span = project_token(matched.span.clone())?;
    if span.is_empty() {
        return None;
    }
    let atoms = matched
        .atoms
        .iter()
        .map(|atom| {
            Some(VerifiedSpan {
                core: repair.raw_span(atom.core.clone())?,
                token: project_token(atom.token.clone())?,
                origins: atom.origins.clone(),
            })
        })
        .collect::<Option<_>>()?;
    Some(PhraseMatch { span, atoms })
}
