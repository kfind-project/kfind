use super::{
    ConstraintResolver,
    lexical::{has_exact_sequence, predicate_inflected_path},
};
use crate::{
    ContinuationState, LexicalAlternation, PredicateEntry, PredicatePos, SurfaceBranchSpec,
    generate_predicate_branches, verify_predicate_continuation,
};
use kfind_data::ComponentPos;
use std::sync::OnceLock;

struct Compound {
    first: &'static str,
    connective: &'static str,
    lemma: &'static str,
    alternation: LexicalAlternation,
    evidence: StemEvidence,
    forms: OnceLock<Vec<SurfaceBranchSpec>>,
}

#[derive(Clone, Copy)]
enum StemEvidence {
    Whole,
    Head,
    DictionaryPair,
}

include!("../../../../data/rules/compound-verbs.rs");
include!("../../../../data/rules/stdict-lexical-verb-heads.rs");

pub(crate) fn matching_relations(
    lemma: &str,
    text: &str,
    leading: bool,
) -> Vec<kfind_data::evidence::Compound> {
    let view = |entry: &'static Compound| kfind_data::evidence::Compound {
        head: &entry.lemma[entry.connective.len()..],
        lemma: entry.lemma,
        first: entry.first,
        connective: entry.connective,
        position: if leading { "first" } else { "whole" },
    };
    if leading {
        text.char_indices()
            .skip(1)
            .flat_map(|(end, _)| relations(&text[..end]))
            .filter(|entry| entry.first == lemma && entry.accepts_form(text, None, None))
            .map(view)
            .collect()
    } else {
        static WHOLE: OnceLock<std::collections::HashMap<&str, Vec<&Compound>>> = OnceLock::new();
        let index = WHOLE.get_or_init(|| {
            let mut index = std::collections::HashMap::new();
            for entry in &COMPOUNDS {
                index
                    .entry(entry.lemma)
                    .or_insert_with(Vec::new)
                    .push(entry);
            }
            index
        });
        index
            .get(lemma)
            .into_iter()
            .flatten()
            .copied()
            .filter(|entry| entry.accepts_form(text, None, None))
            .map(view)
            .collect()
    }
}

pub(crate) fn verified(path: &[crate::RuleId], candidate: &kfind_data::evidence::Compound) -> bool {
    path.iter().flat_map(|rule| rule.relations()).any(|&index| {
        let entry = &COMPOUNDS[usize::from(index)];
        candidate.position == "first"
            && entry.first == candidate.first
            && entry.lemma == candidate.lemma
            && entry.connective == candidate.connective
    })
}
fn relations(connective: &str) -> impl Iterator<Item = &'static Compound> + '_ {
    let start = COMPOUNDS.partition_point(|entry| entry.connective < connective);
    COMPOUNDS[start..]
        .iter()
        .take_while(move |entry| entry.connective == connective)
}

#[cfg(test)]
pub(super) fn reviewed(first: &str, link: &str, whole: &str) -> bool {
    relations(link).any(|entry| entry.first == first && entry.lemma == whole)
}

pub(super) fn has_attached_head(
    resource: &kfind_data::ComponentResource,
    text: &str,
    span: &std::ops::Range<usize>,
) -> bool {
    let prefix = &text[..span.start];
    // The reviewed boundary also covers contractions such as 덮치어 → 덮쳐.
    relations(prefix).any(|entry| entry.matches(resource, text, Some(span.end)))
}

impl ConstraintResolver {
    pub(super) fn has_reviewed_compound_stem(&self, stem: &str) -> bool {
        stem.char_indices().skip(1).any(|(end, _)| {
            relations(&stem[..end]).any(|entry| {
                !matches!(entry.evidence, StemEvidence::Whole)
                    && entry.lemma.strip_suffix('다') == Some(stem)
                    && entry.has_stem_evidence(&self.resource)
            })
        })
    }

