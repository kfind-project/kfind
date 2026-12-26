use super::PredicateBoundary;
use crate::structure::graph::EdgeGraph;
use crate::structure::lexical::{ends_in_vowel_connective_surface, has_exact_sequence};
use kfind_data::{ComponentPos as StructuralPos, DataFinePos};
use std::ops::Range;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::structure) struct PredicateComponent {
    pub(in crate::structure) start: usize,
    pub(in crate::structure) end: usize,
    pub(in crate::structure) pos: DataFinePos,
    pub(in crate::structure) declared: bool,
}

pub(in crate::structure) fn supports_compound_predicate_component(
    components: &[PredicateComponent],
    span: &Range<usize>,
    accepts_pos: impl Fn(DataFinePos) -> bool,
    has_whole_modifier: impl Fn() -> bool,
) -> bool {
    let start = components
        .partition_point(|component| (component.start, component.end) < (span.start, span.end));
    components[start..]
        .iter()
        .take_while(|component| component.start == span.start && component.end == span.end)
        .any(|component| {
            accepts_pos(component.pos) && (component.declared || !has_whole_modifier())
        })
}

#[derive(Clone, Copy)]
#[repr(usize)]
enum CompoundTailState {
    BareOrAdnominal,
    Prefinal,
    Ending,
    Particle,
}

const COMPOUND_TAIL_STATE_COUNT: usize = 4;
const COMPOUND_TAIL_CONTINUATIONS: [CompoundTailState; 3] = [
    CompoundTailState::BareOrAdnominal,
    CompoundTailState::Ending,
    CompoundTailState::Particle,
];

