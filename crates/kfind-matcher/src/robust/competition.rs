use std::cell::OnceCell;

use kfind_morph::{ConstraintResolver, Judgment, Uncertainty, drop_final};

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

// The component dictionary also records nonstandard past forms (바꼈, 사겼).
// Check for independent support for the corresponding -어 form (졌 → 져).
pub(super) fn supports_contracted_past(
    resolver: &ConstraintResolver,
    text: &str,
    anchor: &str,
) -> bool {
    if !resolver.has_attested_predicate_ending_path(text) {
        return false;
    }
    let Some((offset, last)) = anchor.char_indices().next_back() else {
        return false;
    };
    let Some(vowel) = drop_final(last) else {
        return false;
    };
    let mut connective = String::with_capacity(anchor.len());
    connective.push_str(&anchor[..offset]);
    connective.push(vowel);
    resolver.has_attested_predicate_ending_path(&connective)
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