    /// Preserve only the relations accepted for this origin and its consumed anchor.
    #[doc(hidden)]
    pub fn witness_compound(
        &self,
        rule: &mut crate::RuleId,
        first: &str,
        connective: &str,
        text: &str,
    ) {
        let start = COMPOUNDS.partition_point(|e| e.connective < connective);
        for (offset, entry) in relations(connective).enumerate() {
            if entry.first == first && entry.matches(&self.resource, text, None) {
                rule.record_relation(u16::try_from(start + offset).expect("compound index"));
            }
        }
    }
    /// Checks the reviewed split without requiring the competing query to be the first verb.
    #[must_use]
    pub fn has_compound_link(&self, connective: &str, text: &str) -> bool {
        text.starts_with(connective)
            && relations(connective).any(|entry| entry.matches(&self.resource, text, None))
    }

    /// A complete independent head analysis must align with the reviewed lexical split.
    #[must_use]
    pub fn has_compound_head(&self, prefix: &str, text: &str, stem: &str) -> bool {
        if !text.starts_with(prefix) {
            return false;
        }
        let heads = LEXICAL_HEADS.iter().filter(|entry| entry.first == prefix);
        relations(prefix).chain(heads).any(|entry| {
            entry.lemma[prefix.len()..].strip_suffix('다') == Some(stem)
                && entry.matches(&self.resource, text, None)
        })
    }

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
    const fn headed(prefix: &'static str, lemma: &'static str) -> Self {
        Self::supplement(prefix, prefix, lemma, LexicalAlternation::Regular)
    }

    const fn supplement(
        first: &'static str,
        connective: &'static str,
        lemma: &'static str,
        alternation: LexicalAlternation,
    ) -> Self {
        let mut entry = Self::new(first, connective, lemma, alternation);
        entry.evidence = StemEvidence::Head;
        entry
    }

    const fn pair(
        first: &'static str,
        connective: &'static str,
        lemma: &'static str,
        alternation: LexicalAlternation,
    ) -> Self {
        let mut entry = Self::new(first, connective, lemma, alternation);
        entry.evidence = StemEvidence::DictionaryPair;
        entry
    }

    const fn new(
        first: &'static str,
        connective: &'static str,
        lemma: &'static str,
        alternation: LexicalAlternation,
    ) -> Self {
        Self {
            first,
            connective,
            lemma,
            alternation,
            evidence: StemEvidence::Whole,
            forms: OnceLock::new(),
        }
    }

    fn matches(
        &self,
        resource: &kfind_data::ComponentResource,
        text: &str,
        attached_at: Option<usize>,
    ) -> bool {
        self.accepts_form(text, attached_at, Some(resource)) && self.has_stem_evidence(resource)
    }

    fn has_stem_evidence(&self, resource: &kfind_data::ComponentResource) -> bool {
        let stem = self.lemma.strip_suffix('다').expect("predicate lemma");
        has_exact_sequence(
            resource,
            match self.evidence {
                StemEvidence::Head => &stem[self.connective.len()..],
                StemEvidence::Whole => stem,
                StemEvidence::DictionaryPair => self.first.strip_suffix('다').expect("verb"),
            },
            &[ComponentPos::VV],
        )
    }

    fn accepts_form(
        &self,
        text: &str,
        attached_at: Option<usize>,
        resource: Option<&kfind_data::ComponentResource>,
    ) -> bool {
        let stem = self.lemma.strip_suffix('다').expect("predicate lemma");
        let mut prefix = stem.chars();
        prefix.next_back();
        if self.alternation == LexicalAlternation::ReuDoubleL {
            prefix.next_back();
        }
        if !text.starts_with(prefix.as_str()) {
            return false;
        }
        let forms = self.forms.get_or_init(|| {
            generate_predicate_branches(&PredicateEntry::new(
                self.lemma,
                PredicatePos::Verb,
                self.alternation,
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
                || (form.continuation == ContinuationState::AOrEo
                    && ConstraintResolver::has_matching_vowel_auxiliary_inflection(
                        tail,
                        form.pos,
                        |_| true,
                        |_| true,
                    )
                    && resource.is_some_and(|resource| {
                        predicate_inflected_path(
                            resource,
                            tail,
                            |pos| pos == ComponentPos::VX,
                            ComponentPos::is_ending,
                        )
                    }))
        })
    }
}
