use super::{LexicalAlternation, PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES};

pub(super) fn go_auxiliary_inflections() -> &'static [crate::SurfaceBranchSpec] {
    static FORMS: std::sync::OnceLock<Vec<crate::SurfaceBranchSpec>> = std::sync::OnceLock::new();
    FORMS.get_or_init(|| {
        PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES
            .iter()
            .flat_map(|&(lemma, pos)| {
                let entry = crate::PredicateEntry::new(lemma, pos, LexicalAlternation::Regular);
                crate::generate_predicate_branches(&entry).expect("valid dictionary auxiliary")
            })
            .collect()
    })
}
