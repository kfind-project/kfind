use crate::structure::evidence::TokenEvidence;
use crate::structure::lexical::{
    complete_nominal_host, complete_nominal_particle_host, complete_suffix, copular_frame,
    exact_analysis_starts_with_pos, has_copular_adnominal_split, has_exact_sequence,
    has_grammatical_particle_chain, nominal_particle_hosts,
};
use crate::structure::probes::{has_longer_attached_progressive_verb, has_longer_reo_predicate};
use crate::structure::selection::components::{
    attached_nominal_suffix_is_supported, component_is_shadowed_by_predicate,
    compound_predicate_component_is_supported, has_grammatical_particle_component,
    has_nominal_copula_tail, modifier_led_nominal_component_is_on_component_path,
    nominal_component_is_supported, nominal_prefix_is_shadowed_by_predicate,
    proper_noun_dependent_noun_frame, runtime_nominal_component_is_supported,
    unaligned_nominal_prefix_is_inside_noun,
};
use crate::structure::selection::runtime::{
    composed_nominal_subpath, has_complete_nominal_tail, is_predicate_nominalization,
    nominal_derivation_before_predicate, nominalization_conflicts_with_nominal_host,
    query_nominal_particle_path, runtime_position_is_supported,
};
use crate::structure::{BoundedTokenContext, ConstraintSupport, StructuralEvidence};
use crate::{CandidateSpans, MorphContinuation, QueryMorphPattern};
use kfind_data::{ComponentPos as StructuralPos, ComponentResource, DataFinePos};
use std::ops::Range;

pub(super) mod components;
pub(super) mod runtime;

#[derive(Clone, Debug)]
pub(in crate::structure) enum StructureSelection {
    Whole,
    NominalWhole,
    NominalSpan {
        selected: Range<usize>,
        allow_components: bool,
        allow_whole_nominal_source_components: bool,
        has_whole_adverb_or_adjective_connective: bool,
    },
    CopularFrame {
        nominal: Range<usize>,
        copula: Range<usize>,
        allow_whole_nominal: bool,
    },
    NumericUnit {
        unit: Range<usize>,
        tail: Option<super::lexical::NumericTail>,
    },
    NumeralSequence {
        fallback: Box<StructureSelection>,
    },
    AdnominalDerivation {
        fallback: Box<StructureSelection>,
    },
    RuntimeCompatible {
        graph_nominal_host: Option<Range<usize>>,
    },
}

impl StructureSelection {
    pub(in crate::structure) fn graph_nominal_host(&self) -> Option<&Range<usize>> {
        match self {
            Self::RuntimeCompatible { graph_nominal_host } => graph_nominal_host.as_ref(),
            Self::NumeralSequence { fallback } => fallback.graph_nominal_host(),
            Self::AdnominalDerivation { fallback } => fallback.graph_nominal_host(),
            _ => None,
        }
    }

