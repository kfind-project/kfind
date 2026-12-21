use std::ops::Range;

use kfind_data::{ComponentPos, ComponentResource};
use kfind_morph::{ConstraintResolver, FinePos, ParticleVerifier};
use kfind_query::{Lexicons, PhraseMatch, QueryPlan};

use super::plan::is_hangul_syllable;
use crate::{DEFAULT_ANALYSIS_WINDOW_LIMITS, window::AnalysisWindowRef};

fn following(input: &str, at: usize) -> Option<AnalysisWindowRef<'_>> {
    let tail = &input[at..];
    let rest = tail.trim_start_matches([' ', '\t']);
    let start = input.len() - rest.len();
    let first = rest.chars().next()?;
    if start == at || !crate::boundary::is_token_character(first) {
        return None;
    }
    AnalysisWindowRef::extract(
        input.as_bytes(),
        start..start + first.len_utf8(),
        DEFAULT_ANALYSIS_WINDOW_LIMITS,
    )
    .ok()
}

pub(super) fn particle_window<'a>(
    matcher: &crate::MorphMatcher,
    resolver: &ConstraintResolver,
    input: &'a str,
    matched: &PhraseMatch,
) -> Option<(AnalysisWindowRef<'a>, Range<usize>)> {
    let [atom] = matched.atoms.as_slice() else {
        return None;
    };
    if atom.token != matched.span
        || atom.core.start != atom.token.start
        || !atom.origins.iter().any(|o| {
            matcher.plan().atoms[0].analyses[usize::from(o.analysis_index)].coarse_pos
                == kfind_morph::CoarsePos::Noun
        })
        || !crate::boundary::is_boundary_before(input.as_bytes(), atom.token.start)
    {
        return None;
    }
    let right = following(input, atom.token.end)?;
    if !matcher
        .plan()
        .particle_allomorphs
        .iter()
        .any(|form| right.normalized().starts_with(form.surface.as_ref()))
    {
        return None;
    }
    let range = right.raw_span();
    let window = AnalysisWindowRef::extract(
        input.as_bytes(),
        atom.token.start..range.end,
        DEFAULT_ANALYSIS_WINDOW_LIMITS,
    )
    .ok()?;
    let gap = window.normalized_span(atom.token.end..range.start)?;
    let core = window.normalized_span(atom.core.clone())?;
    let host = &window.normalized()[core.clone()];
    let suffix = &window.normalized()[core.end..gap.start];
    let chain;
    let tail = if suffix.is_empty() {
        right.normalized()
    } else {
        chain = format!("{suffix}{}", right.normalized());
        &chain
    };
    let parsed = matcher.particle_verifier().verify_exact(host, tail)?;
    let last = parsed.rule_path.last()?.as_str();
    if !resolver.has_exact_nominal_surface(host) {
        return None;
    }
    let next = || following(input, range.end);
    match last {
        "particle.subject" | "particle.only" | "particle.direction" | "particle.additive" => {
            let next = next()?;
            let word = next.normalized();
            if last == "particle.subject"
                && is_modifier(resolver.resource(), right.normalized())
                && (resolver.has_attested_nominal_with_verified_particles(word)
                    || is_modifier(resolver.resource(), word)
                    || (resolver.has_explicit_copula_after_nominal(word)
                        && !resolver.has_attested_predicate_ending_path(word)))
            {
                return None;
            }
            if !resolver.has_attested_predicate_ending_path(word)
                && !resolver.has_explicit_copula_after_nominal(word)
                && !has_whole_positions(resolver.resource(), word, |pos| {
                    matches!(pos, [ComponentPos::MAG])
                })
            {
                return None;
            }
        }
        "particle.comitative" | "particle.genitive" => {
            if !resolver.has_nominal_with_optional_particles(next()?.normalized()) {
                return None;
            }
        }
        "particle.object"
        | "particle.topic"
        | "particle.locative"
        | "particle.source"
        | "particle.dative"
        | "particle.from"
        | "particle.limit.ggaji" => {}
        _ => return None,
    }
    Some((window, gap))
}

