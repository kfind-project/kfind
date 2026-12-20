use kfind::{Engine, InputScope, ResourceBundle, SearchQueryOptions, SourceOptions};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead},
    path::PathBuf,
    time::Instant,
};
fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let read = |p: &str| fs::read(dir.join(p)).unwrap();
    let mut engine = Engine::with_resources(ResourceBundle {
        full_pos: Some(&read("lexicon.bin")),
        component: Some(read("morphology-component-compact.kfc")),
        enriched_predicates: Some(std::str::from_utf8(&read("predicates.enriched.tsv")).unwrap()),
    })
    .unwrap();
    engine.load_predicate_frames(&read("krdict.kfpf")).unwrap();
    assert!(
        engine.predicate_frames_loaded()
            && engine.full_pos_loaded()
            && engine.component_resource_loaded()
            && engine.enriched_predicates_loaded()
    );
    let mode = std::env::args().nth(2);
    let modes: &[bool] = match mode.as_deref() {
        None | Some("audit") => &[false, true],
        Some("smart") => &[false],
        Some("precise") => &[true],
        _ => panic!("expected smart, precise or audit"),
    };
    let mut previous = None;
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let q = row["query"].as_str().unwrap();
        let text = row["text"].as_str().unwrap();
        if previous
            .as_ref()
            .is_none_or(|(name, _): &(String, _)| name != q)
        {
            previous = Some((
                q.to_owned(),
                modes
                    .iter()
                    .map(|&precise| {
                        engine.compile(
                            q,
                            SearchQueryOptions {
                                precise,
                                ..Default::default()
                            },
                        )
                    })
                    .collect::<Vec<_>>(),
            ));
        }
        for (&precise, m) in modes.iter().zip(&previous.as_ref().unwrap().1) {
            let m = match m {
                Ok(m) => m,
                Err(kfind::SearchCompileError::Policy(
                    kfind::SearchPolicyError::RequiresMorphology,
                )) if precise && mode.as_deref() == Some("audit") => {
                    println!(
                        "{}",
                        json!([
                            row["index"],
                            precise,
                            "RequiresMorphology",
                            null,
                            null,
                            null,
                            [],
                            0
                        ])
                    );
                    continue;
                }
                Err(error) => panic!("{q}: {error:?}"),
            };
            let start = Instant::now();
            let result = m.search(
                text,
                SourceOptions {
                    scope: InputScope::Raw,
                    details: true,
                    ..Default::default()
                },
            );
            let ns = start.elapsed().as_nanos();
            let p = result.progress;
            let mut hits = Vec::new();
            for hit in result.matches {
                let r = &hit.routed.matched.span;
                let fragments = hit
                    .fragments
                    .iter()
                    .map(|s| [s.start, s.end])
                    .collect::<Vec<_>>();
                let paths = std::iter::once(&hit.routed)
                    .chain(hit.alternatives.iter().map(|a| &a.routed))
                    .map(|route| {
                        route
                            .matched
                            .atoms
                            .iter()
                            .enumerate()
                            .map(|(i, atom)| {
                                let index = route.query_atom_indices.get(i).copied().unwrap_or(i);
                                atom.origins
                                    .iter()
                                    .map(|o| {
                                        let source = m
                                            .analysis(index, o.analysis_index)
                                            .unwrap()
                                            .source
                                            .as_str();
                                        json!([
                                            source,
                                            o.rule_path
                                                .iter()
                                                .map(|r| r.as_str())
                                                .collect::<Vec<_>>()
                                        ])
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                hits.push(json!([
                    [r.start, r.end],
                    text[r.clone()],
                    fragments,
                    hit.recovered,
                    paths
                ]));
            }

            println!(
                "{}",
                json!([
                    row["index"],
                    precise,
                    p.enumeration.as_str(),
                    p.verification.as_str(),
                    p.precision_profile.map(|v| v.as_str()),
                    p.presentation_limited,
                    hits,
                    ns
                ])
            );
        }
    }
}
