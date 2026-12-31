use crate::hangul::{JONG_NONE, replace_final};
use crate::predicate::a_or_eo_seo_suffix;
use crate::structure::graph::EdgeGraph;
use crate::structure::lexical::{
    ends_in_vowel_connective_surface, has_grammatical_particle_chain,
    is_unfusible_connective_syllable,
};
use kfind_data::ComponentPos as StructuralPos;
use std::ops::Range;

pub(super) mod nominal;
pub(super) mod numeral;
pub(super) mod predicate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::structure) enum PredicateBoundary {
    None,
    Connective,
    Purpose,
    NominalizedTopic,
}

const PREDICATE: u16 = 1;
const DERIVATION_ROOT: u16 = 2;
const DERIVED_PREDICATE: u16 = 4;
const AFTER_CONNECTIVE: u16 = 8;
const LINKED_PREDICATE: u16 = 16;
const GI_NOMINALIZER: u16 = 32;
const COPULAR_PREDICATE: u16 = 64;
const CLOSED_MODIFIER: u16 = 128;
const AFTER_PREFINAL: u16 = 256;
const OPEN_PREDICATE: u16 = PREDICATE | DERIVED_PREDICATE | LINKED_PREDICATE | COPULAR_PREDICATE;

pub(in crate::structure) struct NominalPathFacts {
    pub(in crate::structure) particle_hosts: Box<[Range<usize>]>,
    pub(in crate::structure) complete_particle_host: Option<Range<usize>>,
}

pub(in crate::structure) struct CommonPathFacts {
    pub(in crate::structure) nominal_prefix: Vec<[bool; 2]>,
    pub(in crate::structure) ending_suffix: Vec<bool>,
    pub(in crate::structure) particle_suffix: Vec<bool>,
    pub(in crate::structure) predicate_boundaries: Vec<PredicateBoundary>,
    pub(in crate::structure) exact_nominal_end: Vec<bool>,
    pub(in crate::structure) has_bound_go: bool,
    pub(in crate::structure) terminal_predicate_edge_start: Option<usize>,
    pub(in crate::structure) split_predicate_ends: Vec<usize>,
    pub(in crate::structure) terminal_ending_positions: Vec<usize>,
    pub(in crate::structure) blocked_noun_starts: Vec<usize>,
}