    pub(in crate::structure) fn accepts(
        &self,
        support: &ConstraintSupport,
        spans: &CandidateSpans,
        patterns: &[QueryMorphPattern],
        text: &str,
        evidence: &TokenEvidence,
        bound_noun_conflict: &std::cell::OnceCell<bool>,
    ) -> bool {
        let Some(pattern) = patterns.get(support.pattern_index) else {
            return false;
        };
        // 지정사 앞에 용언 어간만 있으면 그 어간을 체언으로 쓸 수 없다.
        // 지정사의 첫 음절까지 걸친 명사(높이)는 앞말의 근거가 되지 않는다.
        if support.evidence == StructuralEvidence::RuntimeComponent
            && pattern.fine_pos == DataFinePos::Vcp
            && spans.token.start < spans.core.start
        {
            let host = spans.token.start..spans.core.start;
            let mut bare_stem = false;
            for unit in evidence.units.starting_at(host.start) {
                if unit.span.end <= host.end && unit.pos.is_nominal() {
                    bare_stem = false;
                    break;
                }
                // 여러 품사가 한 음절에 융합되면 어간의 끝을 그 음절 끝으로 볼 수 없다.
                if unit.span == host && unit.aligned_pos && unit.pos.is_predicate() {
                    bare_stem = true;
                }
            }
            if bare_stem && !evidence.has_nominal_copula_host(&host) {
                return false;
            }
        }
        if support.evidence == StructuralEvidence::RuntimeComponent
            && matches!(pattern.fine_pos, DataFinePos::Vv | DataFinePos::Vx)
            && components::crosses_bare_verb_stem(pattern, spans, text, evidence)
        {
            return false;
        }
        // A shorter nominal host plus a particle cannot invalidate a complete
        // phrase with independently aligned constituents.
        if let Some(accepted) =
            components::nominal_boundary_decision(pattern, spans, text, evidence, support.evidence)
        {
            return accepted;
        }
        if support.evidence == StructuralEvidence::RuntimeComponent
            && matches!(pattern.fine_pos, DataFinePos::Nng | DataFinePos::Nnp)
            && evidence.crosses_declared_nominal_boundary(&spans.token, &spans.core)
        {
            // 파생 용언의 core는 접미사까지 포함하므로 명사 경계와 다르다.
            let root_end = pattern.lexical_form.len();
            let derived = matches!(pattern.continuation, MorphContinuation::Predicate { .. })
                && spans.consumed == spans.token
                && spans.core.start == 0
                && root_end < spans.core.end
                && evidence.derived_base_ends.binary_search(&root_end).is_ok()
                && text.starts_with(pattern.lexical_form.as_ref())
                && !evidence.crosses_declared_nominal_boundary(&spans.token, &(0..root_end));
            if !derived {
                return false;
            }
        }
        if support.evidence == StructuralEvidence::RuntimeComponent
            && matches!(
                pattern.fine_pos,
                DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Nnb
            )
            && spans.core.start > spans.token.start
            && spans.consumed.end == spans.token.end
            && (evidence.has_longer_aligned_nominal_tail(&spans.core)
                || evidence.has_pronoun_host_for_nominal_tail(spans))
            && !evidence.has_nominal_source_component(&spans.core)
        {
            return false;
        }
        if is_predicate_nominalization(pattern)
            && spans.consumed.end < spans.token.end
            && nominalization_conflicts_with_nominal_host(
                spans,
                text,
                evidence,
                support.evidence,
                pattern.fine_pos,
            )
        {
            return false;
        }
        if evidence.has_bound_go
            && support.evidence == StructuralEvidence::RuntimeComponent
            && pattern.fine_pos.is_nominal()
            && spans.core == spans.consumed
            && spans.core.start > spans.token.start
            && spans.core.end == spans.token.end
            && pattern.lexical_form.chars().count() == 1
            && !evidence
                .units
                .all()
                .iter()
                .any(|unit| unit.evidence == StructuralEvidence::Whole && unit.pos.is_nominal())
        {
            return false;
        }
        if support.evidence == StructuralEvidence::RuntimeComponent
            && spans.core.start == spans.token.start
            && spans.consumed == spans.core
            && spans.core.end < spans.token.end
            && matches!(pattern.fine_pos, DataFinePos::Np | DataFinePos::Nr)
            && !evidence.has_nominal_copula_host(&spans.core)
        {
            let has_longer_predicate = evidence
                .leading_predicate_spans
                .iter()
                .any(|part| part.end > spans.core.end);
            if pattern.fine_pos == DataFinePos::Nr {
                if (has_longer_predicate || has_longer_reo_predicate(text, spans.core.end))
                    && !has_competing_numeral_path(text, spans, evidence)
                {
                    return false;
                }
            } else {
                if ((has_longer_predicate
                    && !evidence.leading_predicate_spans.contains(&spans.core))
                    || has_longer_reo_predicate(text, spans.core.end)
                    || has_longer_attached_progressive_verb(text, spans.core.end))
                    && !evidence.has_whole_nominal_source_component(&spans.core, pattern.fine_pos)
                    && !has_nominal_copula_tail(text, &spans.core, spans.token.end, evidence)
                {
                    return false;
                }
                if (has_longer_predicate
                    || evidence
                        .nominal_derivation_predicate_prefixes
                        .iter()
                        .any(|part| part.end > spans.core.end)
                    || evidence
                        .adnominal_derivation_suffix_starts
                        .iter()
                        .any(|start| *start > spans.core.end))
                    && !has_complete_nominal_tail(&spans.core, &spans.token, evidence)
                {
                    return false;
                }
            }
        }
        if query_nominal_particle_path(pattern, spans) {
            return true;
        }
        // 다른 체언 경계와 겹쳐도 일반 명사에서 끝까지 파생되는 별개의 활용을 보존한다.
        if support.evidence == StructuralEvidence::RuntimeComponent
            && pattern.fine_pos == DataFinePos::Nng
            && spans.core.start == spans.token.start
            && spans.core.end < spans.consumed.end
            && spans.consumed.end < spans.token.end
            && pattern.lexical_form.chars().nth(1).is_some()
            && evidence
                .derived_base_ends
                .binary_search(&spans.core.end)
                .is_ok()
            && evidence
                .units
                .starting_at(spans.core.start)
                .iter()
                .any(|unit| {
                    unit.span == spans.core && unit.pos == DataFinePos::Nng && unit.aligned_pos
                })
        {
            return true;
        }
        // Runtime composition must preserve the boundaries of longer lexical nouns.
        if support.evidence == StructuralEvidence::RuntimeComponent
            && unaligned_nominal_prefix_is_inside_noun(pattern, spans, text, evidence)
        {
            return false;
        }
        if composed_nominal_subpath(pattern, spans, evidence) {
            return true;
        }
        if nominal_derivation_before_predicate(pattern, spans, evidence) {
            return true;
        }
        if support.evidence == StructuralEvidence::RuntimeComponent
            && nominal_prefix_is_shadowed_by_predicate(pattern, spans, text, evidence)
        {
            return false;
        }
        if matches!(pattern.fine_pos, DataFinePos::Va | DataFinePos::Vcn)
            && support.evidence == StructuralEvidence::RuntimeComponent
            && spans.core.start > spans.token.start
            && evidence
                .leading_predicate_spans
                .iter()
                .any(|stem| stem.end >= spans.core.end)
        {
            return false;
        }
        let compound_predicate =
            compound_predicate_component_is_supported(pattern, spans, evidence);
        if support.evidence == StructuralEvidence::RuntimeComponent
            && pattern.fine_pos.is_predicate()
            && evidence.grammatical_nominal_suffixes.contains(&spans.core)
            && !compound_predicate
            && !evidence.has_whole_predicate()
        {
            return false;
        }
        if support.evidence == StructuralEvidence::RuntimeComponent
            && matches!(
                pattern.fine_pos,
                DataFinePos::Vv | DataFinePos::Va | DataFinePos::Vx | DataFinePos::Vcn
            )
            && spans.consumed != spans.token
            && evidence
                .units
                .starting_at(spans.token.start)
                .iter()
                .any(|unit| {
                    unit.evidence == StructuralEvidence::Whole
                        && matches!(unit.pos, DataFinePos::Nng | DataFinePos::Nnp)
                })
            && !evidence
                .units
                .starting_at(spans.token.start)
                .iter()
                .any(|unit| unit.span == spans.token && unit.pos.is_predicate())
            && !(compound_predicate && text[..spans.core.start].ends_with(['아', '어', '여']))
        {
            return false;
        }
        let selected_nominal = match self {
            Self::NominalWhole => Some(&spans.token),
            Self::NominalSpan { selected, .. } => Some(selected),
            Self::RuntimeCompatible {
                graph_nominal_host: Some(selected),
            } if *selected == spans.token => Some(selected),
            _ => None,
        };
        if support.evidence == StructuralEvidence::RuntimeComponent
            && matches!(
                pattern.fine_pos,
                DataFinePos::Vv | DataFinePos::Va | DataFinePos::Vx
            )
            && selected_nominal.is_some_and(|span| {
                span.start < spans.core.start
                    && spans.core.start < span.end
                    && !evidence
                        .leading_predicate_spans
                        .iter()
                        .any(|stem| stem.end >= span.end)
            })
            && !evidence.has_whole_predicate()
            && !(compound_predicate && text[..spans.core.start].ends_with(['아', '어', '여']))
        {
            return false;
        }
        let selected_nominal_particle_tail = matches!(
            self,
            Self::NominalSpan { selected, .. } if selected.end == spans.core.start
        ) && !evidence.has_whole_predicate();
        if compound_predicate
            && support.evidence == StructuralEvidence::RuntimeComponent
            && let Self::NominalSpan { selected, .. } = self
            && selected.end < spans.core.start
            && evidence.units.starting_at(selected.end).iter().any(|unit| {
                unit.pos.is_particle() && unit.aligned_pos && spans.core.end <= unit.span.end
            })
            && has_grammatical_particle_chain(&text[selected.clone()], &text[selected.end..])
            && !evidence.has_whole_predicate()
        {
            return false;
        }
        if !matches!(
            self,
            Self::NominalWhole | Self::AdnominalDerivation { .. } | Self::NumeralSequence { .. }
        ) && !selected_nominal_particle_tail
            && compound_predicate
        {
            return true;
        }
        match self {
            Self::Whole => support.evidence == StructuralEvidence::Whole,
            Self::NominalWhole => {
                support.evidence == StructuralEvidence::Whole && pattern.fine_pos.is_nominal()
            }
            Self::NominalSpan {
                selected,
                allow_components,
                allow_whole_nominal_source_components,
                has_whole_adverb_or_adjective_connective,
            } => {
                // 체언과 조사의 경계가 있어도 어절 전체에 맞는 부사 질의가 성립한다.
                ((support.evidence == StructuralEvidence::Whole
                    || (pattern.fine_pos == DataFinePos::Mag
                        && matches!(pattern.continuation, MorphContinuation::NominalParticles)))
                    && spans.core == spans.token
                    && spans.consumed == spans.token)
                    || (pattern.fine_pos.is_nominal()
                        && !component_is_shadowed_by_predicate(
                            support.evidence,
                            pattern,
                            spans,
                            text,
                            evidence,
                        )
                        && ((*allow_whole_nominal_source_components
                            && support.evidence == StructuralEvidence::SourceComponent
                            && evidence.has_whole_nominal_source_component(
                                &spans.core,
                                pattern.fine_pos,
                            ))
                            || (matches!(
                                pattern.fine_pos,
                                DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Nnb
                            ) && !evidence.has_whole_analysis(&spans.token)
                                && (modifier_led_nominal_component_is_on_component_path(
                                    &spans.core,
                                    selected,
                                    text,
                                    evidence,
                                ) || (selected.start == spans.token.start
                                    && selected.end == spans.core.start
                                    && modifier_led_nominal_component_is_on_component_path(
                                        &spans.core,
                                        &spans.token,
                                        text,
                                        evidence,
                                    )
                                    && !components::overlaps_selected_particle(
                                        spans, selected, text, evidence,
                                    ))))
                            || (spans.core == *selected
                                && (support.evidence != StructuralEvidence::RuntimeComponent
                                    || spans.consumed != spans.core
                                    || spans.core.start != spans.token.start
                                    || spans.core.end == spans.token.end
                                    || (!has_whole_adverb_or_adjective_connective
                                        && !has_unverified_particle_suffix(
                                            selected,
                                            text,
                                            evidence,
                                            pattern.fine_pos,
                                        )
                                        && !has_verbal_go_after_closed_host(
                                            selected, text, evidence,
                                        ))))
                            || (selected.end == spans.core.start
                                && matches!(
                                    pattern.fine_pos,
                                    DataFinePos::Nng | DataFinePos::Nnp
                                )
                                && matches!(
                                    pattern.continuation,
                                    MorphContinuation::NominalParticles
                                )
                                && spans.consumed.end == spans.token.end
                                && text[spans.core.clone()].chars().nth(1).is_some()
                                && text[selected.clone()].chars().nth(1).is_some()
                                && !evidence.has_whole_analysis(&spans.token)
                                && evidence.units.starting_at(spans.core.start).iter().any(
                                    |unit| unit.span == spans.core && unit.pos == pattern.fine_pos,
                                ))
                            || (evidence.nominal_particle_hosts.contains(&spans.core)
                                && spans.consumed == spans.token
                                && matches!(
                                    pattern.continuation,
                                    MorphContinuation::NominalParticles
                                ))
                            || (spans.core.start == selected.start
                                && spans.consumed.end == selected.end
                                && has_grammatical_particle_component(
                                    &(spans.core.end..selected.end),
                                    &spans.core,
                                    text,
                                    evidence,
                                ))
                            || attached_nominal_suffix_is_supported(pattern, spans, evidence)
                            || ((nominal_component_is_supported(
                                *allow_components,
                                support.evidence,
                                spans,
                                selected,
                                evidence,
                                pattern.fine_pos,
                                &pattern.lexical_form,
                            ) || proper_noun_dependent_noun_frame(
                                pattern, spans, selected, evidence,
                            )) && spans.core.start >= selected.start
                                && spans.core.end <= selected.end
                                && spans.core != *selected)))
                    || (is_predicate_nominalization(pattern)
                        && spans.anchor.start >= selected.start
                        && spans.anchor.end <= selected.end
                        && (spans.consumed.end == spans.token.end
                            || spans.anchor.start > selected.start
                            || (spans.anchor.end < selected.end
                                && evidence.has_nominal_source_component(&spans.anchor))
                            || (spans.anchor != spans.token
                                && evidence.units.all().iter().any(|unit| {
                                    unit.span == spans.token
                                        && unit.evidence == StructuralEvidence::Whole
                                        && unit.pos.is_nominal()
                                }))))
                    || (matches!(pattern.continuation, MorphContinuation::Predicate { .. })
                        && (spans.core.start == selected.start
                            || (pattern.fine_pos == DataFinePos::Vcp
                                && spans.core.start == selected.end
                                && (spans.consumed.end > spans.core.end
                                    || matches!(
                                        pattern.continuation,
                                        MorphContinuation::Predicate {
                                            state: crate::ContinuationState::Terminal,
                                            ..
                                        }
                                    ))))
                        && spans.consumed.end == spans.token.end
                        && runtime_position_is_supported(pattern, spans, text, evidence))
                    || (matches!(pattern.fine_pos, DataFinePos::Np | DataFinePos::Nr)
                        && spans.core == *selected
                        && spans.consumed.end == spans.token.end)
            }
            Self::CopularFrame {
                nominal,
                copula,
                allow_whole_nominal,
            } => {
                ((spans.core == *nominal || (*allow_whole_nominal && spans.core == spans.token))
                    && pattern.fine_pos.is_nominal())
                    || (spans.core == *copula && pattern.fine_pos == DataFinePos::Vcp)
            }
            Self::NumericUnit { unit, tail } => {
                ((matches!(pattern.fine_pos, DataFinePos::Nnb | DataFinePos::Nr)
                    || (pattern.fine_pos == DataFinePos::Nng
                        && matches!(tail, Some(super::lexical::NumericTail::Suffix { .. }))))
                    && spans.core == *unit
                    && (tail.is_some() || spans.consumed.end == spans.token.end))
                    || (pattern.fine_pos == DataFinePos::Nnb
                        && matches!(tail, Some(super::lexical::NumericTail::Dependent(span)) if spans.core == *span)
                        && spans.consumed.end == spans.token.end)
            }
            Self::NumeralSequence { fallback } => {
                (pattern.fine_pos == DataFinePos::Nr
                    && evidence.numeric_spans.contains(&spans.core))
                    || fallback.accepts(
                        support,
                        spans,
                        patterns,
                        text,
                        evidence,
                        bound_noun_conflict,
                    )
            }
            Self::AdnominalDerivation { fallback } => {
                !(support.evidence == StructuralEvidence::RuntimeComponent
                    && pattern.fine_pos.is_nominal()
                    && evidence
                        .adnominal_derivation_suffix_starts
                        .binary_search(&spans.core.start)
                        .is_ok())
                    && fallback.accepts(
                        support,
                        spans,
                        patterns,
                        text,
                        evidence,
                        bound_noun_conflict,
                    )
            }
            Self::RuntimeCompatible { graph_nominal_host } => match support.evidence {
                StructuralEvidence::Whole => true,
                StructuralEvidence::SourceComponent => {
                    (graph_nominal_host.is_some()
                        || !pattern.fine_pos.is_nominal()
                        || !evidence.has_complete_path
                        || !evidence.nominal_source_host_is_disconnected(
                            &spans.core,
                            pattern.fine_pos,
                            text,
                        ))
                        && !component_is_shadowed_by_predicate(
                            support.evidence,
                            pattern,
                            spans,
                            text,
                            evidence,
                        )
                }
                StructuralEvidence::RuntimeComponent => {
                    let overlaps_predicate_ending = graph_nominal_host.is_none()
                        && pattern.fine_pos == DataFinePos::Nnb
                        && spans.core.start > spans.token.start
                        && spans.core == spans.consumed
                        && spans.core.end == spans.token.end
                        && evidence
                            .terminal_predicate_edge_start
                            .is_some_and(|start| start < spans.core.start)
                        && !evidence.has_nominal_source_component(&spans.core);
                    !overlaps_predicate_ending
                        && !(pattern.fine_pos == DataFinePos::Nnb
                            && spans.core == spans.consumed
                            && spans.core.end == spans.token.end
                            && graph_nominal_host.as_ref().is_some_and(|host| {
                                host.end == spans.core.start
                                    && runtime::unaligned_particle_tail(host, spans, text, evidence)
                            }))
                        && !(pattern.fine_pos.is_nominal()
                            && *bound_noun_conflict.get_or_init(|| {
                                components::unlicensed_bound_noun_before_copula(
                                    spans, text, evidence,
                                )
                            }))
                        && !component_is_shadowed_by_predicate(
                            support.evidence,
                            pattern,
                            spans,
                            text,
                            evidence,
                        )
                        && runtime_position_is_supported(pattern, spans, text, evidence)
                        && runtime_nominal_component_is_supported(
                            pattern,
                            spans,
                            evidence,
                            graph_nominal_host.as_ref(),
                        )
                }
            },
        }
    }
}