pub(in crate::structure) fn compound_predicate_components(
    text: &str,
    resource: &kfind_data::ComponentResource,
    graph: &EdgeGraph<'_>,
    predicate_boundaries: &[PredicateBoundary],
    terminal_ending_positions: &[usize],
) -> Box<[PredicateComponent]> {
    let text_len = text.len();
    let edges = graph.edges();
    let mut suffix = vec![[false; COMPOUND_TAIL_STATE_COUNT]; text_len + 1];
    suffix[text_len] = [true; COMPOUND_TAIL_STATE_COUNT];
    suffix[text_len][CompoundTailState::Prefinal as usize] = false;
    for start in (0..text_len).rev() {
        for edge in graph.starting_at(start) {
            for state in COMPOUND_TAIL_CONTINUATIONS {
                let Some(next) = advance_compound_tail_suffix(state, graph.positions(edge)) else {
                    continue;
                };
                suffix[start][state as usize] |= suffix[edge.span.end][next as usize];
            }
        }
        // Both states need another ending before a particle. A prefinal cannot stop.
        suffix[start][CompoundTailState::Prefinal as usize] =
            suffix[start][CompoundTailState::BareOrAdnominal as usize];
    }

    let mut components = Vec::new();
    let mut whole_adjectival_adnominal = false;
    let mut whole_action_predicate = false;
    for edge in graph.starting_at(0) {
        let positions = graph.positions(edge);
        if edge.span.end == text_len {
            match positions {
                [StructuralPos::VA, prefinals @ .., StructuralPos::ETM]
                    if prefinals
                        .iter()
                        .all(|&position| position == StructuralPos::EP) =>
                {
                    whole_adjectival_adnominal = true;
                }
                [StructuralPos::VV | StructuralPos::VX, ..] => whole_action_predicate = true,
                _ => {}
            }
        }
        // 맛-있다처럼 합성 어간 자체가 VA인 항목에는 연결 어미가 없다.
        // 앞 명사와 뒤 형용사가 모두 정렬된 사전 분석에서만 경계를 연다.
        if positions == [StructuralPos::VA]
            && suffix[edge.span.end][CompoundTailState::BareOrAdnominal as usize]
        {
            let mut parts = graph.components(edge);
            if let (Some(noun), Some(tail), None) = (parts.next(), parts.next(), parts.next())
                && noun.pos == "NNG"
                && tail.pos == "VA"
                && noun.span == (0..tail.span.start)
                && tail.span.end == edge.span.end
            {
                components.push(PredicateComponent {
                    start: tail.span.start,
                    end: tail.span.end,
                    pos: DataFinePos::Va,
                    declared: true,
                });
            }
            continue;
        }
        let Some((pos, state)) = compound_tail_inside_analysis(positions) else {
            continue;
        };
        if !suffix[edge.span.end][state as usize] {
            continue;
        }
        components.extend(
            graph
                .components(edge)
                .filter(|component| DataFinePos::parse(component.pos) == Some(pos))
                .map(|component| PredicateComponent {
                    start: edge.span.start + component.span.start,
                    end: edge.span.start + component.span.end,
                    pos,
                    declared: true,
                }),
        );
    }
    let requires_declared_verb_tail = whole_adjectival_adnominal && !whole_action_predicate;
    for edge in edges
        .iter()
        .filter(|edge| predicate_boundaries[edge.span.start] != PredicateBoundary::None)
    {
        let Some((&first, suffix_positions)) = graph.positions(edge).split_first() else {
            continue;
        };
        if predicate_boundaries[edge.span.start] == PredicateBoundary::NominalizedTopic
            && !matches!(first, StructuralPos::VV | StructuralPos::VA)
        {
            continue;
        }
        let Some(pos) = first.fine_pos().filter(|pos| pos.is_predicate()) else {
            continue;
        };
        // A fused VV+EC edge can belong to the inner verb of a compound
        // before an attached auxiliary. Verify the lexical split and outer ending.
        if first == StructuralPos::VV
            && suffix_positions == [StructuralPos::EC]
            && edge.span.end < text_len
            && graph
                .starting_at(edge.span.end)
                .iter()
                .any(|next| graph.positions(next).first() == Some(&StructuralPos::VX))
            && crate::structure::compound::has_attached_head(resource, text, &edge.span)
        {
            components.push(PredicateComponent {
                start: edge.span.start,
                end: edge.span.end,
                pos,
                declared: false,
            });
        }
        if requires_declared_verb_tail
            && first == StructuralPos::VV
            && edge.span.end == text_len
            && matches!(suffix_positions, [prefinals @ .., StructuralPos::ETM]
                if prefinals.iter().all(|&position| position == StructuralPos::EP))
        {
            continue;
        }
        // 같은 범위의 어간 단독 노드에도 동일한 연결 경계가 필요하다.
        if edge.span.end == text_len
            && matches!(first, StructuralPos::VV | StructuralPos::VX)
            && matches!(suffix_positions, [] | [StructuralPos::ETM])
            && crate::structure::lexical::splits_prefixed_noun(
                resource,
                text,
                &text[..edge.span.start],
            )
        {
            continue;
        }
        // A vowel connective before a free predicate cannot by itself explain
        // the spelling inside a verified ending. Require a lexical compound.
        if matches!(first, StructuralPos::VV | StructuralPos::VA)
            && terminal_ending_positions
                .binary_search(&edge.span.start)
                .is_ok()
            && !graph.starting_at(0).iter().any(|head| {
                (head.span.end == text_len
                    && edge.span.end == text_len
                    && first == StructuralPos::VV
                    && suffix_positions == [StructuralPos::ETM]
                    && graph.positions(head) == [StructuralPos::VV, StructuralPos::ETM])
                    || head.span.end >= edge.span.end
                        && graph.positions(head) == [first]
                        && suffix[head.span.end][CompoundTailState::BareOrAdnominal as usize]
            })
            && !(first == StructuralPos::VV
                && suffix_positions == [StructuralPos::EP]
                && has_contracted_past_stem(resource, &text[..edge.span.end], edge.span.start))
        {
            continue;
        }
        let Some(state) =
            advance_compound_tail_suffix(CompoundTailState::BareOrAdnominal, suffix_positions)
        else {
            continue;
        };
        if !suffix[edge.span.end][state as usize] {
            continue;
        }
        components.push(PredicateComponent {
            start: edge.span.start,
            end: edge.span.end,
            pos,
            declared: false,
        });
        components.extend(
            graph
                .components(edge)
                .filter(|component| DataFinePos::parse(component.pos) == Some(pos))
                .map(|component| PredicateComponent {
                    start: edge.span.start + component.span.start,
                    end: edge.span.start + component.span.end,
                    pos,
                    declared: false,
                }),
        );
    }
    components.sort_unstable();
    components.dedup();
    components.into_boxed_slice()
}

pub(in crate::structure) fn compound_predicate_pos(
    positions: &[StructuralPos],
) -> Option<DataFinePos> {
    compound_tail_inside_analysis(positions).map(|(pos, _)| pos)
}

fn has_contracted_past_stem(
    resource: &kfind_data::ComponentResource,
    past: &str,
    split: usize,
) -> bool {
    // 대었 → 댔처럼 어간의 모음이 그대로 남는 합성 경계만 확인한다.
    let prefix = &past[..split];
    ends_in_vowel_connective_surface(prefix)
        && (has_exact_sequence(resource, prefix, &[StructuralPos::VV, StructuralPos::EC])
            || prefix
                .strip_suffix(['아', '어', '여'])
                .is_some_and(|base| has_exact_sequence(resource, base, &[StructuralPos::VV])))
        && past
            .chars()
            .next_back()
            .and_then(crate::decompose_syllable)
            .is_some_and(|s| s.jongseong == crate::hangul::JONG_SSANGSIOT)
        && crate::hangul::drop_last_final(past).is_some_and(|stem| {
            has_exact_sequence(resource, &stem, &[StructuralPos::VV])
                && has_exact_sequence(resource, &stem[split..], &[StructuralPos::VV])
        })
}

