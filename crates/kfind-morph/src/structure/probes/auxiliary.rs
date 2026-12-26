use super::{LexicalAlternation, PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES};

pub(super) fn go_auxiliary_inflections(
    text: &str,
) -> impl Iterator<Item = &'static crate::SurfaceBranchSpec> {
    static FORMS: [std::sync::OnceLock<Vec<crate::SurfaceBranchSpec>>;
        PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES.len()] =
        [const { std::sync::OnceLock::new() }; PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES.len()];
    let initial = text.chars().next();
    PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES
        .iter()
        .zip(&FORMS)
        .filter(move |((lemma, _), _)| lemma.chars().next() == initial)
        .flat_map(|(&(lemma, pos), forms)| {
            forms.get_or_init(|| {
                let entry = crate::PredicateEntry::new(lemma, pos, LexicalAlternation::Regular);
                crate::generate_predicate_branches(&entry).expect("valid dictionary auxiliary")
            })
        })
}

#[test]
fn go_auxiliaries_keep_the_initial_syllable() {
    for &(lemma, pos) in PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES {
        let entry = crate::PredicateEntry::new(lemma, pos, LexicalAlternation::Regular);
        for form in crate::generate_predicate_branches(&entry).unwrap() {
            assert_eq!(
                form.anchor.chars().next(),
                lemma.chars().next(),
                "{lemma} {form:?}"
            );
        }
    }
}
