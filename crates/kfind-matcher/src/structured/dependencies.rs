#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
use super::SearchEnumeration;
use super::{SearchProgram, SearchProgress};
#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
use crate::SearchStatus;
use kfind_query::RoutedMatch;

/// Ordered positions refer to a selected query path, including alternatives.
#[derive(Debug, Clone)]
pub struct RelationQuery {
    links: Vec<(usize, usize, String)>,
    possible: bool,
    pub workspace_bytes: usize,
    pub steps: usize,
}

#[derive(Debug)]
#[non_exhaustive]
pub struct RelationMatch {
    pub route: RoutedMatch,
    pub confirmed: bool,
    pub uncertainty: Option<String>,
}

impl RelationQuery {
    pub fn new(links: Vec<(usize, usize, String)>, policy: &str) -> Result<Self, &'static str> {
        let possible = match policy {
            "confirmed" => false,
            "possible" => true,
            _ => return Err("expected confirmed or possible"),
        };
        if links.is_empty() || links.iter().any(|(a, b, _)| a >= b) {
            return Err("expected forward relation links");
        }
        if links.len() > 1
            && links
                .iter()
                .any(|(_, _, r)| matches!(r.as_str(), "topic" | "adverb"))
        {
            return Err("topic and adverb require a single link");
        }
        #[cfg(all(feature = "robust", feature = "contextual-evidence"))]
        for (_, _, kind) in &links {
            relation(kind)?;
        }
        Ok(Self {
            links,
            possible,
            workspace_bytes: 1048576,
            steps: 100000,
        })
    }

    pub fn parse(links: &[String], policy: &str) -> Result<Self, &'static str> {
        let mut parsed = Vec::new();
        for link in links {
            let mut parts = link.splitn(3, ':');
            let mut index = || {
                parts
                    .next()
                    .and_then(|n| n.parse().ok())
                    .ok_or("expected atom index")
            };
            parsed.push((
                index()?,
                index()?,
                parts.next().ok_or("expected relation kind")?.to_owned(),
            ));
        }
        Self::new(parsed, policy)
    }

    pub fn validate(&self, program: &SearchProgram) -> Result<(), &'static str> {
        if !cfg!(all(feature = "robust", feature = "contextual-evidence")) {
            return Err("relation search requires robust and contextual-evidence");
        }
        let plan = program.standard().plan();
        if plan.explicit_literal || program.is_advanced() {
            return Err("relations require standard morphology without fuzzy or precise");
        }
        let length = if let Some(graph) = &plan.graph {
            let mut lengths = vec![0usize; plan.atoms.len()];
            for (i, preds) in graph.predecessors.iter().enumerate() {
                lengths[i] = preds.iter().map(|&j| lengths[j]).max().unwrap_or(0) + 1;
            }
            lengths.into_iter().max().unwrap_or(0)
        } else {
            plan.atoms.len()
        };
        if self.links.iter().any(|(_, b, _)| *b >= length) {
            return Err("relation index exceeds query path");
        }
        Ok(())
    }

    pub fn visit(
        &self,
        program: &SearchProgram,
        text: &str,
        mut emit: impl FnMut(RelationMatch) -> bool,
    ) -> Result<SearchProgress, &'static str> {
        self.validate(program)?;
        #[cfg(not(all(feature = "robust", feature = "contextual-evidence")))]
        {
            let _ = (text, &mut emit, self.possible);
            Err("relation search unavailable")
        }
        #[cfg(all(feature = "robust", feature = "contextual-evidence"))]
        {
            use crate::relations::{Dependency, RelationError, RelationPolicy};
            use kfind_morph::{Judgment, Uncertainty};
            let mut edges = Vec::new();
            for (left, right, r) in &self.links {
                edges.push(Dependency {
                    left: *left,
                    right: *right,
                    relation: relation(r)?,
                });
            }
            let policy = if self.possible {
                RelationPolicy::Possible
            } else {
                RelationPolicy::Confirmed
            };
            let mut progress = SearchProgress::default();
            if !program.standard().has_relation_resource() {
                progress.verification = SearchStatus::MissingResource;
                progress.enumeration = SearchEnumeration::Stopped;
                return Ok(progress);
            }
            let hits = match program.standard().find_relations(
                text,
                &edges,
                policy,
                self.workspace_bytes,
                self.steps,
            ) {
                Ok(hits) => hits,
                Err(RelationError::InvalidDependency) => return Err("invalid relation links"),
                Err(RelationError::Workspace | RelationError::Verification) => {
                    progress.verification = SearchStatus::VerificationLimit;
                    progress.enumeration = SearchEnumeration::Stopped;
                    return Ok(progress);
                }
            };
            for hit in hits {
                let uncertainty = match hit.judgment {
                    Judgment::Satisfied(()) => None,
                    Judgment::Violated(()) => continue,
                    Judgment::Undetermined(reason) => {
                        progress.verification = progress.verification.max(match reason {
                            Uncertainty::MissingResource => SearchStatus::MissingResource,
                            Uncertainty::GraphLimit | Uncertainty::WorkspaceLimit => {
                                SearchStatus::VerificationLimit
                            }
                            _ => SearchStatus::Complete,
                        });
                        Some(format!("{reason:?}"))
                    }
                };
                if !emit(RelationMatch {
                    route: hit.route,
                    confirmed: uncertainty.is_none(),
                    uncertainty,
                }) {
                    progress.enumeration = SearchEnumeration::Stopped;
                    break;
                }
            }
            Ok(progress)
        }
    }
}

#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
fn relation(kind: &str) -> Result<crate::relations::Relation, &'static str> {
    use crate::relations::Relation;
    use kfind_morph::SyntaxRelation::*;
    Ok(match kind {
        "subject" => Relation::Direct(NominativePredicate),
        "object" => Relation::Direct(AccusativePredicate),
        "genitive" => Relation::Direct(GenitiveHead),
        "modifier" => Relation::Direct(AdnominalHead),
        "determiner" => Relation::Direct(DeterminerHead),
        "negative-auxiliary" => Relation::Direct(NegativeAuxiliary),
        "vowel-auxiliary" => Relation::Direct(VowelAuxiliary),
        "topic" => Relation::Topic,
        "adverb" => Relation::Adverb,
        _ => return Err("unknown relation kind"),
    })
}