fn compound_tail_inside_analysis(
    positions: &[StructuralPos],
) -> Option<(DataFinePos, CompoundTailState)> {
    let (first, positions) = positions.split_first()?;
    first.fine_pos().filter(|pos| pos.is_predicate())?;
    let mut connective = false;
    for (index, &position) in positions.iter().enumerate() {
        if position.is_ending() {
            connective = position == StructuralPos::EC;
            continue;
        }
        let pos = position.fine_pos().filter(|pos| pos.is_predicate())?;
        if !connective {
            return None;
        }
        let mut state = CompoundTailState::BareOrAdnominal;
        for &suffix in &positions[index + 1..] {
            state = advance_compound_tail_position(state, suffix)?;
        }
        return Some((pos, state));
    }
    None
}

fn advance_compound_tail_suffix(
    mut state: CompoundTailState,
    positions: &[StructuralPos],
) -> Option<CompoundTailState> {
    for &pos in positions {
        state = advance_compound_tail_position(state, pos)?;
    }
    Some(state)
}

fn advance_compound_tail_position(
    state: CompoundTailState,
    pos: StructuralPos,
) -> Option<CompoundTailState> {
    match (state, pos) {
        (
            CompoundTailState::BareOrAdnominal
            | CompoundTailState::Prefinal
            | CompoundTailState::Ending,
            pos,
        ) if pos.is_ending() => Some(match pos {
            StructuralPos::EP => CompoundTailState::Prefinal,
            StructuralPos::ETM => CompoundTailState::BareOrAdnominal,
            _ => CompoundTailState::Ending,
        }),
        (CompoundTailState::Ending | CompoundTailState::Particle, pos) if pos.is_particle() => {
            Some(CompoundTailState::Particle)
        }
        _ => None,
    }
}

pub(in crate::structure) fn attached_auxiliary_spans(
    text_len: usize,
    graph: &EdgeGraph<'_>,
    predicate_boundaries: &[PredicateBoundary],
    ending_suffix: &[bool],
    has_complete_path: bool,
) -> Box<[Range<usize>]> {
    let edges = graph.edges();

    let mut spans = edges
        .iter()
        .filter(|edge| {
            let mut positions = graph.positions(edge).iter().copied();
            predicate_boundaries[edge.span.start] == PredicateBoundary::Connective
                && positions.next() == Some(StructuralPos::VX)
                && positions.all(StructuralPos::is_ending)
                && ending_suffix[edge.span.end]
        })
        .map(|edge| edge.span.clone())
        .collect::<Vec<_>>();
    spans.extend(
        edges
            .iter()
            .filter(|edge| {
                edge.span == (0..text_len)
                    && is_attached_auxiliary_whole_path(graph.positions(edge))
            })
            .map(|edge| edge.span.clone()),
    );
    if has_complete_path {
        spans.push(0..text_len);
    }
    spans.sort_unstable_by_key(|span| (span.start, span.end));
    spans.dedup();
    spans.into_boxed_slice()
}

#[derive(Clone, Copy)]
#[repr(usize)]
enum AttachedAuxiliaryState {
    Start,
    Root,
    Predicate,
    Connective,
    Auxiliary,
    AuxiliaryEnding,
}

const ATTACHED_AUXILIARY_STATES: [AttachedAuxiliaryState; 6] = [
    AttachedAuxiliaryState::Start,
    AttachedAuxiliaryState::Root,
    AttachedAuxiliaryState::Predicate,
    AttachedAuxiliaryState::Connective,
    AttachedAuxiliaryState::Auxiliary,
    AttachedAuxiliaryState::AuxiliaryEnding,
];
const ATTACHED_AUXILIARY_STATE_COUNT: usize = ATTACHED_AUXILIARY_STATES.len();

pub(in crate::structure) fn has_complete_attached_auxiliary_path(
    text_len: usize,
    graph: &EdgeGraph<'_>,
) -> bool {
    has_attached_auxiliary_path_ending_in(text_len, graph, StructuralPos::is_ending)
}

pub(in crate::structure) fn has_attached_auxiliary_path_ending_in(
    text_len: usize,
    graph: &EdgeGraph<'_>,
    accepts_ending: impl Fn(StructuralPos) -> bool,
) -> bool {
    attached_auxiliary_head_end(text_len, graph, accepts_ending).is_some()
}