impl CommonPathFacts {
    pub(in crate::structure) fn collect(text: &str, graph: &EdgeGraph<'_>) -> Self {
        let mut nominal_prefix = vec![[false; 2]; text.len() + 1];
        nominal_prefix[0][0] = true;
        let mut predicate_path = vec![0; text.len() + 1];
        let mut predicate_boundaries = vec![PredicateBoundary::None; text.len() + 1];
        let mut exact_nominal_end = vec![false; text.len() + 1];
        let terminal_start = text.strip_suffix('고').map(str::len);
        let mut has_final_before_terminal = false;
        let mut terminal_predicate_edge_start = None;
        let mut split_predicate_ends = Vec::new();
        let mut terminal_ending_positions = Vec::new();
        for start in 0..text.len() {
            for edge in graph.starting_at(start) {
                let positions = graph.positions(edge);
                for has_nominal in [false, true] {
                    if !nominal_prefix[start][usize::from(has_nominal)] {
                        continue;
                    }
                    let mut next_has_nominal = has_nominal;
                    let valid = positions.iter().all(|pos| {
                        if pos.is_nominal() {
                            next_has_nominal = true;
                            true
                        } else {
                            matches!(
                                *pos,
                                StructuralPos::XPN | StructuralPos::XSN | StructuralPos::XR
                            )
                        }
                    });
                    if valid {
                        nominal_prefix[edge.span.end][usize::from(next_has_nominal)] = true;
                    }
                }

                if start == 0 {
                    exact_nominal_end[edge.span.end] |=
                        matches!(positions, [pos] if pos.is_nominal());
                }
                let state = predicate_path[start];
                // Keep the modifier on its own path. A detached ETN/ETM
                // elsewhere in the graph cannot close this prefix.
                if closes_modifier(start, state, positions)
                    || state & CLOSED_MODIFIER != 0 && positions.iter().all(|p| p.is_nominal_tag())
                {
                    predicate_path[edge.span.end] |= CLOSED_MODIFIER;
                }
                if state & OPEN_PREDICATE != 0
                    && let [
                        prefinals @ ..,
                        last @ (StructuralPos::EC | StructuralPos::EF | StructuralPos::ETM),
                    ] = positions
                    && prefinals.iter().all(|pos| *pos == StructuralPos::EP)
                {
                    if edge.span.end == text.len() {
                        let positions = text[edge.span.clone()]
                            .char_indices()
                            .map(|(offset, _)| start + offset);
                        terminal_ending_positions.extend(positions);
                    } else if *last != StructuralPos::EC {
                        split_predicate_ends.push(edge.span.end);
                    }
                }
                predicate_path[edge.span.end] |= linked_prefix_flags(start, state, positions);
                if (nominal_prefix[start][1]
                    && matches!(positions, [StructuralPos::VCP, prefinals @ ..]
                            if prefinals.iter().all(|&pos| pos == StructuralPos::EP)))
                    || (state & COPULAR_PREDICATE != 0
                        && positions.iter().all(|&pos| pos == StructuralPos::EP))
                {
                    predicate_path[edge.span.end] |= COPULAR_PREDICATE;
                }
                if edge.span.end == text.len() || terminal_start == Some(edge.span.end) {
                    let predicate = state & OPEN_PREDICATE;
                    let endings = match positions {
                        [head, endings @ ..]
                            if (start == 0 || state & AFTER_CONNECTIVE != 0)
                                && head.is_predicate() =>
                        {
                            endings
                        }
                        [StructuralPos::XSV | StructuralPos::XSA, endings @ ..]
                            if state & DERIVATION_ROOT != 0 =>
                        {
                            endings
                        }
                        [StructuralPos::VCP, endings @ ..] if nominal_prefix[start][1] => endings,
                        [host, StructuralPos::VCP, endings @ ..]
                            if start == 0 && edge.span.end == text.len() && host.is_nominal() =>
                        {
                            endings
                        }
                        _ if predicate != 0 => positions,
                        _ => &[],
                    };
                    if let [
                        prefinals @ ..,
                        last @ (StructuralPos::EC | StructuralPos::EF),
                    ] = endings
                        && prefinals.iter().all(|&pos| pos == StructuralPos::EP)
                    {
                        if edge.span.end == text.len() {
                            terminal_predicate_edge_start.get_or_insert(start);
                        } else if *last == StructuralPos::EF {
                            has_final_before_terminal = true;
                        }
                    }
                }
                if state & (DERIVED_PREDICATE | LINKED_PREDICATE) != 0
                    && positions == [StructuralPos::EC]
                    && &text[edge.span.clone()] == "게"
                    && text[edge.span.end..].chars().next().is_some_and(|initial| {
                        matches!(
                            replace_final(initial, JONG_NONE),
                            Some('되' | '돼' | '하' | '해')
                        )
                    })
                {
                    predicate_boundaries[edge.span.end] = PredicateBoundary::Connective;
                }
                let surface = &text[edge.span.clone()];
                if state & (PREDICATE | DERIVED_PREDICATE | LINKED_PREDICATE) != 0 {
                    match (surface, positions) {
                        ("기", [StructuralPos::ETN]) => {
                            predicate_path[edge.span.end] |= GI_NOMINALIZER;
                            if predicate_boundaries[edge.span.end] == PredicateBoundary::None
                                && text[edge.span.end..]
                                    .strip_prefix('위')
                                    .is_some_and(|tail| {
                                        tail.chars().next().is_some_and(|initial| {
                                            matches!(
                                                replace_final(initial, JONG_NONE),
                                                Some('하' | '해')
                                            )
                                        })
                                    })
                            {
                                predicate_boundaries[edge.span.end] = PredicateBoundary::Purpose;
                            }
                        }
                        ("긴" | "기는", [StructuralPos::ETN, StructuralPos::JX])
                            if predicate_boundaries[edge.span.end] == PredicateBoundary::None =>
                        {
                            predicate_boundaries[edge.span.end] =
                                PredicateBoundary::NominalizedTopic;
                        }
                        _ => {}
                    }
                }
                if state & GI_NOMINALIZER != 0
                    && predicate_boundaries[edge.span.end] == PredicateBoundary::None
                    && surface == "는"
                    && positions == [StructuralPos::JX]
                {
                    predicate_boundaries[edge.span.end] = PredicateBoundary::NominalizedTopic;
                }
                let ends_in_connective = if start == 0 {
                    predicate_path_ends_in_connective(positions)
                } else if state & PREDICATE != 0 {
                    ending_path_ends_in_connective(positions)
                } else {
                    None
                };
                if let Some(ends_in_connective) = ends_in_connective {
                    if ends_in_connective {
                        // An EC tag on an ending prefix does not license a fused
                        // predicate. A vowel connective or an independently aligned
                        // compound can still supply the join.
                        if positions == [StructuralPos::EC]
                            && edge.span.end < text.len()
                            && !matches!(surface, "아" | "어" | "여" | "게")
                            && graph.starting_at(start).iter().any(|other| {
                                other.span.end == text.len()
                                    && matches!(
                                        graph.positions(other),
                                        [StructuralPos::EC
                                            | StructuralPos::EF
                                            | StructuralPos::ETM]
                                    )
                            })
                        {
                            continue;
                        }
                        // These ending analyses do not license an attached predicate.
                        // An aligned compound can still supply the join independently.
                        if positions == [StructuralPos::EC]
                            && matches!(surface, "다" | "는" | "았" | "었" | "였")
                            && graph.starting_at(start).iter().any(|other| {
                                other.span.end == edge.span.end
                                    && matches!(
                                        (surface, graph.positions(other)),
                                        ("다", [StructuralPos::EF])
                                            | ("는", [StructuralPos::ETM])
                                            | ("았" | "었" | "였", [StructuralPos::EP])
                                    )
                            })
                        {
                            continue;
                        }
                        // A fused one-syllable predicate can license an internal join
                        // through an aligned ending or a possible vowel contraction.
                        if start == 0
                            && edge.span.end < text.len()
                            && matches!(
                                positions,
                                [StructuralPos::VV | StructuralPos::VA, StructuralPos::EC]
                            )
                            && is_unfusible_connective_syllable(surface)
                            && graph.components(edge).next().is_none()
                        {
                            continue;
                        }
                        predicate_boundaries[edge.span.end] = PredicateBoundary::Connective;
                        predicate_path[edge.span.end] |= AFTER_CONNECTIVE;
                        let tail = &text[edge.span.end..];
                        if tail.starts_with(['서', '선'])
                            && ends_in_vowel_connective_surface(surface)
                            && matches!(
                                positions,
                                [
                                    StructuralPos::VV | StructuralPos::VA | StructuralPos::VX,
                                    StructuralPos::EC,
                                ]
                            )
                            && let Some(ending) = a_or_eo_seo_suffix(tail)
                            && graph.starting_at(start).iter().any(|extended| {
                                let boundary = extended.span.end.saturating_sub(edge.span.end);
                                (boundary == '서'.len_utf8() || boundary == ending.len())
                                    && graph.positions(extended) == positions
                            })
                            && (ending.len() == tail.len()
                                || has_grammatical_particle_chain(ending, &tail[ending.len()..]))
                        {
                            let positions = ending
                                .char_indices()
                                .map(|(offset, _)| edge.span.end + offset);
                            terminal_ending_positions.extend(positions);
                        }
                    } else {
                        predicate_path[edge.span.end] |= PREDICATE;
                        if positions.last() == Some(&StructuralPos::EP) {
                            predicate_path[edge.span.end] |= AFTER_PREFINAL;
                        }
                    }
                }
            }
        }

        let mut ending_suffix = vec![false; text.len() + 1];
        let mut blocked_noun_starts = Vec::new();
        let mut particle_suffix = vec![false; text.len() + 1];
        ending_suffix[text.len()] = true;
        particle_suffix[text.len()] = true;
        for start in (0..text.len()).rev() {
            if predicate_path[start] == PREDICATE
                && nominal_prefix[start] == [false, false]
                && bare_stem_before_auxiliary(text, graph, start)
            {
                blocked_noun_starts.push(start);
            }
            // Check each reachable prefinal boundary once, after all alternatives have arrived.
            let mut after_prefinal = predicate_path[start]
                & (AFTER_PREFINAL | CLOSED_MODIFIER | AFTER_CONNECTIVE)
                == AFTER_PREFINAL
                && nominal_prefix[start] == [false, false];
            for edge in graph.starting_at(start) {
                let split = edge.span.end;
                if after_prefinal
                    && split < text.len()
                    && particle_suffix[split]
                    && graph.positions(edge) == [StructuralPos::EC]
                    && graph.starting_at(split).iter().any(|p| {
                        p.span.end == text.len() && graph.positions(p) == [StructuralPos::JX]
                    })
                    && has_grammatical_particle_chain(&text[start..split], &text[split..])
                    && !has_alternate_root_boundary(graph, start)
                {
                    blocked_noun_starts.push(start);
                    after_prefinal = false;
                }
                if ending_suffix[edge.span.end]
                    && graph.positions(edge).iter().all(|pos| pos.is_ending())
                {
                    ending_suffix[start] = true;
                }
                // A stem that also serves as a derivation root cannot stand
                // bare before a noun. Keep independent nominal and modifier paths.
                if terminal_predicate_edge_start == Some(edge.span.end)
                    && ending_suffix[edge.span.end]
                    && predicate_path[start] & (PREDICATE | DERIVATION_ROOT | CLOSED_MODIFIER)
                        == (PREDICATE | DERIVATION_ROOT)
                    && nominal_prefix[start] == [true, false]
                    && !exact_nominal_end[text.len()]
                    && matches!(
                        graph.positions(edge),
                        [StructuralPos::XSA | StructuralPos::XSV]
                    )
                    && !has_alternate_root_boundary(graph, start)
                {
                    blocked_noun_starts.push(start);
                }
                if particle_suffix[edge.span.end]
                    && graph.positions(edge).iter().all(|pos| pos.is_particle())
                {
                    particle_suffix[start] = true;
                }
            }
        }

        let has_bound_go = terminal_start.is_some_and(|start| {
            let continues = predicate_path[start] & OPEN_PREDICATE != 0;
            graph.starting_at(start).iter().any(|edge| {
                edge.span.end == text.len()
                    && ((continues && graph.positions(edge) == [StructuralPos::EC])
                        || (has_final_before_terminal
                            && graph.positions(edge) == [StructuralPos::JKQ]))
            })
        });

        terminal_ending_positions.sort_unstable();
        terminal_ending_positions.dedup();
        for &start in &terminal_ending_positions {
            if nominal_prefix[start] == [false, false]
                && predicate_path[start] & CLOSED_MODIFIER == 0
            {
                blocked_noun_starts.push(start);
            }
        }
        blocked_noun_starts.sort_unstable();
        blocked_noun_starts.dedup();
        Self {
            nominal_prefix,
            ending_suffix,
            particle_suffix,
            predicate_boundaries,
            exact_nominal_end,
            has_bound_go,
            terminal_predicate_edge_start,
            split_predicate_ends,
            terminal_ending_positions,
            blocked_noun_starts,
        }
    }

