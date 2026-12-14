use super::supports;
use crate::{
    DEFAULT_ANALYSIS_WINDOW_LIMITS, MorphMatcher, SearchDiagnostics, SearchStatus,
    is_token_character,
    morph::contextual_evidence::{normalize_window, sentence_span},
    morph::streaming_phrase,
    window::{AnalysisWindowRef, EXTENDED_PRECISION_WINDOW_LIMITS},
};
use kfind_morph::{
    DEFAULT_LATTICE_NODE_LIMIT, Judgment, LocalSyntax, LocalSyntaxCompatibility,
    LocalSyntaxEvidence, SyntaxRelation, Uncertainty,
};
use kfind_query::{PhraseMatch, RoutedMatch, VerifiedSpan};
use std::cell::Cell;

#[derive(Clone, Copy, Debug)]
pub struct Dependency {
    pub left: usize,
    pub right: usize,
    pub relation: Relation,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Relation {
    Direct(SyntaxRelation),
    Topic,
    Adverb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RelationPolicy {
    Confirmed,
    Possible,
}

#[derive(Debug)]
pub enum RelationError {
    InvalidDependency,
    Workspace,
    Verification,
}

#[derive(Debug)]
pub struct RelationHit {
    pub route: RoutedMatch,
    pub judgment: Judgment<()>,
}

struct Candidate<'a> {
    atom: usize,
    span: &'a VerifiedSpan,
}

struct Budget(usize);
impl Budget {
    fn charge(&mut self) -> Result<(), RelationError> {
        self.0 = self.0.checked_sub(1).ok_or(RelationError::Verification)?;
        Ok(())
    }
}

impl MorphMatcher {
    pub(crate) fn has_relation_resource(&self) -> bool {
        self.constraint_resolver.is_some()
    }

