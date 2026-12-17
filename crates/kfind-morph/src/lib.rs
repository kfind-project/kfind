//! Korean syllable operations, lexicons, and morphology rules.

mod constraint;
mod domain;
mod inflection;
mod proof;
pub use inflection::inflection_evidence;
pub use inflection::located::locate;
pub use kfind_data::evidence::{LocatedEvidence, MorphologyEvidence};
mod lattice;
mod structure;

use kfind_data::{DataError, RuleSet, RuleSources, parse_rule_set};
use std::sync::{Arc, LazyLock};

const ENDINGS: &str = include_str!("../../../data/rules/endings.toml");
const ALTERNATIONS: &str = include_str!("../../../data/rules/alternations.toml");
const CONTRACTIONS: &str = include_str!("../../../data/rules/contractions.toml");
const DERIVATIONS: &str = include_str!("../../../data/rules/derivations.toml");
const PARTICLE_RULES: &str = include_str!("../../../data/rules/particles.toml");

#[doc(hidden)]
pub static EMBEDDED_RULES: LazyLock<Result<Arc<RuleSet>, DataError>> = LazyLock::new(|| {
    parse_rule_set(RuleSources {
        endings: ENDINGS,
        alternations: ALTERNATIONS,
        contractions: CONTRACTIONS,
        derivations: DERIVATIONS,
        particles: PARTICLE_RULES,
    })
    .map(Arc::new)
});

pub mod hangul;
pub mod particle;
pub mod predicate;

pub use constraint::{
    AdjacentSide, AdjacentTokenConstraint, CandidateSpans, CandidateTokenRelation,
    ComponentCapability, CopularFrameRole, Judgment, MorphContinuation, QueryMorphPattern,
    StructuralSignature, Uncertainty,
};
pub use domain::{
    CoarsePos, ContinuationState, EndingCategory, EndingInitial, EndingSpec, FinePos,
    LexicalAlternation, MorphFeatureMask, Origin, PredicateDerivation, PredicateEntry,
    PredicateFlags, PredicatePos, PredicatePosSet, PredicateStemClass, RuleId, SurfaceBranchSpec,
    SurfaceOverride,
};
pub use hangul::{
    Syllable, add_final, compose_syllable, decompose_syllable, drop_final, drop_last_final,
    has_final, has_rieul_final, replace_final, replace_last_final, replace_last_vowel,
};
pub use lattice::{
    DEFAULT_LATTICE_NODE_LIMIT, LocalLatticeAnalysis, LocalLatticeDecision, LocalLatticeError,
    LocalLatticeNode, LocalLatticePath, LocalLatticeReport, LocalLatticeResource,
    evaluate_local_component_decision, evaluate_local_component_paths,
};
pub use particle::{
    FinalCondition, ParticleAllomorph, ParticleChainModel, ParticleKind, ParticleMatch,
    ParticleRole, ParticleTransition, ParticleVerifier, written_particle_host_end,
};
#[cfg(feature = "syntax-diagnostics")]
pub use predicate::has_vowel_connective_surface;
pub use predicate::{
    GenerateError, PredicateContinuationMatch, generate_predicate_branches,
    generate_predicate_fallback_stems, is_omitted_copula_ending, starts_omitted_copula_ending,
    verify_copula_ending_after_nominal, verify_copula_surface_after_nominal,
    verify_predicate_continuation, verify_predicate_continuation_with_prefinal_context,
};
#[cfg(feature = "syntax-diagnostics")]
pub use structure::{
    AdjacentSyntaxEvidence, AdnominalRival, LocalConstituents, LocalNominalPhrase,
    LocalPrecisionDemand, LocalRelativeCandidate, LocalRelativeClause, LocalSyntax,
    LocalSyntaxCompatibility, LocalSyntaxEvidence, LocalSyntaxPath, LocalSyntaxRelation,
    LocalSyntaxRole, LocalVowelConnective, SyntaxRelation,
};
pub use structure::{
    BoundedTokenContext, ConstraintDecision, ConstraintOutcome, ConstraintResolver,
    ConstraintUnavailable, ConstraintViolation, PartialConstraintViolation,
    PreparedStructuralContext, PreparedTokenGraph, ProductPolicy, StructuralConstraint,
    StructuralEvidence, allows_daga_auxiliary_host, allows_go_auxiliary_host,
    has_possible_negative_connective_tail, is_negative_connective_marker, is_syntax_line_break,
    matches_negative_auxiliary_inflection, requires_matching_negative_host_class,
    requires_negative_connective,
};
