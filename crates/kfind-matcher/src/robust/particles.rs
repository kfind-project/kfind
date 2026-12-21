use std::ops::Range;

use kfind_morph::hangul::{JONG_BIEUP, JONG_NIEUN, JONG_RIEUL, replace_final};
use kfind_morph::{
    ConstraintResolver, decompose_syllable, drop_final, verify_copula_surface_after_nominal,
};
use kfind_query::is_coda_initial_ending;

use super::RecoveryRule;
use super::dubeolsik::Keys;
use super::plan::is_hangul_syllable;
use super::surface::{hangul_components, jamo_difference};
use crate::MorphMatcher;

/// Keep the name reading alongside a one-jamo common noun reading.
pub(super) fn marked_alternative(
    matcher: &MorphMatcher,
    resolver: &ConstraintResolver,
    source: &str,
    nominal: &str,
) -> bool {
    let Some((host, tail)) = source.split_at_checked(nominal.len()) else {
        return false;
    };
    if tail.is_empty()
        || !resolver.has_exact_proper_name_surface(host)
        || resolver.has_exact_common_noun_surface(host)
        || !resolver.has_exact_common_noun_surface(nominal)
        || resolver.has_attested_predicate_ending_path(source)
        || resolver.has_explicit_copula_after_nominal(source)
        || resolver.has_reduced_copula_after_nominal(source)
    {
        return false;
    }
    let verifier = matcher.particle_verifier();
    verifier.verify_exact(host, tail).is_some_and(|original| {
        verifier
            .verify_exact(nominal, tail)
            .is_some_and(|corrected| original.rule_path == corrected.rule_path)
    })
}

pub(super) fn repeated_copula_ending<'a>(
    source: &'a str,
    anchor: &Range<usize>,
    resolver: &ConstraintResolver,
) -> Option<(Range<usize>, &'a str)> {
    if anchor.start != 0 {
        return None;
    }
    let (host, suffix) = source.split_at(anchor.end);
    let ending = suffix.strip_prefix('이')?;
    let mut chars = ending.char_indices().rev();
    let (_, last) = chars.next()?;
    let (_, prior) = chars.next()?;
    if last != prior || !is_hangul_syllable(last) {
        return None;
    }
    let end = source.len();
    let split = end - last.len_utf8();
    let host_final = host.chars().next_back()?;
    (verify_copula_surface_after_nominal(host_final, &source[anchor.end..split])
        && !verify_copula_surface_after_nominal(host_final, suffix)
        && resolver.has_exact_nominal_surface(host)
        && !resolver.has_attested_predicate_ending_path(source)
        && !resolver.has_attested_nominal_with_verified_particles(source))
    .then_some((split - last.len_utf8()..end, &source[split..]))
}

pub(super) fn repair_particle<'a>(
    matcher: &'a MorphMatcher,
    token: &'a str,
    anchor: &Range<usize>,
    particle_keys: &[(usize, Keys)],
    resolver: Option<&ConstraintResolver>,
    mut emit: impl FnMut(Range<usize>, &'a str, RecoveryRule),
) {
    if anchor.start != 0 || anchor.end == token.len() {
        return;
    }
    let (stem, suffix) = token.split_at(anchor.end);
    let verifier = matcher.particle_verifier();
    let parsed = verifier.verify_prefix(stem, suffix);
    if parsed.consumed_bytes == suffix.len() {
        return;
    }
    let (prefix, rest) = suffix.split_at(parsed.consumed_bytes);
    // Verify that the copy before the break is a complete grammatical unit.
    if let Some((start, repeated)) = prefix.char_indices().next_back()
        && rest.starts_with(repeated)
        && let Some((_, earlier)) = parsed.rule_path.split_last()
        && verifier
            .verify_exact(stem, &prefix[..start])
            .is_some_and(|before| before.rule_path == earlier)
    {
        let end = anchor.end + parsed.consumed_bytes + repeated.len_utf8();
        emit(
            anchor.end + start..end,
            &prefix[start..],
            RecoveryRule::CollapseRepeatedSyllable,
        );
    }
    let Some(last) = stem.chars().next_back() else {
        return;
    };
    let allomorphs = &matcher.plan().particle_allomorphs;
    for observed in allomorphs
        .iter()
        .filter(|item| suffix.starts_with(item.surface.as_ref()) && !item.condition.accepts(last))
    {
        let raw_end = anchor.end + observed.surface.len();
        for expected in allomorphs.iter().filter(|item| {
            item.rule_id == observed.rule_id
                && item.surface != observed.surface
                && item.condition.accepts(last)
        }) {
            emit(
                anchor.end..raw_end,
                &expected.surface,
                RecoveryRule::RepairParticleAllomorph,
            );
        }
    }
    let mut observed = suffix.chars();
    if let Some(raw) = observed.next().filter(|&value| is_hangul_syllable(value))
        && observed.next().is_none()
        && let [onset, vowel, '\0'] = hangul_components(raw)
    {
        for item in allomorphs
            .iter()
            .filter(|item| item.condition.accepts(last))
        {
            let mut surface = item.surface.chars();
            if let Some(expected) = surface.next().filter(|&value| is_hangul_syllable(value))
                && surface.next().is_none()
                && let [expected_onset, expected_vowel, coda] = hangul_components(expected)
                && (expected_onset, expected_vowel) == (onset, vowel)
                && coda != '\0'
            {
                emit(
                    anchor.end..token.len(),
                    &item.surface,
                    RecoveryRule::InsertJamo,
                );
            }
        }
    }

    if let Some(observed) = Keys::from_surface(rest) {
        let previous = prefix.chars().next_back().unwrap_or(last);
        let mut competing = None;
        'particles: for (index, expected) in particle_keys {
            let particle = &allomorphs[*index];
            // The longest accepted chain may also be the start of one longer particle.
            let tail = (!prefix.is_empty() && particle.condition.accepts(last))
                .then(|| particle.surface.strip_prefix(prefix))
                .flatten()
                .filter(|tail| !tail.is_empty());
            let continuation = particle
                .condition
                .accepts(previous)
                .then(|| expected.edit_from(&observed))
                .flatten()
                .map(|rule| (particle.surface.as_ref(), rule));
            let longer = tail.and_then(|tail| {
                Keys::from_surface(tail)?
                    .edit_from(&observed)
                    .map(|rule| (tail, rule))
            });
            for (replacement, rule) in continuation.into_iter().chain(longer) {
                if *competing.get_or_insert_with(|| {
                    verify_copula_surface_after_nominal(last, suffix)
                        || (matches!(rest, "다" | "고")
                            && decompose_syllable(previous).is_some_and(|last| last.jongseong == 0))
                        || resolver.is_some_and(|resolver| {
                            resolver.has_attested_predicate_ending_path(token)
                                || resolver.has_exact_lost_span_copula_ending_path(token)
                                || has_fused_nominal_copula(resolver, stem, suffix)
                                || (resolver.has_exact_nominal_surface(stem)
                                    && resolver.has_nominal_derivation_tail(suffix))
                        })
                }) {
                    break 'particles;
                }
                emit(
                    anchor.end + parsed.consumed_bytes..token.len(),
                    replacement,
                    rule,
                );
            }
        }
    }
}