#[derive(Clone, Copy)]
pub(super) enum WordBreak {
    BeforeNominal(NominalHost),
    AfterAdnominal,
    AfterPossibilityNoun,
    BeforeCountedNoun,
    BeforeCausalBoni,
}

#[derive(Clone, Copy)]
pub(super) enum NominalHost {
    Modifier,
    WholeAdnominal,
    SeparateEul { head_bytes: usize },
}

pub(super) fn has_separate_marked_nominal(
    matcher: &crate::MorphMatcher,
    resource: &ComponentResource,
    left: &str,
    right: &str,
) -> bool {
    has_whole_positions(resource, left, |positions| {
        positions.first().is_some_and(|pos| pos.is_nominal_tag())
            && positions.iter().skip(1).any(|pos| pos.is_particle())
    }) && matcher.has_attested_competing_surface(resource, right)
}

impl WordBreak {
    pub(super) fn possibility(
        resolver: &ConstraintResolver,
        input: &str,
        start: usize,
        text: &str,
    ) -> Option<Self> {
        let predicate = text.strip_prefix('수')?;
        if !predicate.starts_with(['있', '없'])
            || !resolver.has_exact_dependent_noun_surface("수")
            || !resolver.has_attested_predicate_ending_path(predicate)
            || resolver.has_attested_predicate_ending_path(text)
        {
            return None;
        }
        let limits = DEFAULT_ANALYSIS_WINDOW_LIMITS;
        let previous = crate::morph::checked_adjacent_token_span(
            input.as_bytes(),
            start,
            crate::morph::AdjacentTokenDirection::Previous,
            limits.max_raw_bytes,
        )
        .ok()??;
        if !input[previous.end..start]
            .chars()
            .all(|c| matches!(c, ' ' | '\t'))
        {
            return None;
        }
        let window = AnalysisWindowRef::extract(input.as_bytes(), previous, limits).ok()?;
        let modifier = window.normalized();
        (kfind_morph::has_rieul_final(modifier.chars().next_back()?)
            && resolver.has_predicate_adnominal_analysis(modifier))
        .then_some(Self::AfterPossibilityNoun)
    }

    pub(super) fn new(
        resolver: &ConstraintResolver,
        text: &str,
        cut: usize,
        before_anchor: bool,
    ) -> Option<Self> {
        let resource = resolver.resource();
        let (left, right) = text.split_at(cut);
        if left.is_empty()
            || right.is_empty()
            || !left.chars().all(is_hangul_syllable)
            || !right.chars().all(is_hangul_syllable)
        {
            return None;
        }
        Some(if before_anchor {
            let mut adnominal = false;
            let mut modifier = false;
            resource.common_prefix_positions(left.as_bytes(), |length, positions| {
                if length == left.len() {
                    adnominal |= positions.last() == Some(&ComponentPos::ETM)
                        && positions.iter().any(|position| position.is_predicate());
                    modifier |= matches!(positions, [ComponentPos::MM | ComponentPos::NR]);
                }
            });
            // Adnominals include the dependent-noun heads licensed by a modifier.
            Self::BeforeNominal(if adnominal {
                NominalHost::WholeAdnominal
            } else if modifier {
                NominalHost::Modifier
            } else if left.ends_with('을') && resolver.has_predicate_adnominal_analysis(left) {
                NominalHost::SeparateEul {
                    head_bytes: right.len(),
                }
            } else {
                return None;
            })
        } else {
            if matches!(right, "보니" | "보니까")
                && (left.ends_with("다") || left.ends_with("다가"))
            {
                let joined_stem = &text[..cut + '보'.len_utf8()];
                if has_whole_positions(resource, joined_stem, |positions| {
                    matches!(
                        positions,
                        [ComponentPos::VV | ComponentPos::VA | ComponentPos::VX]
                    )
                }) {
                    return None;
                }
                return Some(Self::BeforeCausalBoni);
            }
            let counted = has_whole_positions(resource, right, |positions| {
                matches!(
                    positions.first(),
                    Some(&ComponentPos::NNB | &ComponentPos::NNBC)
                )
            });
            if counted && is_modifier(resource, left) {
                Self::BeforeCountedNoun
            } else if has_whole_positions(resource, right, |positions| {
                positions
                    .first()
                    .is_some_and(|position| position.is_nominal_tag())
                    && positions
                        .iter()
                        .skip(1)
                        .all(|position| position.is_particle())
            }) {
                Self::AfterAdnominal
            } else {
                return None;
            }
        })
    }

