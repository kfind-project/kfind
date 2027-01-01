use crate::structure::evidence::TokenEvidence;
use crate::structure::selection::components::compound_predicate_component_is_supported;
use crate::structure::selection::runtime::{
    attached_auxiliary_is_supported, composed_nominal_subpath, is_predicate_nominalization,
    nominal_derivation_before_predicate, query_nominal_particle_path,
};
use crate::structure::{ConstraintSupport, StructuralEvidence};
use crate::{CandidateSpans, MorphContinuation, QueryMorphPattern};
use kfind_data::DataFinePos;
use std::ops::Range;

pub(super) fn collect_pattern_supports(
    evidence: &TokenEvidence,
    spans: &CandidateSpans,
    patterns: &[QueryMorphPattern],
    graph_nominal_host: Option<&Range<usize>>,
) -> Vec<ConstraintSupport> {
    let mut supports = Vec::new();
    let core_is_grammatical_suffix = evidence.grammatical_nominal_suffixes.contains(&spans.core);
    // A shorter match still needs a connected left boundary.
    let inside_predicate_ending = spans.core.start > spans.token.start
        && evidence
            .blocked_noun_starts
            .binary_search(&spans.core.start)
            .is_ok()
        && !evidence.has_nominal_source_component(&spans.core);
    let core_units = evidence.units.starting_at(spans.core.start);
    for (pattern_index, pattern) in patterns.iter().enumerate() {
        let allows_runtime = pattern.component_capability.allows_runtime()
            && !((core_is_grammatical_suffix || inside_predicate_ending)
                && pattern.fine_pos.is_nominal())
            && internal_predicate_has_join_evidence(pattern, spans, evidence);
        let support_start = supports.len();
        for unit in core_units {
            if unit.span.end != spans.core.end || unit.pos != pattern.fine_pos {
                continue;
            }
            let allowed = match unit.evidence {
                StructuralEvidence::Whole => true,
                StructuralEvidence::SourceComponent => pattern.component_capability.allows_source(),
                StructuralEvidence::RuntimeComponent => allows_runtime,
            };
            if allowed {
                supports.push(ConstraintSupport {
                    pattern_index,
                    evidence: unit.evidence,
                });
            }
        }
        if is_predicate_nominalization(pattern) {
            // The stem and its nominalization cover different source spans.
            let stem_supported = supports.len() != support_start;
            for unit in evidence
                .units
                .starting_at(spans.anchor.start)
                .iter()
                .filter(|unit| unit.span == spans.anchor && unit.pos.is_nominal())
            {
                if stem_supported
                    && !(unit.follows_verb_connective
                        && pattern.fine_pos == DataFinePos::Vv
                        && pattern.component_capability.allows_source()
                        && spans.anchor != spans.core)
                {
                    continue;
                }
                supports.push(ConstraintSupport {
                    pattern_index,
                    evidence: unit.evidence,
                });
            }
        }
        if supports.len() == support_start
            && allows_runtime
            && supports_runtime_pattern(pattern, spans, evidence, graph_nominal_host)
        {
            supports.push(ConstraintSupport {
                pattern_index,
                evidence: StructuralEvidence::RuntimeComponent,
            });
        }
    }
    supports
}

fn internal_predicate_has_join_evidence(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
) -> bool {
    if !matches!(
        pattern.fine_pos,
        DataFinePos::Vv | DataFinePos::Va | DataFinePos::Vx | DataFinePos::Vcn
    ) || !matches!(pattern.continuation, MorphContinuation::Predicate { .. })
        || spans.token.start >= spans.core.start
        || spans.core.start != spans.consumed.start
        || !evidence.has_complete_path
    {
        return true;
    }
    let crosses_base = evidence
        .derived_base_ends
        .iter()
        .any(|&end| spans.core.start < end && end < spans.core.end);
    let follows_inflection = pattern.fine_pos != DataFinePos::Vcn
        && spans.consumed.end == spans.token.end
        && ((spans.core.end < spans.consumed.end
            && evidence
                .inflected_predicate_ends
                .binary_search(&spans.core.start)
                .is_ok())
            || evidence
                .terminal_ending_positions
                .binary_search(&spans.core.start)
                .is_ok());
    !(crosses_base || follows_inflection)
        || compound_predicate_component_is_supported(pattern, spans, evidence)
        || attached_auxiliary_is_supported(pattern, spans, evidence)
}

fn requires_aligned_component_evidence(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
) -> bool {
    matches!(
        pattern.fine_pos,
        DataFinePos::Np | DataFinePos::Mm | DataFinePos::Mag | DataFinePos::Maj
    ) || (matches!(
        pattern.fine_pos,
        DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Nnb
    ) && evidence
        .runtime_nominal_derivation_spans
        .contains(&spans.core))
}

fn bare_dependent_noun_competes_with_suffix(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
) -> bool {
    pattern.fine_pos == DataFinePos::Nnb
        && spans.core.start > spans.token.start
        && spans.core.end == spans.token.end
        && spans.consumed == spans.core
        && !(evidence.has_numeral_sequence
            && evidence
                .numeric_spans
                .iter()
                .any(|part| part.end == spans.core.start))
        && (evidence
            .leading_predicate_spans
            .iter()
            .any(|stem| stem.end <= spans.core.start)
            || evidence
                .complete_nominal_particle_host
                .as_ref()
                .is_some_and(|host| host.end == spans.core.start))
}

fn supports_runtime_pattern(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
    graph_nominal_host: Option<&Range<usize>>,
) -> bool {
    supports_complete_runtime_span(pattern, spans, evidence, graph_nominal_host)
        || query_nominal_particle_path(pattern, spans)
        || composed_nominal_subpath(pattern, spans, evidence)
        || nominal_derivation_before_predicate(pattern, spans, evidence)
        || ((!requires_aligned_component_evidence(pattern, spans, evidence)
            || spans.core == spans.token)
            && evidence.runtime_spans.contains(&spans.core)
            && !bare_dependent_noun_competes_with_suffix(pattern, spans, evidence))
        || attached_auxiliary_is_supported(pattern, spans, evidence)
        || (pattern.fine_pos.is_nominal() && evidence.has_nominal_copula_host(&spans.core))
        || (!evidence.has_complete_path
            && (spans.consumed == spans.token
                || matches!(pattern.continuation, MorphContinuation::Predicate { .. })))
}

fn supports_complete_runtime_span(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
    graph_nominal_host: Option<&Range<usize>>,
) -> bool {
    match pattern.continuation {
        MorphContinuation::Exact if pattern.fine_pos == DataFinePos::Mm => {
            evidence.has_derived_modifier && spans.core == spans.token
        }
        MorphContinuation::NominalParticles => {
            spans.core == spans.token
                || (pattern.fine_pos.is_nominal()
                    && graph_nominal_host == Some(&spans.core)
                    && spans.consumed == spans.token)
        }
        MorphContinuation::Predicate { .. } => {
            spans.consumed == spans.token
                && (spans.core.start == spans.token.start || evidence.has_whole(pattern.fine_pos))
        }
        _ => false,
    }
}
