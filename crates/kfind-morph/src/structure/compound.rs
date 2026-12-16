use super::{ConstraintResolver, lexical::has_exact_sequence};
use crate::{
    ContinuationState, LexicalAlternation, PredicateEntry, PredicatePos, SurfaceBranchSpec,
    generate_predicate_branches, verify_predicate_continuation,
};
use kfind_data::ComponentPos;
use std::sync::{LazyLock, OnceLock};

struct Compound {
    first: &'static str,
    connective: &'static str,
    lemma: String,
    forms: OnceLock<Vec<SurfaceBranchSpec>>,
}

static COMPOUNDS: LazyLock<Vec<Compound>> = LazyLock::new(|| {
    const RELATIONS: &[(&str, &str, &[&str])] =
        include!("../../../../data/rules/compound-verbs.rs");
    let mut entries: Vec<_> = RELATIONS
        .iter()
        .flat_map(|&(first, connective, heads)| {
            heads.iter().map(move |head| Compound {
                first,
                connective,
                lemma: format!("{connective}{head}"),
                forms: OnceLock::new(),
            })
        })
        .collect();
    entries.sort_unstable_by_key(|entry| entry.connective);
    entries
});

fn relations(connective: &str) -> impl Iterator<Item = &'static Compound> + '_ {
    let start = COMPOUNDS.partition_point(|entry| entry.connective < connective);
    COMPOUNDS[start..]
        .iter()
        .take_while(move |entry| entry.connective == connective)
}

pub(super) fn has_attached_head(
    resource: &kfind_data::ComponentResource,
    text: &str,
    span: &std::ops::Range<usize>,
) -> bool {
    let prefix = &text[..span.start];
    prefix.ends_with(['아', '어', '여'])
        && relations(prefix).any(|entry| entry.matches(resource, text, Some(span.end)))
}

impl ConstraintResolver {
    /// The query has already generated this connective. Verify the lexical boundary
    /// and the remaining inflection independently of any auxiliary analysis.
    #[must_use]
    pub fn has_compound_inflection(&self, first: &str, connective: &str, text: &str) -> bool {
        relations(connective)
            .filter(|entry| entry.first == first)
            .any(|entry| entry.matches(&self.resource, text, None))
    }
}

impl Compound {
    fn matches(
        &self,
        resource: &kfind_data::ComponentResource,
        text: &str,
        attached_at: Option<usize>,
    ) -> bool {
        let stem = self.lemma.strip_suffix('다').expect("predicate lemma");
        let mut prefix = stem.chars();
        prefix.next_back();
        if !text.starts_with(prefix.as_str()) {
            return false;
        }
        let forms = self.forms.get_or_init(|| {
            generate_predicate_branches(&PredicateEntry::new(
                self.lemma.as_str(),
                PredicatePos::Verb,
                LexicalAlternation::Regular,
            ))
            .expect("valid compound verb")
        });
        forms.iter().any(|form| {
            if attached_at.is_some_and(|end| {
                form.continuation != ContinuationState::AOrEo || form.anchor.len() != end
            }) {
                return false;
            }
            let Some(tail) = text.strip_prefix(form.anchor.as_ref()) else {
                return false;
            };
            if tail.is_empty() {
                return !form.rule_path.is_empty()
                    && !matches!(
                        form.continuation,
                        ContinuationState::Past | ContinuationState::Future
                    );
            }
            verify_predicate_continuation(form.continuation, form.pos, &form.anchor, tail)
                .is_some_and(|m| m.token_end == text.len())
        }) && has_exact_sequence(resource, stem, &[ComponentPos::VV])
    }
}