    pub(in crate::structure) fn nominal_paths(&self, text: &str) -> NominalPathFacts {
        let mut particle_hosts = Vec::new();
        let mut complete_particle_host = None;
        for split in text.char_indices().map(|(offset, _)| offset).skip(1) {
            if self.exact_nominal_end[split] && self.particle_suffix[split] {
                particle_hosts.push(0..split);
            }
            if self.nominal_prefix[split][1] && self.particle_suffix[split] {
                complete_particle_host = Some(0..split);
            }
        }
        NominalPathFacts {
            particle_hosts: particle_hosts.into_boxed_slice(),
            complete_particle_host,
        }
    }
}

fn bare_stem_before_auxiliary(text: &str, graph: &EdgeGraph<'_>, start: usize) -> bool {
    use crate::hangul::{JONG_BIEUP, JONG_DIGEUT, JONG_HIEUH, JONG_SIOT};
    let tail = &text[start..];
    if !tail.starts_with(['아', '어']) {
        return false;
    }
    let Some(last) = text[..start]
        .chars()
        .next_back()
        .and_then(crate::decompose_syllable)
    else {
        return false;
    };
    // For alternating stems the surface and a POS tag alone are insufficient.
    if matches!(
        last.jongseong,
        JONG_NONE | JONG_BIEUP | JONG_DIGEUT | JONG_HIEUH | JONG_SIOT
    ) || crate::predicate::is_light_vowel(last.jungseong) != tail.starts_with('아')
        || graph.starting_at(0).iter().any(|e| {
            e.span.end < start
                || (e.span.end == start
                    && !matches!(graph.positions(e), [StructuralPos::VV | StructuralPos::VA]))
        })
    {
        return false;
    }
    let join = start + '어'.len_utf8();
    graph
        .starting_at(start)
        .iter()
        .any(|e| e.span.end == join && graph.positions(e) == [StructuralPos::EC])
        && graph.starting_at(join).iter().any(|aux| {
            graph.positions(aux) == [StructuralPos::VX]
                && graph.starting_at(aux.span.end).iter().any(|end| {
                    end.span.end == text.len()
                        && matches!(
                            graph.positions(end),
                            [StructuralPos::EC
                                | StructuralPos::EF
                                | StructuralPos::ETM
                                | StructuralPos::ETN]
                        )
                })
        })
}