fn transposed_particle(
    matcher: &MorphMatcher,
    resolver: &ConstraintResolver,
    source: &str,
    nominal: &str,
) -> Option<String> {
    let (host, tail) = source.split_at_checked(nominal.len())?;
    let last = nominal.chars().next_back()?;
    if tail.len() != '가'.len_utf8()
        || drop_final(last)? != host.chars().next_back()?
        || !resolver.has_exact_common_noun_surface(nominal)
        || resolver.has_attested_predicate_ending_path(source)
        || resolver.has_attested_nominal_with_verified_particles(source)
    {
        return None;
    }
    let start = nominal.len() - last.len_utf8();
    let mut matched = None;
    super::dubeolsik::transpositions_without_a_shared_edge(&source[start..], |pair| {
        if let Some(particle) = pair.strip_prefix(last)
            && particle.len() == tail.len()
            && matcher
                .particle_verifier()
                .verify_exact(nominal, particle)
                .is_some()
        {
            if matched.as_deref().is_some_and(|previous| previous != pair) {
                matched = None;
                return false;
            }
            matched = Some(pair.to_owned());
        }
        true
    });
    matched
}

pub(super) fn changed_coda_particle<const CHECK_SOURCE: bool>(
    matcher: &MorphMatcher,
    resolver: &ConstraintResolver,
    source: &str,
    nominal: &str,
) -> Option<(String, RecoveryRule)> {
    let (host, tail) = source.split_at_checked(nominal.len())?;
    let raw = host.chars().next_back()?;
    let corrected = nominal.chars().next_back()?;
    if tail.len() != '가'.len_utf8()
        || kfind_morph::has_final(raw) == kfind_morph::has_final(corrected)
    {
        return None;
    }
    if kfind_morph::has_final(corrected)
        && let Some(pair) = transposed_particle(matcher, resolver, source, nominal)
    {
        return Some((pair, RecoveryRule::DubeolsikTransposeKeys));
    }
    let particles = &matcher.plan().particle_allomorphs;
    let kfind_morph::Judgment::Violated(mut conflicts) = matcher
        .particle_verifier()
        .judge_single_allomorph(nominal, tail)
    else {
        return None;
    };
    let observed = conflicts.find(|item| item.condition.accepts(raw))?;
    let expected = particles.iter().find(|item| {
        item.rule_id == observed.rule_id
            && item.condition.accepts(corrected)
            && item.surface.len() == tail.len()
    })?;
    jamo_difference(
        tail.chars().next()?,
        expected.surface.chars().next()?,
        false,
    )?;
    if !resolver.has_exact_nominal_surface(nominal)
        || (CHECK_SOURCE && resolver.has_attested_predicate_ending_path(source))
    {
        return None;
    }
    Some((
        format!("{corrected}{}", expected.surface),
        RecoveryRule::ChangeTwoJamo,
    ))
}

fn has_fused_nominal_copula(resolver: &ConstraintResolver, surface: &str, tail: &str) -> bool {
    let Some((start, character)) = surface.char_indices().next_back() else {
        return false;
    };
    let Some(syllable) = decompose_syllable(character) else {
        return false;
    };
    let coda = match syllable.jongseong {
        JONG_NIEUN => 'ㄴ',
        JONG_RIEUL => 'ㄹ',
        JONG_BIEUP => 'ㅂ',
        _ => return false,
    };
    if !is_coda_initial_ending(coda, tail) {
        return false;
    }
    let host_end = drop_final(character).expect("a fused ending has a modern coda");
    let copula = replace_final('이', syllable.jongseong).expect("a modern copula syllable");
    verify_copula_surface_after_nominal(host_end, &format!("{copula}{tail}"))
        && resolver.has_exact_nominal_surface(&format!("{}{host_end}", &surface[..start]))
}
