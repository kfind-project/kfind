use super::*;
use kfind::{InputScope, ProjectedAnalysis, SearchMatcher, SourceOptions};
use serde::Serialize;
use std::ops::Range;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Source {
    scope: Option<String>,
    extension: String,
    limit: Option<usize>,
    details: bool,
    morphology: bool,
}

#[derive(Serialize)]
struct Hit {
    start_byte: usize,
    end_byte: usize,
    fragments: Vec<Range<usize>>,
    recovered: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Value>,
}

fn evidence(matcher: &SearchMatcher, a: &ProjectedAnalysis, text: &str, morphology: bool) -> Value {
    let atoms = a.routed.matched.atoms.iter().enumerate().map(|(i, atom)| {
        let route = &a.routed.query_atom_indices;
        let index = if route.is_empty() { Some(i) } else { route.get(i).copied() };
        let links = if morphology && !a.recovered && !a.precision.is_empty() && a.fragments.is_empty() {
            matcher.auxiliary_links(text, atom)
        } else { Vec::new() };
        let origins = atom.origins.iter().map(|origin| {
            let analysis = index.and_then(|index| matcher.analysis(index, origin.analysis_index));
            let rules = origin.rule_path.iter().map(|r| r.as_str()).collect::<Vec<_>>();
            let mut value = json!({
                "analysis_index": origin.analysis_index, "rules": rules,
                "lemma": analysis.filter(|a| a.coarse_pos != kfind::CoarsePos::Literal).map(|a| a.lemma.as_ref()),
                "pos": analysis.map(|a| a.coarse_pos.as_str()),
                "fine_pos": analysis.map(|a| a.fine_pos.as_str()),
                "source": analysis.map(|a| a.source.as_str())
            });
            if morphology && let Some(analysis) = analysis {
                let recovery = a.recoveries.iter().find(|r| Some(r.query_atom_index) == index);
                let surface = recovery.map_or_else(|| text.get(atom.token.clone()).unwrap_or_default(), |r| &r.corrected);
                value["morphology"] = json!(analysis.located_evidence(&origin.rule_path, surface, recovery.is_some(), &links,atom.token.start,a.atoms.get(i).is_some_and(|p|!p.token.is_empty()),|r|text[r].to_owned()));
            }
            value
        }).collect::<Vec<_>>();
        let fragments = a.atoms.get(i).map(|p| json!({"core": p.core, "token": p.token}));
        json!({"core": atom.core, "token": atom.token, "origins": origins, "fragments": fragments})
    }).collect::<Vec<_>>();
    let recoveries = a
        .recoveries
        .iter()
        .map(|r| {
            let construction = r.construction.as_ref().map(|c| {
                json!({
                    "requirement": c.requirement.as_str(), "support": c.support.as_str(),
                    "anchor": c.anchor, "analyzed": c.analyzed
                })
            });
            json!({
                "query_atom_index": r.query_atom_index, "rule": r.rule,
                "supporting_rules": r.supporting_rules, "cost": r.cost,
                "observed": r.observed, "corrected": r.corrected, "source_edits": r.source_edits,
                "verification": r.verification, "contextual_incomplete": r.contextual_incomplete,
                "contextual_ranges": r.contextual_ranges, "construction": construction
            })
        })
        .collect::<Vec<_>>();
    let precision = a
        .precision
        .iter()
        .map(|p| {
            let alternatives = p.alternatives.iter().map(|v| json!({
            "role": v.role, "predicate": v.predicate, "predicate_pos": v.predicate_pos,
            "supports_query_origin": v.supports_query_origin, "frame_support": v.frame_support,
            "subjects": v.subjects, "objects": v.objects
        })).collect::<Vec<_>>();
            json!({
                "query_atom_index": p.query_atom_index, "verification": p.verification.as_str(),
                "alternatives": alternatives
            })
        })
        .collect::<Vec<_>>();
    json!({
        "query_atom_indices": a.routed.query_atom_indices, "atoms": atoms,
        "precision": precision, "recoveries": recoveries,
        "recovered": a.recovered, "fragments": a.fragments
    })
}

pub(super) fn search(m: &SearchMatcher, text: &str, input: &str) -> Result<Vec<u8>> {
    let s: Source = options(input)?;
    let scope = match s.scope.as_deref().unwrap_or("auto") {
        "auto" => InputScope::Auto,
        "raw" => InputScope::Raw,
        "text" => InputScope::Text,
        "comments" => InputScope::Comments,
        _ => return Err(fail(1, "unknown scope")),
    };
    let prepared = s.morphology.then(|| m.with_morphology());
    let result = prepared.as_ref().unwrap_or(m).search(
        text,
        SourceOptions {
            scope,
            extension: &s.extension,
            limit: s.limit,
            details: s.details || s.morphology,
        },
    );
    let p = result.progress;
    let hits = result.matches.into_iter().map(|mut x| {
        let span = x.routed.matched.span.clone();
        let recovered = x.recovered;
        let (fragments, details) = if s.details || s.morphology {
            let alternatives = std::mem::take(&mut x.alternatives);
            let primary = ProjectedAnalysis::from(x);
            let details = json!({
                "primary": evidence(m, &primary, text, s.morphology),
                "alternatives": alternatives.iter().map(|a| evidence(m, a, text, s.morphology)).collect::<Vec<_>>()
            });
            (primary.fragments, Some(details))
        } else {
            (x.fragments, None)
        };
        Hit {
            start_byte: span.start,
            end_byte: span.end,
            fragments,
            recovered,
            details,
        }
    });
    #[derive(Serialize)]
    struct Response {
        schema_version: u8,
        matches: Vec<Hit>,
        progress: Value,
        diagnostics: Value,
    }
    serde_json::to_vec(&Response {
        schema_version: 1,
        matches: hits.collect(),
        progress: json!({
            "enumeration": p.enumeration.as_str(),
            "precision_profile": p.precision_profile.map(|v| v.as_str())
        }),
        diagnostics: json!({
            "verification": p.verification.as_str(),
            "presentation_limited": p.presentation_limited
        }),
    })
    .map_err(|e| fail(6, e))
}