fn has_alternate_root_boundary(graph: &EdgeGraph<'_>, end: usize) -> bool {
    graph.starting_at(0).iter().any(|edge| {
        if edge.span.end != end {
            return false;
        }
        let positions = graph.positions(edge);
        matches!(
            positions,
            [StructuralPos::XPN | StructuralPos::MM | StructuralPos::NNBC]
        ) || predicate_path_ends_in_connective(positions) == Some(true)
    })
}

fn closes_modifier(start: usize, state: u16, positions: &[StructuralPos]) -> bool {
    let [prefix @ .., StructuralPos::ETN | StructuralPos::ETM] = positions else {
        return false;
    };
    let prefinals = match prefix {
        [head, rest @ ..] if start == 0 && head.is_predicate() => rest,
        [StructuralPos::XSV | StructuralPos::XSA, rest @ ..] if state & DERIVATION_ROOT != 0 => {
            rest
        }
        _ if state & OPEN_PREDICATE != 0 => prefix,
        _ => return false,
    };
    prefinals.iter().all(|&pos| pos == StructuralPos::EP)
}

fn linked_prefix_flags(start: usize, state: u16, positions: &[StructuralPos]) -> u16 {
    if (start == 0 || state & AFTER_CONNECTIVE != 0)
        && matches!(positions, [StructuralPos::NNG | StructuralPos::XR])
    {
        return DERIVATION_ROOT;
    }
    let active = DERIVED_PREDICATE | LINKED_PREDICATE;
    if state & (DERIVATION_ROOT | AFTER_CONNECTIVE | active) == 0 {
        return 0;
    }
    let (end, next) = if state & DERIVATION_ROOT != 0
        && let [StructuralPos::XSV | StructuralPos::XSA, endings @ ..] = positions
    {
        (ending_path_ends_in_connective(endings), DERIVED_PREDICATE)
    } else if state & AFTER_CONNECTIVE != 0
        && matches!(positions, [StructuralPos::VV | StructuralPos::VA, ..])
    {
        (
            predicate_path_ends_in_connective(positions),
            LINKED_PREDICATE,
        )
    } else {
        (ending_path_ends_in_connective(positions), state & active)
    };
    match end {
        Some(true) if next != 0 => AFTER_CONNECTIVE,
        Some(false) => next,
        _ => 0,
    }
}

