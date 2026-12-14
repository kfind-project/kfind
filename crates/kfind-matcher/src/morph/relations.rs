//! Explicit dependencies between ordered query atoms.
use kfind_morph::{CoarsePos, LocalSyntaxPath, LocalSyntaxRole};
use kfind_query::{AtomPlan, VerifiedSpan};

#[cfg(feature = "robust")]
mod search;
#[cfg(feature = "robust")]
pub use search::{Dependency, Relation, RelationError, RelationHit, RelationPolicy};

pub fn supports(plan: &AtomPlan, span: &VerifiedSpan, path: &LocalSyntaxPath<'_>) -> bool {
    use LocalSyntaxRole as Role;
    span.origins.iter().any(|origin| {
        let pos = plan.analyses[usize::from(origin.analysis_index)].coarse_pos;
        match path.role {
            Role::Subject | Role::Object | Role::Genitive | Role::Nominal => matches!(
                pos,
                CoarsePos::Noun | CoarsePos::Pronoun | CoarsePos::Numeral
            ),
            Role::Determiner => pos == CoarsePos::Determiner,
            Role::Adnominal | Role::Connective | Role::Final => {
                path.predicate_pos()
                    .is_some_and(|predicate| predicate.coarse() == pos)
                    && !path.is_nominal_modifier()
            }
            Role::Auxiliary => matches!(pos, CoarsePos::Verb | CoarsePos::Adjective),
            _ => false,
        }
    })
}
