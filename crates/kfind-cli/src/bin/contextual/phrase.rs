use std::cell::Cell;

use kfind_matcher::{
    AnalysisWindow, DEFAULT_ANALYSIS_WINDOW_LIMITS, MorphMatcher, SearchDiagnostics, SearchStatus,
    is_token_character,
};
use kfind_morph::{
    CoarsePos, ConstraintResolver, DEFAULT_LATTICE_NODE_LIMIT, Judgment, LocalSyntaxCompatibility,
    LocalSyntaxEvidence, LocalSyntaxPath, LocalSyntaxRole, Uncertainty,
};
use kfind_query::{AtomPlan, RoutedMatch, VerifiedSpan};
use serde_json::{Value, json};

pub(super) fn inspect(
    matcher: &MorphMatcher,
    resolver: &ConstraintResolver,
    text: &str,
) -> Result<Value, Box<dyn std::error::Error>> {
    let diagnostics = SearchDiagnostics::default();
    let hits = matcher.find_all_with_route_limit_and_diagnostics(
        text.as_bytes(),
        usize::MAX,
        &diagnostics,
    )?;
    let mut results = Vec::new();
    for route in hits {
        let status = Cell::new(SearchStatus::Complete);
        let mut boundary = matcher.sentence_boundary_check(text, &status);
        let atoms = &route.matched.atoms;
        let mut edges = Vec::new();
        let mut relatives = Vec::new();
        let mut violation = None;
        let mut uncertainty = Uncertainty::NoSelectedPath;
        for (i, pair) in atoms.windows(2).enumerate() {
            match boundary(pair[0].token.end, pair[1].token.start) {
                Judgment::Violated(at) => {
                    violation = Some(json!({"gap":i, "stop":at}));
                    break;
                }
                Judgment::Undetermined(reason) if status.get() != SearchStatus::Complete => {
                    uncertainty = reason;
                }
                _ => {}
            }
        }
        let judgment = if let Some(stop) = violation {
            Judgment::Violated(stop)
        } else if status.get() != SearchStatus::Complete {
            Judgment::Undetermined(uncertainty)
        } else {
            support(matcher, resolver, text, &route, &mut edges, &mut relatives)
        };
        let (state, proof) = match judgment {
            Judgment::Satisfied(proof) => ("Satisfied", proof),
            Judgment::Violated(proof) => ("Violated", proof),
            Judgment::Undetermined(reason) => ("Undetermined", json!(format!("{reason:?}"))),
        };
        results.push(json!({
            "span":route.matched.span, "queryAtomIndices":route.query_atom_indices,
            "atoms":atoms.iter().map(|atom|json!({"core":atom.core,"token":atom.token,
                "rules":atom.origins.iter().map(|o|o.rule_path.iter().map(|r|r.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>()
            })).collect::<Vec<_>>(),
            "judgment":state,"proof":proof,"relations":edges,"relativeClauses":relatives,
            "boundaryVerification":status.get().as_str(),
        }));
    }
    Ok(
        json!({"matches":results,"structuralLimit":diagnostics.structural_verification_incomplete()}),
    )
}

fn supports(plan: &AtomPlan, span: &VerifiedSpan, path: &LocalSyntaxPath<'_>) -> bool {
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

// A witness is a connected set of direct links on one morphology path per
// token. Failure to construct a witness leaves the attachment unresolved.
fn support(
    matcher: &MorphMatcher,
    resolver: &ConstraintResolver,
    text: &str,
    route: &RoutedMatch,
    edges: &mut Vec<Value>,
    relatives: &mut Vec<Value>,
) -> Judgment<Value> {
    let atoms = &route.matched.atoms;
    if atoms.len() < 2 {
        return Judgment::Undetermined(Uncertainty::InsufficientSpan);
    }
    let Ok(window) = AnalysisWindow::extract(
        text.as_bytes(),
        0..text.len(),
        DEFAULT_ANALYSIS_WINDOW_LIMITS,
    ) else {
        return Judgment::Undetermined(Uncertainty::WorkspaceLimit);
    };
    let Some(target) = window.normalized_span(route.matched.span.clone()) else {
        return Judgment::Undetermined(Uncertainty::InsufficientSpan);
    };
    let syntax = match resolver.local_syntax(
        window.normalized(),
        target,
        DEFAULT_LATTICE_NODE_LIMIT,
        is_token_character,
    ) {
        Ok(syntax) => syntax,
        Err(reason) => return Judgment::Undetermined(reason.uncertainty()),
    };
    let original = |index: usize| window.original_span(syntax.paths[index].token.clone());
    for candidate in syntax.relative_constituents() {
        let clause = candidate.clause;
        relatives.push(
            json!({"predicate":original(clause.predicate),"head":original(clause.head),
            "span":window.original_span(clause.span),"extentUncertain":candidate.extent_uncertain}),
        );
    }
    let owners = syntax
        .paths
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let token = original(index)?;
            let i = atoms.iter().position(|a| a.token == token)?;
            supports(
                &matcher.plan().atoms[route.query_atom_indices[i]],
                &atoms[i],
                path,
            )
            .then_some(i)
        })
        .collect::<Vec<_>>();
    let mut candidates = vec![Vec::new(); atoms.len()];
    for edge in &syntax.relations {
        let (Some(left), Some(right)) = (owners[edge.left], owners[edge.right]) else {
            continue;
        };
        if edge.evidence == LocalSyntaxEvidence::MorphologySupported {
            candidates[left].push((edges.len(), edge));
        }
        edges.push(
            json!({"left":left,"right":right,"relation":format!("{:?}",edge.relation),
            "evidence":format!("{:?}",edge.evidence),"paths":[edge.left,edge.right]}),
        );
    }
    let mut selected = Vec::new();
    let mut indices = Vec::new();
    // All direct edges point right. Each earlier atom must attach to the
    // connected suffix. A competing choice can leave this witness inconclusive.
    for choices in candidates[..atoms.len() - 1].iter().rev() {
        let mut found = false;
        for &(index, edge) in choices {
            selected.push(edge);
            if syntax.structure_compatibility(&selected) == LocalSyntaxCompatibility::Compatible {
                indices.push(index);
                found = true;
                break;
            }
            selected.pop();
        }
        if !found {
            return Judgment::Undetermined(if choices.is_empty() {
                Uncertainty::NoSelectedPath
            } else {
                Uncertainty::MultipleAnalyses
            });
        }
    }
    let Ok(parts) = syntax.constituents(&selected) else {
        return Judgment::Undetermined(Uncertainty::MultipleAnalyses);
    };
    let phrases = parts
        .nominal_phrases
        .iter()
        .map(|phrase| {
            json!({
                "head":original(phrase.head), "span":window.original_span(phrase.span.clone())
            })
        })
        .collect::<Vec<_>>();
    Judgment::Satisfied(json!({"relationIndices":indices, "nominalPhrases":phrases}))
}
