use crate::predicate::ha_aspirates_after;
use crate::structure::graph::EdgeGraph;
use crate::structure::lexical::has_grammatical_particle_chain;
use crate::structure::paths::CommonPathFacts;
use crate::verify_copula_surface_after_nominal;
use kfind_data::ComponentPos as StructuralPos;
use std::ops::Range;

const MECAB_UNWRITTEN_HA_ANALYSES: &[(&str, &[StructuralPos])] =
    include!("../../../../../data/rules/mecab-unwritten-ha-analyses.rs");

const NOMINAL_ADVERB_COMPONENTS: &[(&str, &str)] =
    include!("../../../../../data/rules/nikl-nominal-adverb-components.rs");

pub(in crate::structure) fn runtime_nominal_derivation_spans(
    text: &str,
    graph: &EdgeGraph<'_>,
    complete: &[bool],
    ending_suffix: &[bool],
) -> Box<[Range<usize>]> {
    let edges = graph.edges();
    let mut spans = graph
        .starting_range(0)
        .filter(|&index| {
            let edge = &edges[index];
            let positions = graph.positions(edge);
            complete[index]
                && positions.last().is_some_and(|pos| match *pos {
                    StructuralPos::MAG
                        if graph.starting_range(edge.span.end).any(|next| {
                            complete[next]
                                && graph.positions(&edges[next]).first()
                                    == Some(&StructuralPos::XSN)
                        }) =>
                    {
                        true
                    }
                    StructuralPos::XR | StructuralPos::MAG => {
                        has_complete_derivational_ending(edge.span.end, graph, ending_suffix)
                            || (*pos == StructuralPos::XR
                                && text.len() == edge.span.end + '히'.len_utf8()
                                && is_root_derived_adverb(text, graph))
                    }
                    pos if pos.is_nominal() => {
                        graph.starting_range(edge.span.end).any(|next_index| {
                            let next = &edges[next_index];
                            complete[next_index]
                                && graph.positions(next).first().is_some_and(|pos| {
                                    pos.is_predicate_tag()
                                        || matches!(*pos, StructuralPos::XSV | StructuralPos::XSA)
                                })
                        })
                    }
                    _ => false,
                })
        })
        .map(|index| edges[index].span.clone())
        .collect::<Vec<_>>();
    spans.sort_unstable_by_key(|span| (span.start, span.end));
    spans.dedup();
    spans.into_boxed_slice()
}

// 표준 389244. 명사에서 직접 파생된 부사와 어근에 -히가 붙은 부사를 구별한다.
fn is_root_derived_adverb(text: &str, graph: &EdgeGraph<'_>) -> bool {
    text.strip_suffix('히').is_some_and(|root| {
        !NOMINAL_ADVERB_COMPONENTS.contains(&(root, text))
            && graph.starting_at(0).iter().any(|whole| {
                whole.span.end == text.len() && graph.positions(whole) == [StructuralPos::MAG]
            })
    })
}

fn has_complete_derivational_ending(
    start: usize,
    graph: &EdgeGraph<'_>,
    ending_suffix: &[bool],
) -> bool {
    graph.starting_at(start).iter().any(|edge| {
        graph
            .positions(edge)
            .split_first()
            .is_some_and(|(&first, endings)| {
                matches!(first, StructuralPos::XSV | StructuralPos::XSA)
                    && ending_suffix[edge.span.end]
                    && (!endings.is_empty() || edge.span.end + 1 < ending_suffix.len())
                    && endings.iter().all(|pos| pos.is_ending())
            })
    })
}

#[derive(Clone, Copy)]
#[repr(usize)]
enum NominalDerivationState {
    Start,
    Nominal,
    DerivedNominal,
}

const NOMINAL_DERIVATION_STATE_COUNT: usize = 3;

