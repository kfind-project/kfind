use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use kfind_morph::hangul::JONG_BIEUP;
use kfind_morph::{
    CoarsePos, ContinuationState, LexicalAlternation, decompose_syllable, drop_final,
};
use kfind_query::{
    Analysis, BoundaryPolicy, CandidateConsumption, CoreMapping, Morphology, NormalizationMode,
    QueryPlan,
};
use unicode_normalization::UnicodeNormalization;

use super::RecoveryRule;
use super::surface::{SurfaceBranch, SurfaceEdit, hangul_components};
use crate::{AnchorBuildError, AnchorBuildLimits, AnchorEngine};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct ExactEdit {
    pub(super) rule: RecoveryRule,
    pub(super) offset: usize,
    pub(super) observed_bytes: usize,
    pub(super) replacement: Box<str>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum RecoveryBranch {
    BoundaryEdit,
    ParticleTail,
    Edit(ExactEdit),
    ShortPast(char),
    ShortJamo { canonical: char, rule: RecoveryRule },
    WholeTransposition(Box<str>),
    RieulFormal { formal: char, vowel_edit: bool },
    AspiratedEnding(char),
    IrregularBieupEnding(char),
    Local(SurfaceBranch),
}

pub(super) fn irregular_bieup_stem(analysis: &Analysis) -> Option<&str> {
    if analysis.coarse_pos != CoarsePos::Adjective {
        return None;
    }
    bieup_past(analysis).map(|(stem, _)| stem)
}

pub(super) fn bieup_past(analysis: &Analysis) -> Option<(&str, char)> {
    let Morphology::Predicate(entry) = &analysis.morphology else {
        return None;
    };
    let past = match entry.alternation {
        LexicalAlternation::BToWo => '웠',
        LexicalAlternation::BToWa => '왔',
        _ => return None,
    };
    let stem = entry.lemma.strip_suffix('다')?;
    (decompose_syllable(stem.chars().next_back()?)?.jongseong == JONG_BIEUP).then_some((stem, past))
}

impl RecoveryBranch {
    pub(super) const fn may_return_inside_a_standard_token(&self) -> bool {
        matches!(self, Self::Edit(_))
    }
}

#[derive(Debug)]
pub(super) struct RobustPlan {
    pub(super) anchors: Option<AnchorEngine>,
    pub(super) branch_ids: Vec<usize>,
    pub(super) branches: Vec<BTreeSet<RecoveryBranch>>,
    pub(super) limited: bool,
    pub(super) predicate_ending_variants: bool,
    pub(super) whole_transpositions: bool,
    pub(super) short_jamo: bool,
    pub(super) particle_keys: Vec<(usize, super::dubeolsik::Keys)>,
}

struct BranchRegistry {
    entries: BTreeMap<Box<str>, usize>,
    branches: Vec<BTreeSet<RecoveryBranch>>,
    branch_count: usize,
    limit: usize,
    include_nfd: bool,
}

impl RobustPlan {
    pub(super) fn compile(
        plan: &QueryPlan,
        component_available: bool,
        include_inflection_anchors: bool,
    ) -> Result<Option<Self>, AnchorBuildError> {
        let [atom] = plan.atoms.as_slice() else {
            return Ok(None);
        };
        if plan.graph.is_some()
            || plan.normalization == NormalizationMode::None
            || atom.boundary == BoundaryPolicy::Any
            || atom
                .analyses
                .iter()
                .all(|analysis| analysis.coarse_pos == CoarsePos::Literal)
        {
            return Ok(None);
        }
        let mut registry = BranchRegistry {
            entries: BTreeMap::new(),
            branches: Vec::new(),
            branch_count: 0,
            limit: plan.limits.max_programs,
            include_nfd: plan.normalization == NormalizationMode::Canonical,
        };
        let mut limited = false;
        let mut short_jamo = false;
        let predicate_ending_variants = atom
            .analyses
            .iter()
            .any(|analysis| matches!(analysis.coarse_pos, CoarsePos::Verb | CoarsePos::Adjective));
        {
            let mut surfaces = BTreeSet::new();
            let mut nominal_surfaces = BTreeSet::new();
            let mut aspirated_stems = BTreeSet::new();
            let mut short_lexical = BTreeSet::new();
            for program in &atom.programs {
                let Ok(anchor) = std::str::from_utf8(&program.anchor) else {
                    continue;
                };
                if !anchor.chars().all(is_hangul_syllable) || anchor.is_empty() {
                    continue;
                }
                let stem = match program.core_mapping {
                    CoreMapping::WholeAnchor => anchor,
                    CoreMapping::PrefixBytes(end) => &anchor[..end],
                };
                if predicate_ending_variants
                    && super::aspiration::has_aspirating_final(stem)
                    && program.origins.iter().any(|origin| {
                        matches!(
                            atom.analyses[usize::from(origin.analysis_index)].coarse_pos,
                            CoarsePos::Verb | CoarsePos::Adjective
                        )
                    })
                {
                    aspirated_stems.insert(stem);
                }
                if matches!(
                    program.consumption,
                    CandidateConsumption::NominalParticleChain { .. }
                ) {
                    nominal_surfaces.insert(anchor);
                    if !registry.add_surface(anchor, RecoveryBranch::ParticleTail) {
                        limited = true;
                        break;
                    }
                }
                if component_available
                    && anchor.len() == '가'.len_utf8()
                    && matches!(
                        program.consumption,
                        CandidateConsumption::Anchor
                            | CandidateConsumption::NominalParticleChain { .. }
                    )
                    && program.origins.iter().any(|origin| {
                        matches!(
                            atom.analyses[usize::from(origin.analysis_index)].coarse_pos,
                            CoarsePos::Noun
                                | CoarsePos::Pronoun
                                | CoarsePos::Numeral
                                | CoarsePos::Adverb
                                | CoarsePos::Determiner
                        )
                    })
                {
                    short_lexical.extend(anchor.chars());
                }
                if matches!(
                    program.consumption,
                    CandidateConsumption::PredicateContinuation {
                        continuation: ContinuationState::CopulaRa,
                        ..
                    }
                ) && let Some(stem) = anchor.strip_suffix('라')
                {
                    let canonical = format!("{anchor}면");
                    if !registry.add_edit(
                        &canonical,
                        stem.len()..anchor.len(),
                        "다",
                        RecoveryRule::NegativeCopulaConditional,
                    ) {
                        limited = true;
                        break;
                    }
                }
                if program.origins.iter().any(|origin| {
                    origin
                        .rule_path
                        .last()
                        .is_some_and(|rule| rule.as_str() == "ending.future-adnominal")
                }) && let Some((offset, ending)) = anchor.char_indices().next_back()
                    && let [onset, 'ᅬ', 'ᆯ'] = hangul_components(ending)
                {
                    let observed = [onset, 'ᅫ', 'ᆯ'].into_iter().nfc().collect::<String>();
                    if !registry.add_edit(
                        anchor,
                        offset..anchor.len(),
                        &observed,
                        RecoveryRule::OeAdnominalVowelConfusion,
                    ) {
                        limited = true;
                        break;
                    }
                }
                if matches!(
                    program.consumption,
                    CandidateConsumption::PredicateContinuation {
                        continuation: ContinuationState::AOrEo | ContinuationState::Past,
                        ..
                    }
                ) && let CoreMapping::PrefixBytes(core_end) = program.core_mapping
                    && let Some(observed) = match anchor.get(core_end..) {
                        Some("아") => Some("어"),
                        Some("어") => Some("아"),
                        Some("았") => Some("었"),
                        Some("었") => Some("았"),
                        _ => None,
                    }
                    && !registry.add_edit(
                        anchor,
                        core_end..anchor.len(),
                        observed,
                        RecoveryRule::PredicateEndingHarmony,
                    )
                {
                    limited = true;
                    break;
                }
                if matches!(
                    program.consumption,
                    CandidateConsumption::PredicateContinuation {
                        continuation: ContinuationState::Past,
                        ..
                    }
                ) && anchor.len() == '가'.len_utf8()
                    && let Some(syllable) = anchor.chars().next()
                    && let [onset, vowel, 'ᆻ'] = hangul_components(syllable)
                {
                    let observed = [onset, vowel, 'ᆺ'].into_iter().nfc().collect::<String>();
                    if !registry.add_surface(&observed, RecoveryBranch::ShortPast(syllable)) {
                        limited = true;
                        break;
                    }
                }
                if matches!(
                    program.consumption,
                    CandidateConsumption::PredicateContinuation {
                        continuation: ContinuationState::Past,
                        ..
                    }
                ) && anchor.strip_suffix('었') == Some(stem)
                    && let Some((offset, last)) = stem.char_indices().next_back()
                    && let [onset, 'ᅱ', '\0'] = hangul_components(last)
                {
                    let observed = [onset, 'ᅧ', 'ᆻ'].into_iter().nfc().collect::<String>();
                    if !registry.add_edit(
                        anchor,
                        offset..anchor.len(),
                        &observed,
                        RecoveryRule::WiPastContraction,
                    ) {
                        limited = true;
                        break;
                    }
                }
                if matches!(
                    program.consumption,
                    CandidateConsumption::PredicateContinuation {
                        continuation: ContinuationState::Past,
                        ..
                    }
                ) && program.origins.iter().any(|origin| {
                    matches!(origin.rule_path.as_slice(), [.., contraction, past]
                        if contraction.as_str() == "contraction.oe-eo"
                            && past.as_str() == "ending.past")
                }) && let Some((offset, ending)) = anchor.char_indices().next_back()
                    && let [onset, 'ᅫ', 'ᆻ'] = hangul_components(ending)
                {
                    let observed = [onset, 'ᅬ', 'ᆻ'].into_iter().nfc().collect::<String>();
                    if !registry.add_edit(
                        anchor,
                        offset..anchor.len(),
                        &observed,
                        RecoveryRule::ReplaceJamo,
                    ) {
                        limited = true;
                        break;
                    }
                }
                surfaces.insert(anchor);
            }
            if !limited {
                for &anchor in &surfaces {
                    if !registry.add_surface(anchor, RecoveryBranch::BoundaryEdit)
                        || !registry.surface_edits(anchor, &surfaces)
                    {
                        limited = true;
                        break;
                    }
                }
            }
            if !limited {
                for surface in nominal_surfaces {
                    if !super::dubeolsik::transpositions_without_a_shared_edge(
                        surface,
                        |observed| {
                            registry.add_surface(
                                observed,
                                RecoveryBranch::WholeTransposition(surface.into()),
                            )
                        },
                    ) {
                        limited = true;
                        break;
                    }
                }
            }
            if !limited {
                for stem in aspirated_stems {
                    if let Some(observed) = super::aspiration::observed_stem(stem)
                        && let Some(last) = stem.chars().next_back()
                        && !registry.add_surface(&observed, RecoveryBranch::AspiratedEnding(last))
                    {
                        limited = true;
                        break;
                    }
                }
            }
            if !limited {
                for stem in atom.analyses.iter().filter_map(irregular_bieup_stem) {
                    let Some((at, last)) = stem.char_indices().next_back() else {
                        continue;
                    };
                    let Some(vowel) = drop_final(last) else {
                        continue;
                    };
                    let observed = format!("{}{vowel}웁", &stem[..at]);
                    if !registry.add_surface(&observed, RecoveryBranch::IrregularBieupEnding(last))
                    {
                        limited = true;
                        break;
                    }
                }
            }
            if !limited {
                for canonical in short_lexical {
                    if !super::surface::single_jamo_neighbors(canonical, |observed, rule| {
                        let added = registry.add_surface(
                            observed.encode_utf8(&mut [0; 4]),
                            RecoveryBranch::ShortJamo { canonical, rule },
                        );
                        short_jamo |= added;
                        added
                    }) {
                        limited = true;
                        break;
                    }
                }
            }
            if include_inflection_anchors && !limited {
                'analyses: for analysis in &atom.analyses {
                    if let Some((stem, past)) = bieup_past(analysis)
                        && let Some((at, last)) = stem.char_indices().next_back()
                        && let Some(vowel) = drop_final(last)
                    {
                        let canonical = format!("{}{vowel}{past}", &stem[..at]);
                        for ending in ['았', '었'] {
                            if !registry.add_edit(
                                &canonical,
                                at..canonical.len(),
                                &format!("{last}{ending}"),
                                RecoveryRule::RegularizedBieupPast,
                            ) {
                                limited = true;
                                break 'analyses;
                            }
                        }
                        continue;
                    }
                    let Morphology::Predicate(entry) = &analysis.morphology else {
                        continue;
                    };
                    let Some(stem) = entry.lemma.strip_suffix('다') else {
                        continue;
                    };
                    let Some((at, last)) = stem.char_indices().next_back() else {
                        continue;
                    };
                    if !kfind_morph::hangul::has_rieul_final(last) {
                        continue;
                    }
                    let Some(formal) = kfind_morph::hangul::replace_final(last, JONG_BIEUP) else {
                        continue;
                    };
                    let prefix = &stem[..at];
                    for medial in 0..=kfind_morph::hangul::JUNG_I {
                        let Some(observed) = kfind_morph::hangul::replace_last_vowel(stem, medial)
                        else {
                            continue;
                        };
                        if prefix.is_empty() && observed != stem {
                            continue;
                        }
                        if !registry.add_surface(
                            &format!("{observed}습니"),
                            RecoveryBranch::RieulFormal {
                                formal,
                                vowel_edit: observed != stem,
                            },
                        ) {
                            limited = true;
                            break 'analyses;
                        }
                    }
                }
            }
        }
        if registry.entries.is_empty() && !limited {
            return Ok(None);
        }
        let limits = AnchorBuildLimits {
            max_anchors: plan.limits.max_programs,
            max_memory_bytes: plan.limits.max_matcher_bytes,
        };
        let built = registry.build_anchors(limits);
        if include_inflection_anchors && matches!(built, Err(AnchorBuildError::MemoryLimit { .. }))
        {
            drop(registry);
            let mut fallback = Self::compile(plan, component_available, false)?;
            if let Some(base) = &mut fallback {
                base.limited = true;
            }
            return Ok(fallback);
        }
        let anchors = match built {
            Err(AnchorBuildError::MemoryLimit { .. }) if short_jamo => {
                // Optional neighbors must not displace the standard recovery anchors.
                for branches in &mut registry.branches {
                    branches.retain(|branch| !matches!(branch, RecoveryBranch::ShortJamo { .. }));
                }
                registry
                    .entries
                    .retain(|_, id| !registry.branches[*id].is_empty());
                // Short-jamo-only sets are appended after all other surfaces.
                registry
                    .branches
                    .truncate(registry.entries.values().max().map_or(0, |i| i + 1));
                limited = true;
                short_jamo = false;
                registry.build_anchors(limits)?
            }
            result => result?,
        };
        let branch_ids = registry.entries.into_values().collect();
        let branches = registry.branches;
        let whole_transpositions = branches
            .iter()
            .flatten()
            .any(|branch| matches!(branch, RecoveryBranch::WholeTransposition(_)));
        let particle_keys = if branches
            .iter()
            .any(|routes| routes.contains(&RecoveryBranch::ParticleTail))
        {
            plan.particle_allomorphs
                .iter()
                .enumerate()
                .filter_map(|(index, particle)| {
                    super::dubeolsik::Keys::from_surface(&particle.surface)
                        .map(|keys| (index, keys))
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Some(Self {
            anchors,
            branch_ids,
            branches,
            limited,
            predicate_ending_variants,
            whole_transpositions,
            short_jamo,
            particle_keys,
        }))
    }
}

impl BranchRegistry {
    fn build_anchors(
        &self,
        limits: AnchorBuildLimits,
    ) -> Result<Option<AnchorEngine>, AnchorBuildError> {
        if self.entries.is_empty() {
            return Ok(None);
        }
        let bytes: Vec<_> = self.entries.keys().map(|key| key.as_bytes()).collect();
        AnchorEngine::from_unique_anchors(&bytes, limits).map(Some)
    }

    fn surface_edits(&mut self, anchor: &str, surfaces: &BTreeSet<&str>) -> bool {
        let mut syllables = anchor.char_indices().peekable();
        let scalar_count = anchor.chars().count();
        let canonical: Arc<str> = Arc::from(anchor);
        // A retained prefix containing the whole edit can verify the same repaired tail.
        let shortest_prefix = |required_end| {
            !anchor
                .char_indices()
                .map(|(offset, _)| offset)
                .filter(|&offset| offset >= required_end)
                .any(|offset| surfaces.contains(&anchor[..offset]))
        };
        while let Some((offset, syllable)) = syllables.next() {
            let end = offset + syllable.len_utf8();
            if offset > 0 && shortest_prefix(end) {
                if !self.add_edit(
                    anchor,
                    offset..offset,
                    " ",
                    RecoveryRule::RemoveInternalSpace,
                ) {
                    return false;
                }
                for punctuation in ["~", "·"] {
                    if !self.add_edit(
                        anchor,
                        offset..offset,
                        punctuation,
                        RecoveryRule::RemoveIntrusivePunctuation,
                    ) {
                        return false;
                    }
                }
            }
            if scalar_count >= 2
                && shortest_prefix(end.max('가'.len_utf8() * 2))
                && !self.add_local(&canonical, SurfaceEdit::Syllable, offset..end)
            {
                return false;
            }
            if scalar_count >= 3
                && let Some((next, adjacent)) = syllables.peek()
                && shortest_prefix((next + adjacent.len_utf8()).max('가'.len_utf8() * 3))
                && !self.add_local(
                    &canonical,
                    SurfaceEdit::AdjacentSyllables,
                    offset..next + adjacent.len_utf8(),
                )
            {
                return false;
            }
        }
        true
    }

    fn add_local(&mut self, canonical: &Arc<str>, edit: SurfaceEdit, range: Range<usize>) -> bool {
        let branch = SurfaceBranch::new(Arc::clone(canonical), edit, range);
        self.add_surface(branch.seed(), RecoveryBranch::Local(branch.clone()))
    }

    fn add_edit(
        &mut self,
        canonical: &str,
        edit: Range<usize>,
        observed: &str,
        rule: RecoveryRule,
    ) -> bool {
        let surface = format!(
            "{}{observed}{}",
            &canonical[..edit.start],
            &canonical[edit.end..]
        );
        self.add_surface(
            &surface,
            RecoveryBranch::Edit(ExactEdit {
                rule,
                offset: edit.start,
                observed_bytes: observed.len(),
                replacement: canonical[edit].into(),
            }),
        )
    }

    fn add_surface(&mut self, nfc: &str, branch: RecoveryBranch) -> bool {
        if let Some(&id) = self.entries.get(nfc) {
            let branches = &mut self.branches[id];
            if self.branch_count == self.limit {
                return branches.contains(&branch);
            }
            self.branch_count += usize::from(branches.insert(branch));
            return true;
        }
        // Both byte patterns verify the same edits on the normalized window.
        let nfd = self
            .include_nfd
            .then(|| nfc.nfd().collect::<String>())
            .filter(|key| key != nfc);
        if self.branch_count == self.limit
            || self.entries.len() + 1 + usize::from(nfd.is_some()) > self.limit
        {
            return false;
        }
        let id = self.branches.len();
        self.branches.push(BTreeSet::from([branch]));
        self.branch_count += 1;
        self.entries.insert(nfc.into(), id);
        if let Some(nfd) = nfd {
            self.entries.insert(nfd.into_boxed_str(), id);
        }
        true
    }
}

pub(super) fn is_hangul_syllable(character: char) -> bool {
    matches!(character, '가'..='힣')
}

#[cfg(test)]
mod tests {
    use super::*;
    use kfind_query::{CompileOptions, LexiconQueryAnalyzer, Lexicons, compile_query};

    #[test]
    fn canonical_aliases_share_edits_and_respect_both_limits() {
        let mut registry = BranchRegistry {
            entries: BTreeMap::new(),
            branches: Vec::new(),
            branch_count: 0,
            limit: 3,
            include_nfd: true,
        };
        assert!(registry.add_surface("산", RecoveryBranch::BoundaryEdit));
        assert!(registry.add_surface("산", RecoveryBranch::ParticleTail));
        assert_eq!(registry.entries["산"], registry.entries["산"]);
        // A second pair of anchors cannot fit. Neither spelling may be added.
        assert!(!registry.add_surface("강", RecoveryBranch::BoundaryEdit));
        assert_eq!(registry.entries.len(), 2);
        assert!(registry.add_surface("산", RecoveryBranch::AspiratedEnding('다')));
        assert!(registry.add_surface("산", RecoveryBranch::ParticleTail));
        assert!(!registry.add_surface("산", RecoveryBranch::AspiratedEnding('지')));
        assert_eq!(registry.branches[0].len(), 3);
    }

    #[test]
    fn inflection_expansion_keeps_existing_anchors_and_reports_an_exhausted_budget() {
        let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
        let mut plan = compile_query("v:만들다", &CompileOptions::default(), &analyzer).unwrap();
        let base = RobustPlan::compile(&plan, true, false).unwrap().unwrap();
        let expanded = RobustPlan::compile(&plan, true, true).unwrap().unwrap();
        assert!(expanded.branches.len() > base.branches.len());
        plan.limits.max_matcher_bytes = base.anchors.as_ref().unwrap().memory_usage();
        let bounded = RobustPlan::compile(&plan, true, true).unwrap().unwrap();
        assert_eq!(bounded.branches, base.branches);
        assert!(bounded.limited);
    }

    #[test]
    fn optional_syllable_neighbors_preserve_recovery_under_the_existing_memory_budget() {
        let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
        let mut plan = compile_query("n:별", &CompileOptions::default(), &analyzer).unwrap();
        let base = RobustPlan::compile(&plan, false, false).unwrap().unwrap();
        let expanded = RobustPlan::compile(&plan, true, false).unwrap().unwrap();
        assert!(expanded.branches.len() > base.branches.len());
        // Only the previously supported anchors fit the caller's budget.
        plan.limits.max_matcher_bytes = base.anchors.as_ref().unwrap().memory_usage();
        let bounded = RobustPlan::compile(&plan, true, false).unwrap().unwrap();
        assert_eq!(bounded.branches, base.branches);
        assert!(bounded.limited);
    }
}