    pub(super) fn crosses_inflection(
        self,
        text: &str,
        resolver: &ConstraintResolver,
        particles: &ParticleVerifier,
    ) -> bool {
        let Self::BeforeNominal(NominalHost::SeparateEul { head_bytes }) = self else {
            return false;
        };
        let cut = text.len() - head_bytes;
        let right = &text[cut..];
        let ending_start = cut - '을'.len_utf8();
        let crosses = |host: &str| {
            resolver.has_exact_ending_surface(&host[ending_start..])
                && resolver.has_attested_predicate_ending_path(host)
        };
        crosses(text)
            || resolver.has_adnominal_auxiliary_tail(right, true, false)
            || right.char_indices().skip(1).any(|(end, _)| {
                let (host, tail) = text.split_at(cut + end);
                particles.verify_exact(host, tail).is_some() && crosses(host)
            })
    }

    pub(super) fn supports(
        self,
        plan: &QueryPlan,
        matched: &PhraseMatch,
        edit: &Range<usize>,
    ) -> bool {
        let atom = &plan.atoms[0];
        let origins = matched.atoms.iter().flat_map(|part| &part.origins);
        match self {
            Self::AfterPossibilityNoun => {
                matched.span == (0..edit.start)
                    && origins.into_iter().any(|origin| {
                        atom.analyses[usize::from(origin.analysis_index)].fine_pos
                            == FinePos::DependentNoun
                    })
            }
            Self::BeforeNominal(host) => {
                matched.span.start == edit.end
                    && !matches!(host, NominalHost::SeparateEul { head_bytes } if matched.span.len() != head_bytes)
                    && origins.into_iter().any(|origin| {
                        let pos = atom.analyses[usize::from(origin.analysis_index)].fine_pos;
                        (!matches!(host, NominalHost::Modifier)
                            && matches!(pos, FinePos::CommonNoun | FinePos::ProperNoun))
                            || pos == FinePos::DependentNoun
                    })
            }
            Self::AfterAdnominal => {
                matched.span.end == edit.start
                    && origins.into_iter().any(|origin| {
                        origin
                            .rule_path
                            .last()
                            .is_some_and(|rule| Lexicons::is_adnominal_ending_rule(rule.as_str()))
                    })
            }
            Self::BeforeCountedNoun => {
                matched.span.end == edit.start
                    && origins.into_iter().any(|origin| {
                        matches!(
                            atom.analyses[usize::from(origin.analysis_index)].fine_pos,
                            FinePos::Determiner | FinePos::Numeral
                        )
                    })
            }
            Self::BeforeCausalBoni => {
                matched.span == (0..edit.start)
                    && origins.into_iter().any(|origin| {
                        origin.rule_path.last().is_some_and(|rule| {
                            matches!(rule.as_str(), "ending.final-da" | "ending.connective-daga")
                        })
                    })
            }
        }
    }
}

fn is_modifier(resource: &ComponentResource, text: &str) -> bool {
    has_whole_positions(resource, text, |positions| {
        matches!(positions, [ComponentPos::MM | ComponentPos::NR])
    })
}

fn has_whole_positions(
    resource: &ComponentResource,
    text: &str,
    accepts: impl Fn(&[ComponentPos]) -> bool,
) -> bool {
    let mut found = false;
    resource.common_prefix_positions(text.as_bytes(), |length, positions| {
        found |= length == text.len() && accepts(positions);
    });
    found
}