fn predicate_path_ends_in_connective(positions: &[StructuralPos]) -> Option<bool> {
    let (first, positions) = positions.split_first()?;
    if !matches!(*first, StructuralPos::VV | StructuralPos::VA) {
        return None;
    }
    ending_positions_end_in_connective(positions)
}

fn ending_path_ends_in_connective(positions: &[StructuralPos]) -> Option<bool> {
    ending_positions_end_in_connective(positions)
}

fn ending_positions_end_in_connective(positions: &[StructuralPos]) -> Option<bool> {
    let mut connective = false;
    for &position in positions {
        match position {
            StructuralPos::EP if !connective => {}
            StructuralPos::EC if !connective => connective = true,
            _ => return None,
        }
    }
    Some(connective)
}

pub(in crate::structure) fn forward_positions(text_len: usize, graph: &EdgeGraph<'_>) -> Vec<bool> {
    forward_positions_with_prefix(text_len, graph, 0)
}

pub(in crate::structure) fn forward_positions_with_prefix(
    text_len: usize,
    graph: &EdgeGraph<'_>,
    prefix_end: usize,
) -> Vec<bool> {
    let mut forward = vec![false; text_len + 1];
    forward[0] = true;
    forward[prefix_end] = true;
    // 간선은 시작 위치 순이고 길이가 양수이므로 시작점의 도달 여부가 먼저 확정된다.
    for edge in graph.edges() {
        if forward[edge.span.start] {
            forward[edge.span.end] = true;
        }
    }
    forward
}