fn nominal_derivation_state(index: usize) -> NominalDerivationState {
    match index {
        0 => NominalDerivationState::Start,
        1 => NominalDerivationState::Nominal,
        2 => NominalDerivationState::DerivedNominal,
        _ => unreachable!("invalid nominal derivation state"),
    }
}

fn advance_nominal_derivation(
    state: NominalDerivationState,
    pos: StructuralPos,
) -> Option<NominalDerivationState> {
    match (state, pos) {
        (NominalDerivationState::Start, pos) if pos.is_nominal() => {
            Some(NominalDerivationState::Nominal)
        }
        (NominalDerivationState::Nominal, pos) if pos.is_nominal() => {
            Some(NominalDerivationState::Nominal)
        }
        (
            NominalDerivationState::Nominal | NominalDerivationState::DerivedNominal,
            StructuralPos::XSN,
        ) => Some(NominalDerivationState::DerivedNominal),
        _ => None,
    }
}

pub(in crate::structure) fn nominal_derivation_predicate_prefixes(
    text_len: usize,
    graph: &EdgeGraph<'_>,
    ending_suffix: &[bool],
) -> Box<[Range<usize>]> {
    let mut nominal_prefix = vec![[false; NOMINAL_DERIVATION_STATE_COUNT]; text_len + 1];
    nominal_prefix[0][NominalDerivationState::Start as usize] = true;
    for start in 0..text_len {
        for edge in graph.starting_at(start) {
            for state_index in 0..NOMINAL_DERIVATION_STATE_COUNT {
                if !nominal_prefix[start][state_index] {
                    continue;
                }
                let Some(next) = graph.positions(edge).iter().copied().try_fold(
                    nominal_derivation_state(state_index),
                    advance_nominal_derivation,
                ) else {
                    continue;
                };
                nominal_prefix[edge.span.end][next as usize] = true;
            }
        }
    }

    let mut prefixes = (0..text_len)
        .filter(|&end| {
            nominal_prefix[end][NominalDerivationState::DerivedNominal as usize]
                && has_complete_derivational_ending(end, graph, ending_suffix)
        })
        .map(|end| 0..end)
        .collect::<Vec<_>>();
    prefixes.sort_unstable_by_key(|span| (span.start, span.end));
    prefixes.dedup();
    prefixes.into_boxed_slice()
}

pub(in crate::structure) struct DerivationBoundaries {
    pub suffix_starts: Box<[usize]>,
    pub adnominal_starts: Box<[usize]>,
    pub base_ends: Box<[usize]>,
}

fn mecab_has_unwritten_ha(surface: &str, positions: &[StructuralPos]) -> bool {
    let start = MECAB_UNWRITTEN_HA_ANALYSES.partition_point(|&(word, _)| word < surface);
    MECAB_UNWRITTEN_HA_ANALYSES[start..]
        .iter()
        .take_while(|&&(word, _)| word == surface)
        .any(|&(_, analysis)| analysis == positions)
}

#[derive(Clone, Copy, Default)]
struct EndingPaths {
    adnominal: bool,
    complete: bool,
}

fn closes_predicate(positions: &[StructuralPos], end: usize, suffix: &[EndingPaths]) -> bool {
    if end + 1 == suffix.len() {
        matches!(positions, [prefinals @ .., StructuralPos::EF | StructuralPos::EC | StructuralPos::ETM | StructuralPos::ETN]
            if prefinals.iter().all(|&pos| pos == StructuralPos::EP))
    } else {
        suffix[end].complete && positions.iter().all(|&pos| pos == StructuralPos::EP)
    }
}