pub(in crate::structure) fn attached_auxiliary_head_end(
    text_len: usize,
    graph: &EdgeGraph<'_>,
    accepts_ending: impl Fn(StructuralPos) -> bool,
) -> Option<usize> {
    let mut reachable = vec![[false; ATTACHED_AUXILIARY_STATE_COUNT]; text_len + 1];
    reachable[text_len][AttachedAuxiliaryState::AuxiliaryEnding as usize] = true;
    for start in (1..text_len).rev() {
        for edge in graph.starting_at(start) {
            let positions = graph.positions(edge);
            if edge.span.end == text_len && !positions.last().copied().is_some_and(&accepts_ending)
            {
                continue;
            }
            for state in ATTACHED_AUXILIARY_STATES {
                if let Some(next) = advance_attached_auxiliary_path(state, positions) {
                    reachable[start][state as usize] |= reachable[edge.span.end][next as usize];
                }
            }
        }
    }
    graph
        .starting_at(0)
        .iter()
        .filter(|edge| {
            let positions = graph.positions(edge);
            (edge.span.end < text_len || positions.last().copied().is_some_and(&accepts_ending))
                && advance_attached_auxiliary_path(AttachedAuxiliaryState::Start, positions)
                    .is_some_and(|state| reachable[edge.span.end][state as usize])
        })
        .map(|edge| edge.span.end)
        .max()
}

fn advance_attached_auxiliary_path(
    mut state: AttachedAuxiliaryState,
    positions: &[StructuralPos],
) -> Option<AttachedAuxiliaryState> {
    for &pos in positions {
        state = match (state, pos) {
            (AttachedAuxiliaryState::Start, StructuralPos::VV | StructuralPos::VA) => {
                AttachedAuxiliaryState::Predicate
            }
            (AttachedAuxiliaryState::Start, StructuralPos::XR) => AttachedAuxiliaryState::Root,
            (AttachedAuxiliaryState::Root, StructuralPos::XSV | StructuralPos::XSA) => {
                AttachedAuxiliaryState::Predicate
            }
            (AttachedAuxiliaryState::Predicate | AttachedAuxiliaryState::Connective, pos)
                if pos.is_ending() =>
            {
                if pos == StructuralPos::EC {
                    AttachedAuxiliaryState::Connective
                } else {
                    AttachedAuxiliaryState::Predicate
                }
            }
            (AttachedAuxiliaryState::Connective, StructuralPos::VX) => {
                AttachedAuxiliaryState::Auxiliary
            }
            (AttachedAuxiliaryState::Auxiliary, pos) if pos.is_ending() => {
                AttachedAuxiliaryState::AuxiliaryEnding
            }
            (AttachedAuxiliaryState::AuxiliaryEnding, pos) if pos.is_ending() => {
                AttachedAuxiliaryState::AuxiliaryEnding
            }
            _ => return None,
        };
    }
    Some(state)
}

pub(in crate::structure) fn is_attached_auxiliary_whole_path(positions: &[StructuralPos]) -> bool {
    let mut positions = positions.iter().copied();
    match positions.next() {
        Some(StructuralPos::VV | StructuralPos::VA) => {}
        Some(StructuralPos::XR)
            if matches!(
                positions.next(),
                Some(StructuralPos::XSV | StructuralPos::XSA)
            ) => {}
        _ => return false,
    }

    let mut connective_before_auxiliary = false;
    for position in &mut positions {
        if position == StructuralPos::VX {
            return connective_before_auxiliary
                && positions.next().is_some_and(StructuralPos::is_ending)
                && positions.all(StructuralPos::is_ending);
        }
        if !position.is_ending() {
            return false;
        }
        connective_before_auxiliary = position == StructuralPos::EC;
    }
    false
}

pub(in crate::structure) fn leading_predicate_spans(
    graph: &EdgeGraph<'_>,
    ending_suffix: &[bool],
    attached_auxiliary_head: Option<usize>,
) -> Box<[Range<usize>]> {
    let mut spans = graph
        .edges()
        .iter()
        .filter_map(|edge| {
            let mut positions = graph.positions(edge).iter().copied();
            (edge.span.start == 0
                && positions.next().is_some_and(StructuralPos::is_predicate)
                && positions.all(StructuralPos::is_ending)
                && ending_suffix[edge.span.end])
                .then(|| edge.span.clone())
        })
        .chain(attached_auxiliary_head.map(|end| 0..end))
        .collect::<Vec<_>>();
    spans.sort_unstable_by_key(|span| (span.start, span.end));
    spans.dedup();
    spans.into_boxed_slice()
}
