use std::ops::Range;
use std::sync::Arc;

pub(crate) const ATTESTED_SAISIOT_COMPONENT_RULE: &str = "structural.attested-saisiot-component";

use kfind_data::{
    DICTIONARY_ADVERBIAL_I_RULE_ID, DICTIONARY_RELATED_ADVERB_RULE_ID,
    DICTIONARY_RELATED_NOMINAL_RULE_ID, DataFinePos,
};
use kfind_morph::{
    CandidateTokenRelation, ComponentCapability, ContinuationState, MorphContinuation,
    ParticleAllomorph, ParticleTransition, PredicateFlags, PredicatePos, PredicatePosSet,
    PredicateStemClass, QueryMorphPattern, RuleId,
};

use crate::{
    Analysis, BoundaryPolicy, NormalizationMode, PhrasePolicy, PlanLimits, QueryComposition,
    QueryGraph,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPlan {
    pub raw_query: Box<str>,
    /// Explicit literal matching uses the physical source of structured inputs.
    pub explicit_literal: bool,
    pub atoms: Vec<AtomPlan>,
    pub composition: QueryComposition,
    pub graph: Option<QueryGraph>,
    pub phrase_policy: PhrasePolicy,
    pub normalization: NormalizationMode,
    pub limits: PlanLimits,
    pub diagnostics: Vec<QueryDiagnostic>,
    pub particle_allomorphs: Arc<[ParticleAllomorph]>,
    pub particle_transitions: Arc<[ParticleTransition]>,
    pub auxiliary_particle_rules: Arc<[RuleId]>,
    pub predicate_ending_initial_particle_rules: Arc<[RuleId]>,
    pub estimated_matcher_bytes: usize,
}

impl QueryPlan {
    #[must_use]
    pub fn requires_component_resource(&self) -> bool {
        self.atoms.iter().any(|atom| {
            atom.programs
                .iter()
                .any(|program| program.decision.is_structural())
        })
    }

    #[must_use]
    pub fn has_optional_component_programs(&self) -> bool {
        self.atoms.iter().any(|atom| {
            (atom.boundary == BoundaryPolicy::Smart
                && atom.programs.iter().any(|program| {
                    matches!(
                        program.consumption,
                        CandidateConsumption::DirectParticleHost { .. }
                    ) || program.checks_possibility_subject(atom)
                }))
                || atom.boundary == BoundaryPolicy::Any
                    && atom
                        .programs
                        .iter()
                        .any(CandidateProgram::uses_optional_component)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtomPlan {
    pub analyses: Vec<Analysis>,
    pub programs: Vec<CandidateProgram>,
    pub boundary: BoundaryPolicy,
}

impl AtomPlan {
    #[inline]
    #[must_use]
    pub fn is_action_itda_origin(&self, origin: &Origin) -> bool {
        self.analyses
            .get(usize::from(origin.analysis_index))
            .is_some_and(|analysis| {
                analysis.lemma.as_ref() == "있다"
                    && matches!(&analysis.morphology, crate::Morphology::Predicate(predicate)
                        if predicate.pos.is_action())
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CandidateConsumption {
    Anchor,
    PredicateContinuation {
        continuation: ContinuationState,
        pos: PredicatePos,
        source_positions: PredicatePosSet,
        allowed_rule_ids: Arc<[RuleId]>,
        nominal_particle_transition: bool,
        left_context: CandidateLeftContext,
    },
    StructuralPredicateEnding {
        pos: PredicatePos,
        source_positions: PredicatePosSet,
        flags: PredicateFlags,
        base_state: ContinuationState,
        validate_anchor: bool,
        stem_class: PredicateStemClass,
        allowed_suffixes: Arc<[Box<str>]>,
    },
    NominalParticleChain {
        initial_allowed_rule_ids: Arc<[RuleId]>,
        allowed_rule_ids: Arc<[RuleId]>,
        blocked_rule_ids: Arc<[RuleId]>,
    },
    NominalCopulaEndingChain {
        initial_allowed_rule_ids: Arc<[RuleId]>,
        allowed_rule_ids: Arc<[RuleId]>,
        blocked_rule_ids: Arc<[RuleId]>,
    },
    CopulaHostEndingCompose,
    FusedCopulaEnding,
    DirectParticleHost {
        rule_id: RuleId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CandidateLeftContext {
    Any,
    ContractedAfterVowel { uncontracted_prefix: Box<str> },
}

impl CandidateConsumption {
    #[must_use]
    pub const fn composes_copula_host(&self) -> bool {
        matches!(
            self,
            Self::CopulaHostEndingCompose | Self::FusedCopulaEnding
        )
    }

    pub(crate) fn merge_compatible(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::PredicateContinuation {
                    continuation: left_continuation,
                    pos: left_pos,
                    allowed_rule_ids: left_allowed,
                    nominal_particle_transition: left_nominal,
                    left_context: left_context_value,
                    ..
                },
                Self::PredicateContinuation {
                    continuation: right_continuation,
                    pos: right_pos,
                    allowed_rule_ids: right_allowed,
                    nominal_particle_transition: right_nominal,
                    left_context: right_context_value,
                    ..
                },
            ) => {
                left_continuation == right_continuation
                    && left_pos == right_pos
                    && left_allowed == right_allowed
                    && left_nominal == right_nominal
                    && left_context_value == right_context_value
            }
            (
                Self::StructuralPredicateEnding {
                    pos: left_pos,
                    flags: left_flags,
                    base_state: left_state,
                    validate_anchor: left_validate,
                    stem_class: left_class,
                    allowed_suffixes: left_suffixes,
                    ..
                },
                Self::StructuralPredicateEnding {
                    pos: right_pos,
                    flags: right_flags,
                    base_state: right_state,
                    validate_anchor: right_validate,
                    stem_class: right_class,
                    allowed_suffixes: right_suffixes,
                    ..
                },
            ) => {
                left_pos == right_pos
                    && left_flags == right_flags
                    && left_state == right_state
                    && left_validate == right_validate
                    && left_class == right_class
                    && left_suffixes == right_suffixes
            }
            _ => self == other,
        }
    }

    pub(crate) fn merge_source_positions(&mut self, other: &Self) {
        match (self, other) {
            (
                Self::PredicateContinuation {
                    source_positions: left,
                    ..
                },
                Self::PredicateContinuation {
                    source_positions: right,
                    ..
                },
            )
            | (
                Self::StructuralPredicateEnding {
                    source_positions: left,
                    ..
                },
                Self::StructuralPredicateEnding {
                    source_positions: right,
                    ..
                },
            ) => *left |= *right,
            _ => {}
        }
    }

    pub(crate) fn add_source_position(&mut self, pos: PredicatePos) {
        match self {
            Self::PredicateContinuation {
                source_positions, ..
            }
            | Self::StructuralPredicateEnding {
                source_positions, ..
            } => *source_positions |= PredicatePosSet::one(pos),
            _ => {}
        }
    }

    #[must_use]
    pub fn allows_rule_path(&self, rules: &[RuleId]) -> bool {
        match self {
            Self::Anchor
            | Self::CopulaHostEndingCompose
            | Self::FusedCopulaEnding
            | Self::DirectParticleHost { .. } => rules.is_empty(),
            Self::PredicateContinuation {
                allowed_rule_ids, ..
            } => rules.iter().all(|rule| {
                allowed_rule_ids
                    .binary_search_by_key(&rule.as_str(), |known| known.as_str())
                    .is_ok()
            }),
            Self::StructuralPredicateEnding { .. } => rules.iter().all(|rule| {
                matches!(
                    rule.as_str(),
                    "structural.ending-path" | "structural.compound-verb"
                )
            }),
            Self::NominalParticleChain {
                initial_allowed_rule_ids,
                allowed_rule_ids,
                blocked_rule_ids,
            }
            | Self::NominalCopulaEndingChain {
                initial_allowed_rule_ids,
                allowed_rule_ids,
                blocked_rule_ids,
            } => {
                rules.first().is_none_or(|rule| {
                    initial_allowed_rule_ids
                        .binary_search_by_key(&rule.as_str(), |known| known.as_str())
                        .is_ok()
                }) && rules.iter().all(|rule| {
                    allowed_rule_ids
                        .binary_search_by_key(&rule.as_str(), |known| known.as_str())
                        .is_ok()
                        && blocked_rule_ids
                            .binary_search_by_key(&rule.as_str(), |blocked| blocked.as_str())
                            .is_err()
                })
            }
        }
    }

    #[must_use]
    pub fn allows_structural_suffix(&self, suffix: &str) -> bool {
        let Self::StructuralPredicateEnding {
            allowed_suffixes, ..
        } = self
        else {
            return false;
        };
        allowed_suffixes
            .binary_search_by_key(&suffix, |known| known.as_ref())
            .is_ok()
    }

    #[must_use]
    pub fn allows_split_auxiliary_ending(&self, suffix: &str) -> bool {
        self.allows_structural_suffix(suffix)
            && crate::compile::prefinal_only_surfaces()
                .binary_search(&suffix)
                .is_err()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoreMapping {
    WholeAnchor,
    PrefixBytes(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateProgram {
    pub anchor: Box<[u8]>,
    pub core_mapping: CoreMapping,
    pub consumption: CandidateConsumption,
    pub origins: Vec<Origin>,
    pub decision: CandidateDecision,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PronounContractions {
    pub attributive: bool,
    pub topic: bool,
    pub object: bool,
}

impl CandidateProgram {
    /// Every origin is a Full POS adverb with only nonstandard spellings.
    #[must_use]
    pub fn is_redirected_adverb(&self, atom: &AtomPlan) -> bool {
        const REDIRECTS: &[&str] = include!(concat!(env!("OUT_DIR"), "/adverb_redirects.rs"));
        atom.boundary == BoundaryPolicy::Smart
            && atom.analyses.len() > 1
            && !self.origins.is_empty()
            && self.origins.iter().all(|origin| {
                atom.analyses
                    .get(usize::from(origin.analysis_index))
                    .is_some_and(|analysis| {
                        analysis.fine_pos == kfind_morph::FinePos::GeneralAdverb
                            && analysis.source == crate::AnalysisSource::FullPosLexicon
                            && REDIRECTS.binary_search(&analysis.lemma.as_ref()).is_ok()
                    })
            })
    }

    #[inline]
    #[must_use]
    pub fn checks_possibility_subject(&self, atom: &AtomPlan) -> bool {
        atom.boundary == BoundaryPolicy::Smart
            && matches!(
                self.consumption,
                CandidateConsumption::PredicateContinuation {
                    pos: PredicatePos::Verb,
                    ..
                } | CandidateConsumption::StructuralPredicateEnding {
                    pos: PredicatePos::Verb,
                    ..
                }
            )
            && self
                .origins
                .iter()
                .any(|origin| atom.is_action_itda_origin(origin))
    }

    #[must_use]
    pub fn is_attested_saisiot_component(&self) -> bool {
        matches!(self.core_mapping, CoreMapping::PrefixBytes(_))
            && self.origins.iter().any(|origin| {
                origin
                    .rule_path
                    .last()
                    .is_some_and(|rule| rule.as_str() == ATTESTED_SAISIOT_COMPONENT_RULE)
            })
    }

    #[must_use]
    pub fn uses_optional_component(&self) -> bool {
        self.consumption.composes_copula_host()
            || self.pronoun_contractions() != PronounContractions::default()
            || self.is_dependent_nominal_copula_ending()
            || self.can_extend_attached_auxiliary()
    }

    #[must_use]
    pub fn can_extend_attached_auxiliary(&self) -> bool {
        matches!(
            self.consumption,
            CandidateConsumption::PredicateContinuation {
                continuation: ContinuationState::AOrEo,
                pos: PredicatePos::Verb
                    | PredicatePos::Adjective
                    | PredicatePos::AuxiliaryVerb
                    | PredicatePos::AuxiliaryAdjective,
                ..
            }
        )
    }

    #[must_use]
    pub fn is_attributive_pronoun_contraction(&self) -> bool {
        self.pronoun_contractions().attributive
    }

    #[must_use]
    pub fn is_pronoun_topic_contraction(&self) -> bool {
        self.pronoun_contractions().topic
    }

    #[must_use]
    pub fn is_pronoun_object_contraction(&self) -> bool {
        self.pronoun_contractions().object
    }

    /// The terminal contraction rules in the original analysis paths.
    #[must_use]
    pub fn pronoun_contractions(&self) -> PronounContractions {
        let mut contractions = PronounContractions::default();
        if matches!(self.consumption, CandidateConsumption::Anchor) {
            for rule in self
                .origins
                .iter()
                .filter_map(|origin| origin.rule_path.last())
            {
                match rule.as_str() {
                    "contraction.uri-attributive-ul" => contractions.attributive = true,
                    rule if rule.starts_with("contraction.pronoun-topic-") => {
                        contractions.topic = true;
                    }
                    rule if rule.starts_with("contraction.pronoun-object-") => {
                        contractions.object = true;
                    }
                    _ => {}
                }
            }
        }
        contractions
    }

    #[must_use]
    pub fn is_dependent_nominal_copula_ending(&self) -> bool {
        matches!(
            self.consumption,
            CandidateConsumption::NominalCopulaEndingChain { .. }
        ) && self.origins.iter().any(|origin| {
            origin
                .rule_path
                .last()
                .is_some_and(|rule| rule.as_str().starts_with("contraction.dependent-"))
        })
    }

    #[must_use]
    pub fn structural_patterns(&self) -> &[QueryMorphPattern] {
        match &self.decision {
            CandidateDecision::Boundary(_) => &[],
            CandidateDecision::Structural(constraint) => &constraint.patterns,
        }
    }

    #[must_use]
    pub fn boundary(&self) -> BoundaryProof {
        self.decision.boundary()
    }

    pub fn set_boundary(&mut self, boundary: BoundaryProof) {
        match &mut self.decision {
            CandidateDecision::Boundary(current) => *current = boundary,
            CandidateDecision::Structural(constraint) => constraint.boundary = boundary,
        }
    }

    pub fn apply_structural_constraint(
        &mut self,
        analyses: &[Analysis],
        component_capability: ComponentCapability,
    ) {
        let defaults = analyses
            .iter()
            .map(Analysis::structural_pattern_defaults)
            .collect::<Vec<_>>();
        self.apply_structural_pattern_defaults(&defaults, component_capability);
    }

    pub(crate) fn apply_structural_pattern_defaults(
        &mut self,
        defaults: &[Vec<QueryMorphPattern>],
        component_capability: ComponentCapability,
    ) -> bool {
        let (patterns, uses_anchor) = self.query_morph_patterns(defaults, component_capability);
        self.decision = CandidateDecision::Structural(StructuralConstraint {
            patterns,
            boundary: self.boundary(),
        });
        uses_anchor
    }

    fn query_morph_patterns(
        &self,
        defaults: &[Vec<QueryMorphPattern>],
        component_capability: ComponentCapability,
    ) -> (Vec<QueryMorphPattern>, bool) {
        let Some((token_relation, continuation)) = self.morph_contract() else {
            return (Vec::new(), false);
        };
        let mut uses_anchor = false;
        let mut patterns = Vec::with_capacity(self.origins.len());
        for origin in &self.origins {
            let derived_contract = origin
                .rule_path
                .iter()
                .find_map(|rule| match rule.as_str() {
                    DICTIONARY_ADVERBIAL_I_RULE_ID | DICTIONARY_RELATED_ADVERB_RULE_ID => Some((
                        DataFinePos::Mag,
                        CandidateTokenRelation::Whole,
                        MorphContinuation::Exact,
                    )),
                    DICTIONARY_RELATED_NOMINAL_RULE_ID => {
                        Some((DataFinePos::Nng, token_relation, continuation))
                    }
                    _ => None,
                });
            if let Some((pos, relation, continuation)) = derived_contract {
                uses_anchor = true;
                if let Ok(surface) = std::str::from_utf8(&self.anchor) {
                    let pattern = QueryMorphPattern::new(pos, surface).with_candidate_contract(
                        relation,
                        continuation,
                        component_capability,
                    );
                    if !patterns.contains(&pattern) {
                        patterns.push(pattern);
                    }
                }
                continue;
            }
            let Some(source_patterns) = defaults.get(usize::from(origin.analysis_index)) else {
                continue;
            };
            for pattern in source_patterns {
                let pattern = pattern.clone().with_candidate_contract(
                    token_relation,
                    continuation,
                    component_capability,
                );
                if !patterns.contains(&pattern) {
                    patterns.push(pattern);
                }
            }
        }
        (patterns, uses_anchor)
    }

    fn morph_contract(&self) -> Option<(CandidateTokenRelation, MorphContinuation)> {
        Some(match &self.consumption {
            CandidateConsumption::Anchor => {
                (CandidateTokenRelation::Whole, MorphContinuation::Exact)
            }
            CandidateConsumption::PredicateContinuation {
                continuation,
                nominal_particle_transition,
                ..
            } => (
                CandidateTokenRelation::PrefixWithContinuation,
                MorphContinuation::Predicate {
                    state: *continuation,
                    nominal_particles: *nominal_particle_transition,
                },
            ),
            CandidateConsumption::StructuralPredicateEnding { .. } => (
                CandidateTokenRelation::PrefixWithContinuation,
                MorphContinuation::Predicate {
                    state: ContinuationState::Terminal,
                    nominal_particles: false,
                },
            ),
            CandidateConsumption::NominalParticleChain { .. } => (
                CandidateTokenRelation::PrefixWithContinuation,
                MorphContinuation::NominalParticles,
            ),
            CandidateConsumption::NominalCopulaEndingChain { .. } => (
                CandidateTokenRelation::PrefixWithContinuation,
                MorphContinuation::NominalCopulaEnding,
            ),
            CandidateConsumption::CopulaHostEndingCompose
            | CandidateConsumption::FusedCopulaEnding => {
                (CandidateTokenRelation::Whole, MorphContinuation::Exact)
            }
            CandidateConsumption::DirectParticleHost { .. } => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CandidateDecision {
    Boundary(BoundaryProof),
    Structural(StructuralConstraint),
}

impl CandidateDecision {
    #[must_use]
    pub const fn boundary(&self) -> BoundaryProof {
        match self {
            Self::Boundary(boundary) => *boundary,
            Self::Structural(constraint) => constraint.boundary,
        }
    }

    #[must_use]
    pub const fn is_structural(&self) -> bool {
        matches!(self, Self::Structural(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructuralConstraint {
    pub patterns: Vec<QueryMorphPattern>,
    pub boundary: BoundaryProof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoundaryProof {
    pub require_left: bool,
    pub require_right: bool,
    pub one_scalar_anchor: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Origin {
    pub analysis_index: u16,
    pub rule_path: Vec<RuleId>,
}

impl Origin {
    /// Whether this origin ends in a nominalized predicate with optional particles.
    #[must_use]
    pub fn ends_with_nominalizer(&self) -> bool {
        let ending = self
            .rule_path
            .iter()
            .rposition(|rule| !rule.as_str().starts_with("particle."));
        ending.is_some_and(|at| ends_with_nominalizer(&self.rule_path[..=at]))
    }
}

pub(crate) fn ends_with_nominalizer(rule_path: &[RuleId]) -> bool {
    rule_path.last().is_some_and(|rule| {
        matches!(
            rule.as_str(),
            "ending.nominalizer" | "ending.nominalizer-gi"
        )
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSpan {
    pub core: Range<usize>,
    pub token: Range<usize>,
    pub origins: Vec<Origin>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryDiagnostic {
    FullPosLexiconUnavailable,
    UnregisteredDaLiteralOnly { atom_index: usize, lemma: Box<str> },
    RuleVocabularyRestricted { excluded_rule_ids: Box<[RuleId]> },
}