pub(in crate::structure) fn derivation_boundaries(
    text: &str,
    graph: &EdgeGraph<'_>,
    common_nominal_prefix: &[[bool; 2]],
    complete: &[bool],
) -> DerivationBoundaries {
    let text_len = text.len();

    let mut suffix = vec![EndingPaths::default(); text_len + 1];
    for start in (0..text_len).rev() {
        let mut paths = EndingPaths::default();
        for edge in graph.starting_at(start) {
            let positions = graph.positions(edge);
            paths.adnominal |=
                ending_path_reaches_adnominal_boundary(positions, edge.span.end, text_len, &suffix);
            paths.complete |= closes_predicate(positions, edge.span.end, &suffix);
            if paths.adnominal && paths.complete {
                break;
            }
        }
        suffix[start] = paths;
    }

    let mut suffix_starts = Vec::new();
    let mut adnominal_starts = Vec::new();
    let mut base_ends = Vec::new();
    for (index, edge) in graph.edges().iter().enumerate() {
        let positions = graph.positions(edge);
        let [StructuralPos::XSV | StructuralPos::XSA, endings @ ..] = positions else {
            continue;
        };
        let start = edge.span.start;
        let [root, nominal] = common_nominal_prefix[start];
        if (root || nominal)
            && ending_path_reaches_adnominal_boundary(endings, edge.span.end, text_len, &suffix)
        {
            adnominal_starts.push(start);
        }
        if !complete[index]
            || (!endings.is_empty()
                && ha_aspirates_after(&text[..start])
                && graph.components(edge).next().is_none()
                && mecab_has_unwritten_ha(&text[edge.span.clone()], positions))
        {
            continue;
        }
        suffix_starts.push(start);
        if closes_predicate(endings, edge.span.end, &suffix)
            && (nominal
                || (root
                    && graph.starting_at(0).iter().any(|base| {
                        base.span.end == start && graph.positions(base) == [StructuralPos::XR]
                    })))
        {
            base_ends.push(start);
        }
    }
    // EdgeGraph groups all analyses with the same start.
    suffix_starts.dedup();
    adnominal_starts.dedup();
    base_ends.dedup();
    DerivationBoundaries {
        suffix_starts: suffix_starts.into_boxed_slice(),
        adnominal_starts: adnominal_starts.into_boxed_slice(),
        base_ends: base_ends.into_boxed_slice(),
    }
}

fn ending_path_reaches_adnominal_boundary(
    positions: &[StructuralPos],
    end: usize,
    text_len: usize,
    suffix: &[EndingPaths],
) -> bool {
    if end == text_len {
        // Keep contractions encoded in one edge, such as 다/EC + ᆫ/ETM.
        positions.last() == Some(&StructuralPos::ETM) && positions.iter().all(|pos| pos.is_ending())
    } else {
        suffix[end].adnominal && positions.iter().all(|&pos| pos == StructuralPos::EP)
    }
}

#[test]
fn only_prefinals_continue_across_an_adnominal_edge_boundary() {
    use StructuralPos as Pos;
    let mut suffix = [EndingPaths::default(); 3];
    suffix[1].adnominal = true;
    for ending in [Pos::EC, Pos::EF, Pos::ETN, Pos::ETM] {
        assert!(!ending_path_reaches_adnominal_boundary(
            &[ending],
            1,
            2,
            &suffix
        ));
    }
    for positions in [&[][..], &[Pos::EP], &[Pos::EP, Pos::EP]] {
        assert!(ending_path_reaches_adnominal_boundary(
            positions, 1, 2, &suffix
        ));
    }
    for positions in [&[Pos::ETM][..], &[Pos::EP, Pos::ETM], &[Pos::EC, Pos::ETM]] {
        assert!(ending_path_reaches_adnominal_boundary(
            positions, 2, 2, &suffix
        ));
    }
}

#[derive(Clone, Copy)]
#[repr(usize)]
enum CopulaSuffixState {
    Start,
    Copula,
    Ending,
    Particle,
}

const COPULA_SUFFIX_STATE_COUNT: usize = 4;

