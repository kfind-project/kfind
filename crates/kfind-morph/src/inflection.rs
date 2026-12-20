use crate::{EMBEDDED_RULES, LexicalAlternation, MorphologyEvidence, PredicateEntry, RuleId};
use kfind_data::evidence::{Coverage, Ending};
use kfind_data::{EndingCategory, EndingRule};
use std::{collections::HashMap, sync::LazyLock};
pub(crate) mod located;

enum Fact {
    PredicateBoundary,
    Ending(&'static EndingRule),
    Alternation(LexicalAlternation),
    Contraction(&'static str),
}

static FACTS: LazyLock<HashMap<&str, Fact>> = LazyLock::new(|| {
    let rules = EMBEDDED_RULES.as_ref().expect("validated embedded rules");
    let mut facts = HashMap::new();
    for rule in &rules.endings {
        // Subsequent prefinals and contractions belong to the next predicate.
        if matches!(
            rule.id.as_str(),
            "ending.auxiliary-gada"
                | "ending.auxiliary-oda"
                | "ending.auxiliary-boda"
                | "ending.auxiliary-jida"
                | "ending.auxiliary-stative-hada"
                | "ending.auxiliary-naeda"
                | "ending.auxiliary-gopeuda"
                | "ending.auxiliary-anhda"
        ) {
            facts.insert(rule.id.as_str(), Fact::PredicateBoundary);
            continue;
        }
        facts.insert(rule.id.as_str(), Fact::Ending(rule));
    }
    for rule in &rules.alternations {
        facts.insert(
            rule.id.as_str(),
            Fact::Alternation(crate::domain::data_alternation(rule.kind)),
        );
    }
    for rule in &rules.contractions {
        facts.insert(rule.id.as_str(), Fact::Contraction(&rule.id));
    }
    facts
});

/// Projects only the rules consumed by this origin. Structural verifiers may
/// establish a path without retaining its individual ending identities.
#[must_use]
pub fn inflection_evidence(
    entry: Option<&PredicateEntry>,
    path: &[RuleId],
    surface: &str,
    corrected: bool,
) -> MorphologyEvidence {
    let mut view = MorphologyEvidence {
        basis: if corrected { "corrected" } else { "original" },
        alternation: entry.map(|e| e.alternation.as_str()),
        applied_changes: Vec::new(),
        prefinals: Vec::new(),
        ending: None,
        compound: Vec::new(),
        auxiliaries: Vec::new(),
        coverage: Coverage {
            inflection: "not-applicable",
            compound: "not-applicable",
            auxiliaries: "not-applicable",
            reasons: Vec::new(),
        },
    };
    let Some(entry) = entry else { return view };
    let mut complete = true;
    let mut leading = false;
    for id in path {
        if !id.relations().is_empty() {
            leading = true;
        }
        if *id == RuleId::from_static("structural.compound-verb") {
            leading = true;
            continue;
        }
        match FACTS.get(id.as_str()) {
            Some(Fact::PredicateBoundary) => {
                complete = false;
                view.coverage.reasons.push("following-predicate");
                break;
            }
            Some(Fact::Ending(rule)) => {
                let Some(form) = rule.forms.first() else {
                    complete = false;
                    continue;
                };
                let category = match rule.category {
                    EndingCategory::Prefinal => {
                        match rule.id.as_str() {
                            "ending.honorific" => view.prefinals.push("-시-"),
                            "ending.past" => view.prefinals.push("-었-"),
                            "ending.future" => view.prefinals.push("-겠-"),
                            _ => complete = false,
                        }
                        continue;
                    }
                    EndingCategory::Final => "final",
                    EndingCategory::Connective => "connective",
                    EndingCategory::Adnominal => "adnominal",
                    EndingCategory::Adverbial => "adverbial",
                    EndingCategory::Nominalizer => "nominalizer",
                };
                if view.ending.is_some() {
                    complete = false;
                }
                view.ending = Some(Ending {
                    canonical: format!("-{form}"),
                    category,
                });
            }
            Some(Fact::Alternation(kind)) if *kind == entry.alternation => match kind {
                LexicalAlternation::Regular
                | LexicalAlternation::Copula
                | LexicalAlternation::SurfaceOnly => (),
                _ => view.applied_changes.push(kind.as_str()),
            },
            Some(Fact::Contraction(id)) => view.applied_changes.push(id),
            _ => complete = false,
        }
    }
    view.coverage.inflection = if complete && view.ending.is_some() {
        "complete"
    } else {
        view.coverage.reasons.push("incomplete-rule-path");
        "partial"
    };
    view.compound = crate::structure::compound::matching_relations(&entry.lemma, surface, leading);
    view.coverage.compound = if view.compound.is_empty() {
        view.coverage.reasons.push("no-retained-compound-proof");
        "not-collected"
    } else if leading
        && view
            .compound
            .iter()
            .all(|c| crate::structure::compound::verified(path, c))
    {
        "complete"
    } else {
        view.coverage.reasons.push("dictionary-candidates");
        "partial"
    };
    view.coverage.auxiliaries = "not-collected";
    view.coverage.reasons.push("no-auxiliary-observation");
    view
}