fn has_competing_numeral_path(
    text: &str,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
) -> bool {
    let core = &spans.core;
    let end = spans.token.end;
    if evidence.has_whole_nominal_path
        || !evidence.nominal_particle_hosts.is_empty()
        || evidence.numeric_spans.contains(core)
        || evidence.has_whole_nominal_source_component(core, DataFinePos::Nr)
        || has_nominal_copula_tail(text, core, end, evidence)
    {
        return true;
    }
    // 수사 뒤나 다음 체언 뒤에서 시작하는 별도 용언은 보존한다.
    // 지정사 간선은 앞 체언과 실제로 결합해 어절을 닫는지 확인한다.
    evidence.units.starting_at(core.end).iter().any(|unit| {
        unit.pos.is_predicate()
            || (unit.pos.is_nominal()
                && evidence
                    .units
                    .starting_at(unit.span.end)
                    .iter()
                    .any(|next| {
                        next.pos.is_predicate()
                            && (next.pos != DataFinePos::Vcp
                                || has_nominal_copula_tail(text, &unit.span, end, evidence))
                    }))
    }) || has_complete_nominal_tail(core, &spans.token, evidence)
}

fn has_unverified_particle_suffix(
    host: &Range<usize>,
    text: &str,
    evidence: &TokenEvidence,
    pos: DataFinePos,
) -> bool {
    let stem = &text[host.clone()];
    let suffix = &text[host.end..];
    let suffix_units = evidence.units.starting_at(host.end);
    suffix_units
        .iter()
        .any(|unit| unit.span.end == text.len() && unit.pos.is_particle())
        && !suffix_units.iter().any(|unit| {
            unit.aligned_pos && unit.span.end == text.len() && unit.pos == DataFinePos::Mag
        })
        && evidence.nominal_honorific_suffix_start != Some(host.end)
        && !has_grammatical_particle_chain(stem, suffix)
        && !has_nominal_copula_tail(text, host, text.len(), evidence)
        // A particle reading does not invalidate a separate NNG + XSV/XSA + ending path.
        && !(pos == DataFinePos::Nng
            && stem.chars().nth(1).is_some()
            && evidence.derived_base_ends.binary_search(&host.end).is_ok()
            && evidence.units.starting_at(host.start).iter().any(|unit| {
                unit.aligned_pos && unit.pos == pos && unit.span == *host
            }))
}