pub(in crate::structure) fn nominal_copula_hosts(
    text: &str,
    graph: &EdgeGraph<'_>,
    paths: &CommonPathFacts,
    particle_hosts: &[Range<usize>],
    leading_predicate: Option<&Range<usize>>,
) -> Box<[Range<usize>]> {
    if !text
        .char_indices()
        .skip(1)
        .any(|(start, _)| copula_surface_begins_at(text, start))
    {
        return Box::default();
    }
    let text_len = text.len();
    let mut suffix = vec![[false; COPULA_SUFFIX_STATE_COUNT]; text_len + 1];
    suffix[text_len][CopulaSuffixState::Ending as usize] = true;
    suffix[text_len][CopulaSuffixState::Particle as usize] = true;
    for start in (0..text_len).rev() {
        for edge in graph.starting_at(start) {
            let positions = graph.positions(edge);
            // An unaligned dictionary tag must not supply an ending on the bare stem.
            if positions.len() > 1
                && positions[0] == StructuralPos::VCP
                && matches!(text.get(edge.span.clone()), Some("이" | "입"))
            {
                continue;
            }
            for state in copula_suffix_states() {
                let Some(next) = advance_copula_suffix(state, positions) else {
                    continue;
                };
                suffix[start][state as usize] |= suffix[edge.span.end][next as usize];
            }
        }
    }

    let mut longer_particle_host = None;
    paths
        .nominal_prefix
        .iter()
        .enumerate()
        .skip(1)
        .take(text_len.saturating_sub(1))
        .filter_map(|(end, states)| {
            if !states.iter().any(|&reachable| reachable)
                || !copula_surface_begins_at(text, end)
                || !suffix[end][CopulaSuffixState::Start as usize]
            {
                return None;
            }
            let has_competitor = leading_predicate.is_some_and(|span| span.end > end)
                || *longer_particle_host.get_or_insert_with(|| {
                    particle_hosts
                        .iter()
                        .rev()
                        .take_while(|host| host.end > end)
                        .find(|host| {
                            has_grammatical_particle_chain(&text[..host.end], &text[host.end..])
                        })
                        .map_or(0, |host| host.end)
                }) > end;
            (!has_competitor || copula_surface_is_complete(text, end, paths)).then_some(0..end)
        })
        .collect()
}

fn copula_surface_is_complete(text: &str, start: usize, paths: &CommonPathFacts) -> bool {
    let Some(last) = text[..start].chars().next_back() else {
        return false;
    };
    let verifies = |end| verify_copula_surface_after_nominal(last, &text[start..end]);
    verifies(text.len())
        || text[start..]
            .char_indices()
            .skip(1)
            .map(|(offset, _)| start + offset)
            .any(|end| paths.particle_suffix[end] && verifies(end))
}

pub(in crate::structure) fn copula_surface_begins_at(text: &str, start: usize) -> bool {
    text.get(start..)
        .is_some_and(|suffix| suffix.len() > '이'.len_utf8() && suffix.starts_with(['이', '입']))
}

const fn copula_suffix_states() -> [CopulaSuffixState; COPULA_SUFFIX_STATE_COUNT] {
    [
        CopulaSuffixState::Start,
        CopulaSuffixState::Copula,
        CopulaSuffixState::Ending,
        CopulaSuffixState::Particle,
    ]
}

fn advance_copula_suffix(
    mut state: CopulaSuffixState,
    positions: &[StructuralPos],
) -> Option<CopulaSuffixState> {
    for &pos in positions {
        state = match (state, pos) {
            (CopulaSuffixState::Start, StructuralPos::VCP) => CopulaSuffixState::Copula,
            (CopulaSuffixState::Copula, StructuralPos::EP) => CopulaSuffixState::Copula,
            (CopulaSuffixState::Copula | CopulaSuffixState::Ending, pos)
                if pos != StructuralPos::EP && pos.is_ending() =>
            {
                CopulaSuffixState::Ending
            }
            (CopulaSuffixState::Ending | CopulaSuffixState::Particle, pos) if pos.is_particle() => {
                CopulaSuffixState::Particle
            }
            _ => return None,
        };
    }
    Some(state)
}