    /// Searches a logical region. Each dependency indexes positions on a complete route.
    pub fn find_relations(
        &self,
        text: &str,
        edges: &[Dependency],
        policy: RelationPolicy,
        workspace: usize,
        steps: usize,
    ) -> Result<Vec<RelationHit>, RelationError> {
        let plan = self.plan();
        let count = plan.atoms.len();
        if edges.is_empty()
            || edges.iter().any(|e| {
                e.left >= e.right
                    || e.right >= count
                    || (edges.len() > 1 && !matches!(e.relation, Relation::Direct(_)))
            })
        {
            return Err(RelationError::InvalidDependency);
        }
        let diagnostics = SearchDiagnostics::default();
        let workspace = workspace
            .checked_sub(count.saturating_mul(size_of::<usize>()))
            .ok_or(RelationError::Workspace)?;
        let representatives = (0..count).collect::<Vec<_>>();
        let atoms =
            streaming_phrase::verified_atoms(self, text, &representatives, &diagnostics, workspace)
                .ok_or(RelationError::Workspace)?;
        if diagnostics.structural_verification_incomplete() {
            return Err(RelationError::Verification);
        }
        let length = atoms.iter().map(Vec::len).sum::<usize>();
        let (used, _) = diagnostics.candidate_workspace_observation();
        if used.saturating_add(length.saturating_mul(size_of::<Candidate<'_>>())) > workspace {
            return Err(RelationError::Workspace);
        }
        let mut candidates = Vec::with_capacity(length);
        for (atom, spans) in atoms.iter().enumerate() {
            candidates.extend(spans.iter().map(|span| Candidate { atom, span }));
        }
        candidates.sort_unstable_by_key(|c| {
            (
                c.span.token.start,
                c.atom,
                c.span.token.end,
                c.span.core.start,
                c.span.core.end,
            )
        });
        let mut budget = Budget(steps);
        let mut results = vec![];
        let mut first = 0;
        let status = Cell::new(SearchStatus::Complete);
        let mut boundary = self.sentence_boundary_check(text, &status);
        while first < candidates.len() {
            let start = candidates[first].span.token.start;
            let mut best: Option<RelationHit> = None;
            let mut path: Vec<&Candidate<'_>> = vec![];
            let mut cursors = vec![first];
            while let Some(cursor) = cursors.last_mut() {
                budget.charge()?;
                let next = candidates.get(*cursor);
                let end = path.last().map_or(start, |c| c.span.token.end);
                if next.is_none_or(|c| {
                    let at = c.span.token.start;
                    if path.is_empty() {
                        return at != start;
                    }
                    let gap = &text[end..at];
                    gap.len() > plan.phrase_policy.max_gap.saturating_mul(4)
                        || gap.contains(['\n', '\r'])
                        || gap.chars().count() > plan.phrase_policy.max_gap
                }) {
                    cursors.pop();
                    path.pop();
                    continue;
                }
                let c = &candidates[*cursor];
                *cursor += 1;
                let follows = match (path.last(), &plan.graph) {
                    (None, None) => c.atom == 0,
                    (Some(prev), None) => prev.atom + 1 == c.atom,
                    (None, Some(g)) => g.starts[c.atom],
                    (Some(prev), Some(g)) => g.predecessors[c.atom].contains(&prev.atom),
                };
                if !follows {
                    continue;
                }
                if !path.is_empty()
                    && matches!(boundary(end, c.span.token.start), Judgment::Violated(_))
                {
                    continue;
                }
                if status.get() != SearchStatus::Complete {
                    return Err(RelationError::Verification);
                }
                let stop = c.span.token.end;
                path.push(c);
                if plan
                    .graph
                    .as_ref()
                    .map_or(c.atom + 1 == count, |g| g.ends[c.atom])
                    && edges.iter().all(|e| e.right < path.len())
                    && best
                        .as_ref()
                        .is_none_or(|b| b.route.matched.span.end <= stop)
                {
                    let analyze = |limits| {
                        sentence_span(text, start..stop, limits)
                            .and_then(|span| normalize_window(text, span, limits))
                    };
                    let window = analyze(DEFAULT_ANALYSIS_WINDOW_LIMITS)
                        .or_else(|_| analyze(EXTENDED_PRECISION_WINDOW_LIMITS));
                    let judgment = match (&window, &self.constraint_resolver) {
                        (Ok(w), Some(resolver)) => {
                            let target = w
                                .normalized_span(start..stop)
                                .ok_or(RelationError::Verification)?;
                            match resolver.local_syntax(
                                w.normalized(),
                                target,
                                DEFAULT_LATTICE_NODE_LIMIT,
                                is_token_character,
                            ) {
                                Ok(syntax) => witness(self, w, &syntax, &path, edges, &mut budget)?,
                                Err(reason) => Judgment::Undetermined(reason.uncertainty()),
                            }
                        }
                        (Err(_), _) => Judgment::Undetermined(Uncertainty::WorkspaceLimit),
                        (_, None) => Judgment::Undetermined(Uncertainty::MissingResource),
                    };
                    if policy == RelationPolicy::Confirmed
                        && matches!(
                            judgment,
                            Judgment::Undetermined(
                                Uncertainty::WorkspaceLimit
                                    | Uncertainty::GraphLimit
                                    | Uncertainty::MissingResource
                            )
                        )
                    {
                        return Err(RelationError::Verification);
                    }
                    if (matches!(judgment, Judgment::Satisfied(_))
                        || policy == RelationPolicy::Possible)
                        && best.as_ref().is_none_or(|b| {
                            b.route.matched.span.end < stop
                                || (!matches!(b.judgment, Judgment::Satisfied(_))
                                    && matches!(judgment, Judgment::Satisfied(_)))
                        })
                    {
                        best = Some(RelationHit {
                            judgment,
                            route: RoutedMatch {
                                matched: PhraseMatch {
                                    span: start..stop,
                                    atoms: path.iter().map(|item| item.span.clone()).collect(),
                                },
                                query_atom_indices: path.iter().map(|item| item.atom).collect(),
                            },
                        });
                    }
                }
                if c.atom + 1 < count {
                    cursors.push(candidates.partition_point(|item| item.span.token.start < stop));
                } else {
                    path.pop();
                }
            }
            if let Some(hit) = best {
                first =
                    candidates.partition_point(|c| c.span.token.start < hit.route.matched.span.end);
                results.push(hit);
            } else {
                first = candidates.partition_point(|c| c.span.token.start <= start);
            }
        }
        Ok(results)
    }
}

fn witness(
    matcher: &MorphMatcher,
    window: &AnalysisWindowRef<'_>,
    syntax: &LocalSyntax<'_>,
    path: &[&Candidate<'_>],
    edges: &[Dependency],
    budget: &mut Budget,
) -> Result<Judgment<()>, RelationError> {
    let aligned = |index: usize, position: usize| {
        let analysis = &syntax.paths[index];
        let atom = path[position];
        window.original_span(analysis.token.clone()).as_ref() == Some(&atom.span.token)
            && supports(&matcher.plan().atoms[atom.atom], atom.span, analysis)
    };
    if let [edge] = edges
        && !matches!(edge.relation, Relation::Direct(_))
    {
        use kfind_morph::{CoarsePos, LocalSyntaxRole as Role};
        let left = path[edge.left];
        let right = path[edge.right];
        let Some(gap) = window.normalized_span(left.span.token.end..right.span.token.start) else {
            return Ok(Judgment::Undetermined(Uncertainty::InsufficientSpan));
        };
        let source = window.normalized();
        if gap.is_empty() || !source[gap].chars().all(char::is_whitespace) {
            return Ok(Judgment::Undetermined(Uncertainty::NoSelectedPath));
        }
        let Some(token) = window.normalized_span(left.span.token.clone()) else {
            return Ok(Judgment::Undetermined(Uncertainty::InsufficientSpan));
        };
        let resolver = matcher
            .constraint_resolver
            .as_ref()
            .ok_or(RelationError::Verification)?;
        let marked = match edge.relation {
            Relation::Topic => {
                left.span
                    .origins
                    .iter()
                    .any(|o| o.rule_path.iter().any(|r| r.as_str() == "particle.topic"))
                    && resolver.has_topic_marked_nominal(&source[token])
            }
            Relation::Adverb => {
                left.span.origins.iter().any(|o| {
                    matcher.plan().atoms[left.atom].analyses[usize::from(o.analysis_index)]
                        .coarse_pos
                        == CoarsePos::Adverb
                }) && syntax.paths.iter().any(|p| {
                    p.token == token
                        && p.is_lexical_adverb()
                        && p.records[0].1.positions() == [kfind_data::ComponentPos::MAG]
                })
            }
            Relation::Direct(_) => false,
        };
        if marked
            && syntax.paths.iter().enumerate().any(|(i, p)| {
                aligned(i, edge.right)
                    && (p.role == Role::Final
                        || (p.role == Role::Connective
                            && syntax.relations.iter().any(|r| {
                                r.left == i
                                    && r.relation == SyntaxRelation::NegativeAuxiliary
                                    && r.evidence == LocalSyntaxEvidence::MorphologySupported
                                    && syntax.paths[r.right].records.last().is_some_and(
                                        |(_, record)| {
                                            record.positions().last()
                                                == Some(&kfind_data::ComponentPos::EF)
                                        },
                                    )
                            })))
            })
        {
            return Ok(Judgment::Satisfied(()));
        }
        return Ok(Judgment::Undetermined(Uncertainty::NoSelectedPath));
    }
    let mut selected = vec![];
    let mut cursors = vec![0];
    while let Some(cursor) = cursors.last_mut() {
        budget.charge()?;
        let Some(link) = syntax.relations.get(*cursor) else {
            cursors.pop();
            selected.pop();
            continue;
        };
        *cursor += 1;
        let wanted = edges[selected.len()];
        if Relation::Direct(link.relation) != wanted.relation
            || !aligned(link.left, wanted.left)
            || !aligned(link.right, wanted.right)
        {
            continue;
        }
        if link.evidence != LocalSyntaxEvidence::MorphologySupported {
            // A contraction may have no separate component range for the ending.
            // Only the selected host's final rule can supply this missing evidence.
            if edges.len() == 1
                && link.relation == SyntaxRelation::VowelAuxiliary
                && link.evidence == LocalSyntaxEvidence::UnresolvedConnectiveEnding
                && link.through.is_empty()
            {
                let host = path[wanted.left];
                let left = &syntax.paths[link.left];
                let right = &syntax.paths[link.right];
                let gap = &window.normalized()[left.token.end..right.token.start];
                if !gap.is_empty()
                    && gap.chars().all(char::is_whitespace)
                    && host.span.origins.iter().any(|origin| {
                        let pos = matcher.plan().atoms[host.atom].analyses
                            [usize::from(origin.analysis_index)]
                        .coarse_pos;
                        left.predicate_pos().is_some_and(|p| p.coarse() == pos)
                            && origin
                                .rule_path
                                .last()
                                .is_some_and(|r| r.as_str() == "ending.aoeo")
                    })
                {
                    return Ok(Judgment::Satisfied(()));
                }
            }
            continue;
        }
        selected.push(link);
        if syntax.structure_compatibility(&selected) != LocalSyntaxCompatibility::Compatible {
            selected.pop();
        } else if selected.len() == edges.len() {
            return Ok(Judgment::Satisfied(()));
        } else {
            cursors.push(0);
        }
    }
    Ok(Judgment::Undetermined(Uncertainty::NoSelectedPath))
}