fn has_verbal_go_after_closed_host(
    host: &Range<usize>,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    evidence.has_bound_go
        && &text[host.end..] == "고"
        && text[host.clone()]
            .chars()
            .next_back()
            .is_some_and(crate::hangul::has_final)
        && evidence.leading_predicate_spans.contains(host)
        && !evidence.has_nominal_source_component(host)
}

pub(in crate::structure) fn select_structure(
    resource: &ComponentResource,
    context: BoundedTokenContext<'_>,
    evidence: &TokenEvidence,
) -> StructureSelection {
    let demonstrative = matches!(context.current, "이" | "그" | "저");
    // The Standard Korean Dictionary licenses nominal modifiers for 때문 (NIKL 313417).
    if demonstrative
        && evidence.has_whole(DataFinePos::Np)
        && context
            .next
            .and_then(|next| next.strip_prefix("때문"))
            .is_some_and(|tail| {
                has_exact_sequence(resource, "때문", &[StructuralPos::NNB])
                    && (tail.is_empty()
                        || (has_grammatical_particle_chain("때문", tail)
                            && complete_suffix(resource, tail, StructuralPos::is_particle))
                        || crate::verify_copula_surface_after_nominal('문', tail))
            })
    {
        return StructureSelection::NominalWhole;
    }
    let (next_starts_nominal, adjacent_nominal) = context.next.map_or((false, false), |next| {
        let mut exact_nominal = false;
        let mut exact_competitor = false;
        resource.common_prefix_positions(next.as_bytes(), |length, positions| {
            if length != next.len() {
                return;
            }
            let Some(pos) = positions.first().copied() else {
                return;
            };
            exact_nominal |= pos.is_nominal_tag();
            exact_competitor |= !pos.is_nominal_tag();
        });
        let complete_nominal = complete_nominal_host(resource, next)
            || complete_nominal_particle_host(resource, next).is_some();
        let particle_hosts = nominal_particle_hosts(resource, next);
        let starts_nominal = !particle_hosts.is_empty()
            || (!exact_competitor && (exact_nominal || complete_nominal));
        (
            starts_nominal,
            exact_nominal || complete_nominal || !particle_hosts.is_empty(),
        )
    });
    let particle_host = evidence.nominal_particle_hosts.last().cloned();
    if !context.next_separated_by_list_punctuation
        && evidence.has_whole(DataFinePos::Mm)
        && (adjacent_nominal
            || context.next.is_some_and(|next| {
                next.char_indices().skip(1).any(|(split, _)| {
                    let (host, copula) = next.split_at(split);
                    !crate::is_omitted_copula_ending(copula)
                        && host.chars().next_back().is_some_and(|last| {
                            crate::verify_copula_surface_after_nominal(last, copula)
                        })
                        && complete_nominal_host(resource, host)
                })
            }))
    {
        return StructureSelection::RuntimeCompatible {
            graph_nominal_host: evidence.complete_nominal_particle_host.clone(),
        };
    }
    if let Some((nominal, copula)) = copular_frame(resource, context) {
        let allow_whole_nominal = !context.next.is_some_and(|next| {
            crate::structure::lexical::complete_dependent_phrase(resource, next)
        });
        return StructureSelection::CopularFrame {
            nominal,
            copula,
            allow_whole_nominal,
        };
    }
    if evidence.has_whole(DataFinePos::Mag)
        && particle_host.is_none()
        && context.next.is_some_and(|next| {
            exact_analysis_starts_with_pos(resource, next, StructuralPos::is_predicate_tag)
        })
        && has_copular_adnominal_split(resource, context.current)
    {
        return StructureSelection::Whole;
    }
    if !evidence.has_numeral_sequence
        && let Some(unit) = evidence.numeric_spans.first()
    {
        return StructureSelection::NumericUnit {
            unit: unit.clone(),
            tail: evidence.numeric_tail.clone(),
        };
    }
    if let Some(path) = super::lexical::spaced_calendar_path(resource, context) {
        return StructureSelection::NumericUnit {
            unit: path.unit,
            tail: path.tail,
        };
    }
    let fallback = if let Some(host) = particle_host {
        let allow_components = false;
        let allow_whole_nominal_source_components =
            host != (0..context.current.len()) && evidence.has_whole_nominal_source_components;
        StructureSelection::NominalSpan {
            selected: host,
            allow_components,
            allow_whole_nominal_source_components,
            has_whole_adverb_or_adjective_connective: evidence.has_whole(DataFinePos::Mag)
                || evidence.has_whole(DataFinePos::Maj)
                || has_exact_sequence(
                    resource,
                    context.current,
                    &[StructuralPos::VA, StructuralPos::EC],
                ),
        }
    } else {
        let graph_nominal_host = evidence.complete_nominal_particle_host.clone().or_else(|| {
            let mut whole_positions = evidence
                .units
                .starting_at(0)
                .iter()
                .filter(|unit| unit.evidence == StructuralEvidence::Whole)
                .map(|unit| unit.pos);
            let nominal = |pos| matches!(pos, DataFinePos::Nng | DataFinePos::Nnp);
            (whole_positions.next().is_some_and(nominal) && whole_positions.all(nominal))
                .then_some(0..context.current.len())
        });
        StructureSelection::RuntimeCompatible { graph_nominal_host }
    };
    let fallback = if next_starts_nominal && !evidence.adnominal_derivation_suffix_starts.is_empty()
    {
        StructureSelection::AdnominalDerivation {
            fallback: Box::new(fallback),
        }
    } else {
        fallback
    };
    if evidence.has_numeral_sequence {
        StructureSelection::NumeralSequence {
            fallback: Box::new(fallback),
        }
    } else {
        fallback
    }
}
