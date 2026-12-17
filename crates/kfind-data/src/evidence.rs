//! Read-only views of rule and dictionary evidence for a single origin.
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MorphologyEvidence {
    pub basis: &'static str,
    pub alternation: Option<&'static str>,
    pub applied_changes: Vec<&'static str>,
    pub prefinals: Vec<&'static str>,
    pub ending: Option<Ending>,
    pub compound: Vec<Compound>,
    pub auxiliaries: Vec<Auxiliary>,
    pub coverage: Coverage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Auxiliary {
    pub host_lemma: Box<str>,
    pub host: std::ops::Range<usize>,
    pub auxiliary: std::ops::Range<usize>,
    pub relation: &'static str,
    pub evidence: &'static str,
    pub ending: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Ending {
    pub canonical: String,
    pub category: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Compound {
    pub head: &'static str,
    pub lemma: &'static str,
    pub position: &'static str,
    pub first: &'static str,
    pub connective: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Coverage {
    pub inflection: &'static str,
    pub compound: &'static str,
    pub auxiliaries: &'static str,
    pub reasons: Vec<&'static str>,
}
