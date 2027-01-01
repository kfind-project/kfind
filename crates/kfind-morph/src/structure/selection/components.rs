use crate::structure::StructuralEvidence;
use crate::structure::evidence::{TokenEvidence, minimum_unit_path};
use crate::structure::graph::Unit;
use crate::structure::lexical::has_grammatical_particle_chain;
use crate::{CandidateSpans, MorphContinuation, QueryMorphPattern};
use kfind_data::DataFinePos;
use std::ops::Range;
use std::sync::OnceLock;

const NIKL_ATTACHED_NOMINAL_SUFFIXES: &str =
    include_str!("../../../../../data/rules/nikl-attached-nominal-suffixes.tsv");
enum Evidence {
    Atomic,
    Phrase(&'static [usize], &'static [usize]),
    Loan(&'static [usize]),
    ParticleLoan(&'static [usize]),
}

include!(concat!(env!("OUT_DIR"), "/boundaries.rs"));

pub(in crate::structure) fn ends_in_letter_name(word: &str, suffix: &str) -> bool {
    let Some(prefix) = word.strip_suffix(suffix) else {
        return false;
    };
    if prefix.is_empty() || LETTER_NAMES.binary_search(&suffix).is_err() {
        return false;
    }
    // Keep all possible joins, including a short name that prefixes a longer one.
    let mut reachable = [false; MAX_LETTER_BYTES + 1];
    reachable[0] = true;
    for (start, _) in prefix.char_indices() {
        let slot = start % reachable.len();
        if !reachable[slot] {
            continue;
        }
        reachable[slot] = false;
        let tail = &prefix[start..];
        for end in tail
            .char_indices()
            .map(|(i, c)| i + c.len_utf8())
            .take_while(|&i| i <= MAX_LETTER_BYTES)
        {
            if LETTER_NAMES.binary_search(&&tail[..end]).is_ok() {
                reachable[(start + end) % reachable.len()] = true;
            }
        }
    }
    reachable[prefix.len() % reachable.len()]
}

fn suffix(index: usize) -> &'static str {
    &SUFFIXES[OFFSETS[index] as usize..OFFSETS[index + 1] as usize]
}

// 첫 음절의 순번으로 표제어 구간을 구한 뒤, 완성된 모든 접두부를 검사한다.
fn matching_hosts(token: &str, mut matches: impl FnMut(&str, &Evidence) -> bool) -> bool {
    let Some(first @ '가'..='힣') = token.chars().next() else {
        return false;
    };
    let code = first as usize - '가' as usize;
    let mask = MASKS[code / 64];
    let bit = 1u64 << (code % 64);
    if mask & bit == 0 {
        return false;
    }
    let group = usize::from(RANKS[code / 64]) + (mask & (bit - 1)).count_ones() as usize;
    let mut lo = GROUPS[group] as usize;
    let mut hi = GROUPS[group + 1] as usize;
    let rest = &token[first.len_utf8()..];
    for (i, byte) in rest.bytes().enumerate() {
        if hi - lo <= 1 {
            break;
        }
        let offset = |n: &u32| SUFFIXES.as_bytes()[*n as usize + i];
        lo += OFFSETS[lo..hi].partition_point(|n| offset(n) < byte);
        hi = lo + OFFSETS[lo..hi].partition_point(|n| offset(n) == byte);
        if lo < hi && suffix(lo).len() == i + 1 {
            if matches(
                &token[..first.len_utf8() + i + 1],
                &FACTS[usize::from(IDS[lo])],
            ) {
                return true;
            }
            lo += 1;
        }
    }
    if hi - lo != 1 {
        return false;
    }
    let tail = suffix(lo);
    rest.starts_with(tail)
        && matches(
            &token[..first.len_utf8() + tail.len()],
            &FACTS[usize::from(IDS[lo])],
        )
}

#[test]
fn indexed_hosts_match_every_complete_prefix() {
    let inherited: &[&str] =
        include!("../../../../../data/rules/attested-unsegmented-nominal-heads.rs");
    let mut words: Vec<_> = include_str!("../../../../../data/rules/nikl-nominal-boundaries.tsv")
        .lines()
        .filter_map(|line| {
            let (word, rest) = line.split_once('\t').unwrap();
            matches!(
                rest.split('\t').next(),
                Some("loan" | "phrase" | "particle-loan")
            )
            .then_some(word)
        })
        .chain(inherited.iter().copied())
        .collect();
    words.sort_unstable();
    for token in words.iter().map(|word| format!("{word}의")).chain([
        String::new(),
        "🙂".to_owned(),
        "가".to_owned(),
    ]) {
        let mut actual = Vec::new();
        assert!(!matching_hosts(&token, |word, _| {
            actual.push(word.len());
            false
        }));
        let expected: Vec<_> = words
            .iter()
            .filter(|word| token.starts_with(**word))
            .map(|word| word.len())
            .collect();
        assert_eq!(actual, expected, "{token}");
    }
}

pub(in crate::structure) fn prefixed_particle_path(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    text: &str,
    evidence: &TokenEvidence,
    prefixes: &[usize],
) -> bool {
    let core = &spans.core;
    prefixes.contains(&(core.start - spans.token.start))
        && matches!(pattern.fine_pos, DataFinePos::Nng | DataFinePos::Nnp)
        && matches!(pattern.continuation, MorphContinuation::NominalParticles)
        && spans.consumed == (core.start..spans.token.end)
        && text.get(core.clone()) == Some(pattern.lexical_form.as_ref())
        && evidence
            .units
            .starting_at(core.start)
            .iter()
            .any(|unit| unit.span == *core && unit.aligned_pos && unit.pos == pattern.fine_pos)
        && has_grammatical_particle_chain(
            &text[spans.token.start..core.end],
            &text[core.end..spans.token.end],
        )
}

// None이면 구성 경로가 끊겼다. 완결되면 질의가 직접 성분인지 구분한다.
fn aligned_phrase(
    evidence: &TokenEvidence,
    host: &Range<usize>,
    edges: &[usize],
    core: &Range<usize>,
) -> Option<bool> {
    let mut prev = host.start;
    let mut exact = false;
    for end in edges
        .iter()
        .map(|offset| host.start + offset)
        .chain([host.end])
    {
        if !evidence
            .units
            .starting_at(prev)
            .iter()
            .any(|u| u.span.end == end && u.pos == DataFinePos::Nng && u.aligned_pos)
        {
            return None;
        }
        exact |= *core == (prev..end);
        prev = end;
    }
    Some(exact)
}

pub(in crate::structure) fn nonfinal_phrase_component(
    token: &str,
    evidence: &TokenEvidence,
    span: &Range<usize>,
) -> bool {
    matching_hosts(token, |word, fact| {
        let Evidence::Phrase(edges, _) = fact else {
            return false;
        };
        edges.contains(&span.end)
            && aligned_phrase(evidence, &(0..word.len()), edges, span) == Some(true)
            && (token == word || has_grammatical_particle_chain(word, &token[word.len()..]))
    })
}

impl crate::structure::ConstraintResolver {
    /// Checks a complete dictionary phrase whose final noun can also be a copula form.
    #[must_use]
    pub fn has_final_phrase_noun(&self, token: &str, noun: &str) -> bool {
        let Some(prefix) = token.strip_suffix(noun) else {
            return false;
        };
        matching_hosts(token, |word, fact| {
            let Evidence::Phrase(edges, _) = fact else {
                return false;
            };
            if word != token || edges.last() != Some(&prefix.len()) {
                return false;
            }
            let mut prev = 0;
            for end in edges.iter().copied().chain([word.len()]) {
                if !self.has_exact_common_noun_surface(&word[prev..end]) {
                    return false;
                }
                prev = end;
            }
            true
        })
    }
}

pub(in crate::structure) fn nominal_boundary_decision(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    text: &str,
    evidence: &TokenEvidence,
    source: StructuralEvidence,
) -> Option<bool> {
    if !pattern.fine_pos.is_nominal()
        || source == StructuralEvidence::Whole
        || spans.core == spans.token
        || spans.core.start < spans.token.start
    {
        return None;
    }
    let token = text.get(spans.token.clone())?;
    let start = spans.token.start;
    let left = spans.core.start - start;
    let right = spans.core.end - start;
    let aligned = |a, b, pos| {
        evidence
            .units
            .starting_at(a)
            .iter()
            .any(|u| u.span.end == b && u.aligned_pos && u.pos == pos)
    };
    let mut conflict = false;
    let supported = matching_hosts(token, |word, fact| {
        let host = start..start + word.len();
        if right > word.len()
            || spans.core == host
            || evidence.has_declared_nominal_source_component(&host, &spans.core, pattern.fine_pos)
        {
            return false;
        }
        let particle =
            || host == spans.token || has_grammatical_particle_chain(word, &token[word.len()..]);
        if let Evidence::Phrase(edges, prefixes) = fact {
            if source != StructuralEvidence::RuntimeComponent {
                return false;
            }
            let crosses = left > 0
                && right < word.len()
                && !edges.contains(&left)
                && !edges.contains(&right)
                && edges.iter().any(|&cut| left < cut && cut < right);
            let component = pattern.fine_pos == DataFinePos::Nng
                && matches!(pattern.continuation, MorphContinuation::NominalParticles)
                && text.get(spans.core.clone()) == Some(pattern.lexical_form.as_ref())
                && (spans.consumed == spans.core
                    || (right == word.len()
                        && spans.consumed == (spans.core.start..spans.token.end)));
            let derived_overlap = left == 0
                && right < word.len()
                && evidence.has_complete_path
                && matches!(pattern.fine_pos, DataFinePos::Nng | DataFinePos::Nnp)
                && spans.consumed == spans.core
                && matches!(pattern.continuation, MorphContinuation::NominalParticles)
                && edges.first() == Some(&pattern.lexical_form.len())
                && pattern.lexical_form.len() < right
                && !edges.contains(&right)
                && word.starts_with(pattern.lexical_form.as_ref());
            if !crosses && !component && !derived_overlap {
                return false;
            }
            let Some(exact) = aligned_phrase(evidence, &host, edges, &spans.core) else {
                return false;
            };
            if derived_overlap && particle() {
                let next = evidence.units.starting_at(spans.core.end);
                // 융합된 용언 태그만으로는 명사 뒤의 새 명사 성분이 성립하지 않는다.
                conflict |=
                    !next.is_empty() && next.iter().all(|u| !u.aligned_pos && u.pos.is_predicate());
                return false;
            }
            if (crosses || exact) && particle() {
                // 명사구와 다른 원어를 쓰는 접두 파생 명사도 조사 끝까지 검증한다.
                if crosses && prefixed_particle_path(pattern, spans, text, evidence, prefixes) {
                    return true;
                }
                conflict |= crosses;
                return exact && component;
            }
            return false;
        }
        if !aligned(start, host.end, DataFinePos::Nng) {
            return false;
        }
        if let Evidence::ParticleLoan(cuts) = fact {
            // 조사에서 멈춘 런타임 경로만 판정한다. 다른 경로의 성분과
            // 어절 전체를 소비하는 조사·지정사 분석은 그대로 둔다.
            if source == StructuralEvidence::RuntimeComponent
                && left == 0
                && cuts.contains(&right)
                && spans.consumed == host
                && matches!(pattern.continuation, MorphContinuation::NominalParticles)
                // 부사어 뒤에도 붙는 보조사 등 조사로 끝까지 이어질 여지가 있으면 보존한다.
                && !particle()
                && has_grammatical_particle_chain(&word[..right], &word[right..])
                && !evidence.has_nominal_source_component(&spans.core)
            {
                conflict |= evidence.units.starting_at(host.end).iter().any(|next| {
                    next.pos == DataFinePos::Nng
                        && next.aligned_pos
                        && (next.span.end == spans.token.end
                            || (next.span.end < spans.token.end
                                && has_grammatical_particle_chain(
                                    &text[next.span.clone()],
                                    &text[next.span.end..spans.token.end],
                                )))
                });
            }
            return false;
        }
        if let Evidence::Loan(cuts) = fact {
            // 원어가 맞지 않는 분절과 고유명사에만 의존하는 잔여 경계에 한정한다.
            if source != StructuralEvidence::RuntimeComponent
                || !cuts.iter().any(|&cut| {
                    let mid = start + cut;
                    ((left == 0 && right == cut) || (left == cut && right == word.len()))
                        && ((aligned(start, mid, DataFinePos::Nnp)
                            && !aligned(start, mid, DataFinePos::Nng))
                            || (aligned(mid, host.end, DataFinePos::Nnp)
                                && !aligned(mid, host.end, DataFinePos::Nng)))
                })
            {
                return false;
            }
        }
        conflict |= evidence.nominal_particle_hosts.contains(&host)
            || evidence.complete_nominal_particle_host.as_ref() == Some(&host)
            || evidence.runtime_nominal_derivation_spans.contains(&host)
            || particle();
        false
    });
    // 다른 완결 경로의 직접 구성 근거는 부분 분절의 충돌보다 우선한다.
    (supported || conflict).then_some(supported)
}

// A runtime span borrowed from an ending or a noun cannot supply VV/VX after a
// bare consonant-final verb. Keep any competing prefix split or aligned tail.
pub(super) fn crosses_bare_verb_stem(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    let start = spans.core.start;
    if start == spans.token.start
        || spans.consumed.start != start
        || spans.consumed.end != spans.token.end
        || !evidence.has_complete_path
        || !evidence
            .leading_predicate_spans
            .contains(&(0..spans.core.end))
        || !text[..start]
            .chars()
            .next_back()
            .is_some_and(|ch| crate::drop_final(ch).is_some())
    {
        return false;
    }
    let initial = evidence.units.starting_at(0);
    let bare = |end| {
        initial
            .iter()
            .any(|u| u.span.end == end && u.aligned_pos && u.pos == DataFinePos::Vv)
    };
    bare(start)
        && bare(spans.core.end)
        && !initial.iter().any(|u| {
            u.span.end < start
                || (u.span.end == start && (!u.aligned_pos || u.pos != DataFinePos::Vv))
        })
        && !evidence
            .units
            .starting_at(start)
            .iter()
            .any(|u| u.pos == pattern.fine_pos && u.span == spans.core)
        && !super::runtime::attached_auxiliary_is_supported(pattern, spans, evidence)
        && !compound_predicate_component_is_supported(pattern, spans, evidence)
}

pub(in crate::structure) fn compound_predicate_component_is_supported(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
) -> bool {
    matches!(pattern.continuation, MorphContinuation::Predicate { .. })
        && spans.core.start > spans.token.start
        && spans.consumed.start == spans.core.start
        && spans.consumed.end == spans.token.end
        && evidence
            .supports_compound_predicate_component(&spans.core, |pos| pos == pattern.fine_pos)
}

pub(in crate::structure) fn component_is_shadowed_by_predicate(
    support: StructuralEvidence,
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    let runtime_adverb = support == StructuralEvidence::RuntimeComponent
        && matches!(pattern.fine_pos, DataFinePos::Mag | DataFinePos::Maj);
    let modifier_inside_derived_nominal = (pattern.fine_pos == DataFinePos::Mm || runtime_adverb)
        && evidence
            .runtime_nominal_derivation_spans
            .iter()
            .any(|nominal| nominal.start == spans.core.start && nominal.end > spans.core.end);
    if modifier_inside_derived_nominal {
        return true;
    }

    let unsupported_runtime_component = support == StructuralEvidence::RuntimeComponent
        && matches!(pattern.fine_pos, DataFinePos::Nng | DataFinePos::Nnp)
        && pattern.lexical_form.chars().count() == 1
        && evidence
            .runtime_nominal_derivation_spans
            .contains(&spans.core)
        && !has_nominal_copula_tail(text, &spans.core, spans.token.end, evidence);
    let bare_adverb_prefix =
        runtime_adverb && spans.consumed.end == spans.core.end && spans.core.end < spans.token.end;
    (unsupported_runtime_component || runtime_adverb)
        && evidence.leading_predicate_spans.iter().any(|predicate| {
            predicate.start == spans.core.start
                && (predicate.end > spans.core.end
                    || (bare_adverb_prefix && predicate.end == spans.core.end))
        })
}

pub(in crate::structure) fn nominal_component_is_supported(
    allow_components: bool,
    support: StructuralEvidence,
    spans: &CandidateSpans,
    selected: &Range<usize>,
    evidence: &TokenEvidence,
    pos: DataFinePos,
    lexical_form: &str,
) -> bool {
    if allow_components {
        return true;
    }
    let core = &spans.core;
    match support {
        StructuralEvidence::SourceComponent => {
            ((core.start == selected.start
                || core.end < selected.end
                || spans.consumed.end == spans.token.end)
                && evidence.has_declared_nominal_source_component(selected, core, pos))
                || evidence.has_nominal_path_through_component_host(selected, core, pos)
        }
        StructuralEvidence::RuntimeComponent => {
            lexical_form.chars().count() > 1
                && nominal_component_is_on_component_path(core, selected, pos, evidence)
        }
        StructuralEvidence::Whole => false,
    }
}

pub(super) fn nominal_prefix_is_shadowed_by_predicate(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    matches!(
        pattern.fine_pos,
        DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Nnb
    ) && matches!(pattern.continuation, MorphContinuation::NominalParticles)
        && spans.core.start == spans.token.start
        && spans.consumed.end < spans.token.end
        && pattern.lexical_form.chars().count() == 1
        && evidence
            .leading_predicate_spans
            .iter()
            .any(|stem| stem.end >= spans.core.end)
        && !evidence.has_nominal_source_component(&spans.core)
        && !(evidence
            .runtime_nominal_derivation_spans
            .contains(&spans.core)
            && evidence
                .derivational_suffix_starts
                .binary_search(&spans.core.end)
                .is_ok())
        && !evidence.has_nominal_copula_host(&spans.core)
        && !has_nominal_copula_tail(text, &spans.core, spans.token.end, evidence)
}

pub(super) fn has_nominal_copula_tail(
    text: &str,
    host: &Range<usize>,
    end: usize,
    evidence: &TokenEvidence,
) -> bool {
    let tail = &text[host.end..end];
    let Some(last) = text[host.clone()].chars().next_back() else {
        return false;
    };
    let verifies = |ending| {
        (ending == "고" && !crate::hangul::has_final(last))
            || crate::verify_copula_surface_after_nominal(last, ending)
    };
    verifies(tail)
        || tail.char_indices().skip(1).any(|(offset, _)| {
            let split = host.end + offset;
            evidence
                .units
                .starting_at(split)
                .iter()
                .any(|unit| unit.aligned_pos && unit.pos.is_particle())
                && verifies(&tail[..offset])
                && has_grammatical_particle_chain(&text[host.start..split], &tail[offset..])
        })
}

fn nominal_component_is_on_component_path(
    core: &Range<usize>,
    selected: &Range<usize>,
    pos: DataFinePos,
    evidence: &TokenEvidence,
) -> bool {
    component_is_on_component_path(core, selected, evidence, |unit| {
        unit.pos.is_nominal() && unit.span != *selected && (unit.span != *core || unit.pos == pos)
    })
}

pub(in crate::structure) fn has_grammatical_particle_component(
    core: &Range<usize>,
    host: &Range<usize>,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    evidence
        .units
        .starting_at(core.start)
        .iter()
        .any(|unit| unit.span == *core && unit.pos.is_particle())
        && has_grammatical_particle_chain(&text[host.clone()], &text[core.clone()])
}

pub(super) fn unlicensed_bound_noun_before_copula(
    spans: &CandidateSpans,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    let core = &spans.core;
    if core.start == spans.token.start
        || core.end == spans.token.end
        || spans.consumed.end != spans.token.end
    {
        return false;
    }
    // 질의가 생성한 품사와 무관하게, 실제 같은 구간의 명사 분석을 모두 확인한다.
    let mut bound = false;
    for unit in evidence.units.starting_at(core.start) {
        if unit.span == *core && unit.pos.is_nominal() {
            if unit.pos != DataFinePos::Nnb || unit.has_counter_analysis {
                return false;
            }
            bound |= unit.aligned_pos;
        }
    }
    let host = spans.token.start..core.start;
    bound
        && !evidence.has_adnominal_ending_at(core.start)
        && !evidence.has_nominal_source_component(core)
        // 수 관형사와 표기가 같아도 단위가 아닌 의존 명사의 관형 어미가 되지는 않는다.
        && has_grammatical_particle_component(core, &host, text, evidence)
        && has_nominal_copula_tail(text, core, spans.token.end, evidence)
        && (evidence.units.starting_at(host.start).iter().any(|unit| unit.span == host && unit.pos.is_nominal())
            || minimum_unit_path(&host, evidence, DataFinePos::is_nominal).is_some())
}

pub(super) fn overlaps_selected_particle(
    spans: &CandidateSpans,
    host: &Range<usize>,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    if has_grammatical_particle_component(&spans.core, host, text, evidence) {
        return true;
    }
    if spans.core == spans.consumed || evidence.has_nominal_source_component(&spans.core) {
        return false;
    }
    let starts = evidence.units.starting_at(spans.core.start);
    // Independent bound nouns can precede particles, even inside a longer particle spelling.
    if starts.iter().any(|unit| {
        unit.span == spans.core
            && (unit.has_counter_analysis || (unit.aligned_pos && unit.pos == DataFinePos::Nnb))
    }) {
        return false;
    }
    starts.iter().any(|unit| {
        unit.pos.is_particle()
            && unit.span.end > spans.core.end
            && unit.span.end <= spans.consumed.end
            && has_grammatical_particle_chain(&text[host.clone()], &text[unit.span.clone()])
    })
}

pub(in crate::structure) fn modifier_led_nominal_component_is_on_component_path(
    core: &Range<usize>,
    selected: &Range<usize>,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    if core.start == selected.start {
        return false;
    }
    let direct_modifier = selected.start..core.start;
    let mut has_leading_modifier = false;
    for unit in evidence.units.all() {
        if unit.span == *selected
            && (unit.evidence == StructuralEvidence::Whole
                || (unit.pos.is_nominal()
                    && unit.aligned_pos
                    && (core.end < selected.end
                        || (!evidence.numeric_spans.contains(&direct_modifier)
                            && !evidence.has_nominal_source_component(core)))))
        {
            return false;
        }
        has_leading_modifier |= unit.pos == DataFinePos::Mm
            && unit.span.start == selected.start
            && matches!(
                unit.evidence,
                StructuralEvidence::SourceComponent | StructuralEvidence::RuntimeComponent
            );
    }
    if !has_leading_modifier {
        return false;
    }
    let single_syllable_direct_modifier = core.end == selected.end
        && evidence.units.all().iter().any(|unit| {
            unit.pos == DataFinePos::Mm
                && unit.span == direct_modifier
                && text
                    .get(unit.span.clone())
                    .is_some_and(|surface| surface.chars().count() == 1)
        });
    if single_syllable_direct_modifier
        && !evidence.units.all().iter().any(|unit| {
            unit.pos == DataFinePos::Nr
                && unit.span == direct_modifier
                && matches!(
                    unit.evidence,
                    StructuralEvidence::SourceComponent | StructuralEvidence::RuntimeComponent
                )
        })
    {
        return false;
    }
    component_is_on_component_path(core, selected, evidence, |unit| {
        (unit.pos == DataFinePos::Mm && unit.span.start == selected.start)
            || (matches!(
                unit.pos,
                DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Nnb
            ) && unit.span.start > selected.start)
    })
}

fn component_is_on_component_path(
    core: &Range<usize>,
    selected: &Range<usize>,
    evidence: &TokenEvidence,
    accepts: impl Copy + Fn(&Unit) -> bool,
) -> bool {
    evidence
        .units
        .contains_on_component_path(core, selected, accepts)
}

pub(in crate::structure) fn runtime_nominal_component_is_supported(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
    graph_nominal_host: Option<&Range<usize>>,
) -> bool {
    let Some(host) = graph_nominal_host else {
        return !(matches!(
            pattern.fine_pos,
            DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Nnb
        ) && spans.core == spans.consumed
            && spans.core.start > spans.token.start
            && !evidence.has_numeral_sequence
            && evidence.has_whole(DataFinePos::Maj));
    };
    if !pattern.fine_pos.is_nominal()
        || spans.core == *host
        || spans.core.start < host.start
        || spans.core.end > host.end
    {
        return true;
    }
    if proper_noun_dependent_noun_frame(pattern, spans, host, evidence) {
        return true;
    }
    if attached_nominal_suffix_is_supported(pattern, spans, evidence) {
        return true;
    }
    if *host == spans.token
        && spans.core.end == host.end
        && matches!(pattern.fine_pos, DataFinePos::Nng | DataFinePos::Nnp)
        && evidence.units.all().iter().any(|unit| {
            unit.evidence == StructuralEvidence::RuntimeComponent
                && unit.span == (host.start..spans.core.start)
                && matches!(unit.pos, DataFinePos::Nng | DataFinePos::Nnp)
        })
        && evidence.units.all().iter().any(|unit| {
            unit.evidence == StructuralEvidence::RuntimeComponent
                && unit.span == spans.core
                && unit.pos == pattern.fine_pos
        })
    {
        return true;
    }
    if spans.core.start == host.start && pattern.lexical_form.chars().count() > 1 {
        return true;
    }
    pattern.lexical_form.chars().count() > 1
        && nominal_component_is_on_component_path(&spans.core, host, pattern.fine_pos, evidence)
}

pub(super) fn unaligned_nominal_prefix_is_inside_noun(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    text: &str,
    evidence: &TokenEvidence,
) -> bool {
    if !matches!(
        pattern.fine_pos,
        DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Nnb | DataFinePos::Np
    ) || spans.core.start != spans.token.start
        || spans.core != spans.consumed
        || spans.core.end == spans.token.end
    {
        return false;
    }

    let leading = evidence.units.starting_at(spans.token.start);
    if pattern.fine_pos == DataFinePos::Np {
        if !evidence
            .leading_predicate_spans
            .iter()
            .any(|part| part.end > spans.core.end)
            && !evidence.has_whole_nominal_source_component(&spans.core, DataFinePos::Np)
            && leading.iter().any(|unit| {
                unit.pos == DataFinePos::Nng
                    && unit.aligned_pos
                    && unit.span.end > spans.core.end
                    && (unit.span.end == spans.token.end
                        || evidence.nominal_particle_hosts.contains(&unit.span)
                        || has_nominal_copula_tail(text, &unit.span, spans.token.end, evidence))
            })
            && !has_nominal_copula_tail(text, &spans.core, spans.token.end, evidence)
        {
            return true;
        }
        if !evidence.leading_predicate_spans.is_empty() {
            return false;
        }
    }
    let is_proper_host = |host: &Range<usize>| {
        if spans.core.end >= host.end {
            return false;
        }
        let mut positions = leading
            .iter()
            .filter(|unit| unit.span == *host && unit.aligned_pos)
            .map(|unit| unit.pos);
        positions.next() == Some(DataFinePos::Nnp) && positions.all(|pos| pos == DataFinePos::Nnp)
    };
    is_proper_host(&spans.token)
        || evidence
            .nominal_particle_hosts
            .last()
            .or(evidence.complete_nominal_particle_host.as_ref())
            .is_some_and(is_proper_host)
}

pub(in crate::structure) fn proper_noun_dependent_noun_frame(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    host: &Range<usize>,
    evidence: &TokenEvidence,
) -> bool {
    pattern.fine_pos == DataFinePos::Nnb
        && evidence.has_complete_path
        && pattern.lexical_form.chars().count() == 1
        && matches!(pattern.continuation, MorphContinuation::NominalParticles)
        && spans.core.end == host.end
        && spans.consumed.end > spans.core.end
        && (matches!(
            pattern.lexical_form.as_ref(),
            "공" | "군" | "님" | "씨" | "양" | "옹"
        ) || (evidence.has_nominal_source_component(&spans.core)
            && evidence.units.starting_at(host.start).iter().any(|unit| {
                unit.span == *host
                    && unit.pos == DataFinePos::Nng
                    && unit.evidence != StructuralEvidence::SourceComponent
            }))
            || !evidence.units.starting_at(host.start).iter().any(|unit| {
                unit.span == *host
                    && matches!(unit.pos, DataFinePos::Nng | DataFinePos::Nnp)
                    && unit.evidence != StructuralEvidence::SourceComponent
            }))
        && evidence.units.all().iter().any(|unit| {
            unit.pos == DataFinePos::Nnp
                && unit.span.start == host.start
                && unit.span.end == spans.core.start
                && unit.span.len() > spans.core.len()
        })
        && evidence.units.all().iter().any(|unit| {
            unit.pos.is_particle()
                && unit.span.start == spans.core.end
                && unit.span.end <= spans.consumed.end
        })
}

pub(in crate::structure) fn attached_nominal_suffix_is_supported(
    pattern: &QueryMorphPattern,
    spans: &CandidateSpans,
    evidence: &TokenEvidence,
) -> bool {
    let nominal_host = spans.token.start..spans.core.end;
    pattern.fine_pos == DataFinePos::Nng
        && pattern.lexical_form.chars().count() == 1
        && matches!(pattern.continuation, MorphContinuation::NominalParticles)
        && evidence.has_complete_path
        && spans.core.start > spans.token.start
        && spans.consumed.end == spans.token.end
        && spans.consumed.end > spans.core.end
        && !evidence.units.all().iter().any(|unit| {
            unit.span == nominal_host && unit.evidence != StructuralEvidence::SourceComponent
        })
        && is_nikl_attached_nominal_suffix(&pattern.lexical_form)
        && minimum_unit_path(
            &(spans.token.start..spans.core.start),
            evidence,
            DataFinePos::is_nominal,
        )
        .is_some()
        && minimum_unit_path(
            &(spans.core.end..spans.consumed.end),
            evidence,
            DataFinePos::is_particle,
        )
        .is_some()
}

fn is_nikl_attached_nominal_suffix(lexical_form: &str) -> bool {
    static SURFACES: OnceLock<Box<[&'static str]>> = OnceLock::new();
    let surfaces = SURFACES.get_or_init(|| {
        let mut surfaces = NIKL_ATTACHED_NOMINAL_SUFFIXES
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once('\t').map(|(surface, _)| surface))
            .filter(|surface| !surface.is_empty())
            .collect::<Vec<_>>();
        surfaces.sort_unstable();
        surfaces.dedup();
        surfaces.into_boxed_slice()
    });
    surfaces.binary_search(&lexical_form).is_ok()
}