pub(in crate::structure) fn complete_edges(
    graph: &EdgeGraph<'_>,
    forward: &mut [bool],
) -> Vec<bool> {
    let mut complete = vec![false; graph.edges().len()];
    if forward.last() != Some(&true) {
        // 미완성 어절의 성분 검사는 시작점까지 도달한 경로를 그대로 사용한다.
        return complete;
    }
    // 도달한 끝점 중 어절 끝으로 이어지는 것만 남긴다. 같은 시작점의 간선을
    // 모두 검사한 뒤 해당 시작점의 도달 여부를 갱신한다.
    for start in (0..forward.len() - 1).rev() {
        if !forward[start] {
            continue;
        }
        let mut connected = false;
        for index in graph.starting_range(start) {
            let reaches_end = forward[graph.edges()[index].span.end];
            complete[index] = reaches_end;
            connected |= reaches_end;
        }
        forward[start] = connected;
    }
    complete
}

#[test]
fn complete_paths_match_independent_reachability() {
    // 다섯 위치 사이의 모든 순방향 간선 조합에서 숫자 접두와 미완성 경로도 검사한다.
    let spans: Vec<_> = (0..4)
        .flat_map(|a| (a + 1..=4).map(move |b| a..b))
        .collect();
    for subset in 0..1 << spans.len() {
        let edges = spans
            .iter()
            .enumerate()
            .filter(|(i, _)| subset & (1 << i) != 0)
            .map(|(_, span)| (span.clone(), &[StructuralPos::NNG][..]))
            .collect();
        let graph = EdgeGraph::from_test_edges(4, edges);
        let mut reachable = [[false; 5]; 5];
        for (i, row) in reachable.iter_mut().enumerate() {
            row[i] = true;
        }
        for edge in graph.edges() {
            reachable[edge.span.start][edge.span.end] = true;
        }
        for k in 0..5 {
            for i in 0..5 {
                for j in 0..5 {
                    reachable[i][j] |= reachable[i][k] && reachable[k][j];
                }
            }
        }
        for prefix in 0..5 {
            let mut forward = forward_positions_with_prefix(4, &graph, prefix);
            let expected = (0..5)
                .map(|i| reachable[0][i] || reachable[prefix][i])
                .collect::<Vec<_>>();
            assert_eq!(forward, expected);
            let complete = complete_edges(&graph, &mut forward);
            if !expected[4] {
                assert_eq!(forward, expected);
            }
            for (edge, actual) in graph.edges().iter().zip(complete) {
                assert_eq!(
                    actual,
                    expected[edge.span.start] && reachable[edge.span.end][4]
                );
            }
        }
    }
}
