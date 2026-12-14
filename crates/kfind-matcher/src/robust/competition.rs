use std::cell::OnceCell;

use kfind_morph::{ConstraintResolver, Judgment, Uncertainty};

// Compare the original stem up to the unchanged ending. A repair can move
// the last syllable into the honorific or shorten the stem by one syllable.
pub(super) fn competing_stem_end(
    repair: &super::RecoveredWindow<'_>,
    rule: super::RecoveryRule,
    atom: &super::VerifiedSpan,
) -> Option<usize> {
    use super::{RecoveryRule, surface::hangul_components};
    let edit = repair.analysis_edit();
    let source = repair.source();
    let analysis = repair.analysis();
    let starts_with = |id: &str| {
        atom.origins.iter().all(|origin| {
            origin
                .rule_path
                .first()
                .is_some_and(|rule| rule.as_str() == id)
        })
    };
    match rule {
        RecoveryRule::ReplaceJamo
            if atom.core == edit
                || (atom.core.end == edit.start && starts_with("ending.honorific")) =>
        {
            let raw = source.get(edit.clone())?.chars().next()?;
            let corrected = analysis.get(edit.clone())?.chars().next()?;
            (hangul_components(raw)[0] != hangul_components(corrected)[0]).then_some(edit.end)
        }
        RecoveryRule::InsertJamo | RecoveryRule::DubeolsikMissingKey
            if source.len() == analysis.len()
                && edit.end <= atom.core.end
                && starts_with("lexical.dictionary-voice") =>
        {
            Some(atom.core.end)
        }
        RecoveryRule::DubeolsikExtraKey
            if source.len() > analysis.len() && edit.end <= atom.core.end =>
        {
            // A rieul stem loses the final before the honorific. Keyboard
            // recomposition can propose the same stem with the final retained.
            kfind_morph::hangul::has_rieul_final(analysis[..atom.core.end].chars().next_back()?)
                .then_some(atom.core.end + (source.len() - analysis.len()))
        }
        _ => None,
    }
}

pub(super) fn comitative_correction(
    matcher: &crate::MorphMatcher,
    resolver: &ConstraintResolver,
    token: &str,
    boundary: usize,
    replacement: &str,
    rest: &str,
) -> bool {
    comitative_compound(matcher, resolver, token, boundary, rest)
        && matcher
            .particle_verifier()
            .verify_exact(&token[..boundary], replacement)
            .is_some_and(|path| {
                path.rule_path
                    .iter()
                    .any(|id| id.as_str() == "particle.comitative")
            })
}

pub(super) fn comitative_compound(
    matcher: &crate::MorphMatcher,
    resolver: &ConstraintResolver,
    token: &str,
    boundary: usize,
    rest: &str,
) -> bool {
    let (host, tail) = token.split_at(boundary);
    let Some(last) = host.chars().next_back() else {
        return false;
    };
    matcher.plan().particle_allomorphs.iter().any(|form| {
        form.surface.as_ref() == tail
            && form.rule_id.as_str() == "particle.comitative"
            && !form.condition.accepts(last)
    }) && resolver.has_exact_common_noun_surface(host)
        && resolver.has_exact_common_noun_surface(tail)
        && following_nominal(resolver, rest)
}

fn following_nominal(resolver: &ConstraintResolver, tail: &str) -> bool {
    let Some(rest) = tail.strip_prefix(' ') else {
        return false;
    };
    let Some(word) = next_token(rest) else {
        return false;
    };
    resolver.has_attested_nominal_with_verified_particles(word.normalized())
        || resolver.has_explicit_copula_after_nominal(word.normalized())
}

fn next_token(rest: &str) -> Option<crate::window::AnalysisWindowRef<'_>> {
    let first = rest
        .chars()
        .next()
        .filter(|&c| crate::boundary::is_token_character(c))?;
    crate::window::AnalysisWindowRef::extract(
        rest.as_bytes(),
        0..first.len_utf8(),
        crate::DEFAULT_ANALYSIS_WINDOW_LIMITS,
    )
    .ok()
}

// A complete parse supports the source. A failed dictionary probe leaves it open.
pub(super) fn independent_word(resolver: &ConstraintResolver, word: &str) -> Judgment<()> {
    if resolver.has_nominal_with_optional_particles(word)
        || resolver.has_attested_predicate_ending_path(word)
        || resolver.has_explicit_copula_after_nominal(word)
        || resolver.has_reduced_copula_after_nominal(word)
    {
        Judgment::Satisfied(())
    } else {
        Judgment::Undetermined(Uncertainty::NoSelectedPath)
    }
}

/// The probes differ in what counts as a nominal path. Never reuse a
/// bare nominal as proof of a verified particle sequence.
#[derive(Clone, Copy)]
pub(super) enum NominalPolicy {
    OptionalParticles,
    VerifiedParticles,
}

#[derive(Default)]
pub(super) struct SourceEvidence {
    pub(super) lexical_or_negative: OnceCell<bool>,
    pub(super) local_match: OnceCell<bool>,
    pub(super) verb_modifier: OnceCell<bool>,
    predicate: OnceCell<bool>,
    nominal: OnceCell<bool>,
    with_particles: OnceCell<bool>,
    copula: OnceCell<bool>,
}

impl SourceEvidence {
    pub(super) fn supports_form(
        &self,
        resolver: &ConstraintResolver,
        text: &str,
        policy: NominalPolicy,
    ) -> bool {
        *self
            .predicate
            .get_or_init(|| resolver.has_attested_predicate_ending_path(text))
            || match policy {
                NominalPolicy::OptionalParticles => *self
                    .nominal
                    .get_or_init(|| resolver.has_nominal_with_optional_particles(text)),
                NominalPolicy::VerifiedParticles => *self
                    .with_particles
                    .get_or_init(|| resolver.has_attested_nominal_with_verified_particles(text)),
            }
            || *self.copula.get_or_init(|| {
                resolver.has_explicit_copula_after_nominal(text)
                    || resolver.has_reduced_copula_after_nominal(text)
            })
    }
}
