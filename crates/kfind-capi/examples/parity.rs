use kfind::{
    Engine, InputScope, ResourceBundle, ResourceProfile, SearchQueryOptions, SourceOptions,
};
use serde::Deserialize;
use serde_json::json;
use std::{fs, path::PathBuf};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Case {
    query: String,
    text: String,
    extension: String,
    comments: bool,
    precise: bool,
    derived: bool,
    program_error: Option<String>,
    expected_spans: Option<Vec<[usize; 2]>>,
    fuzzy: bool,
    limit: Option<usize>,
}

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let read = |p: &str| fs::read(dir.join(p)).unwrap();
    let engine = Engine::with_profile(
        ResourceProfile::Standard,
        ResourceBundle {
            full_pos: Some(&read("lexicon.bin")),
            component: Some(read("morphology-component-compact.kfc")),
            enriched_predicates: Some(
                std::str::from_utf8(&read("predicates.enriched.tsv")).unwrap(),
            ),
        },
        None,
    )
    .unwrap();
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../../tools/release/parity/cases.json")).unwrap();
    for c in cases {
        let m = match engine.compile(
            &c.query,
            SearchQueryOptions {
                fuzzy: c.fuzzy,
                precise: c.precise,
                derived: c.derived,
                ..Default::default()
            },
        ) {
            Err(kfind::SearchCompileError::Query(error)) if c.program_error.is_some() => {
                assert_eq!(Some(error.to_string()), c.program_error);
                println!("{}", json!(error.to_string()));
                continue;
            }
            Err(kfind::SearchCompileError::Query(_)) if c.query.is_empty() => {
                println!("{}", json!("query"));
                continue;
            }
            result => result.unwrap(),
        };
        let result = m.search(
            &c.text,
            SourceOptions {
                scope: if c.comments {
                    InputScope::Comments
                } else {
                    InputScope::Auto
                },
                extension: &c.extension,
                limit: c.limit,
                details: true,
            },
        );
        if let Some(expected) = c.expected_spans {
            let actual = result
                .matches
                .iter()
                .map(|hit| {
                    let span = &hit.routed.matched.span;
                    [span.start, span.end]
                })
                .collect::<Vec<_>>();
            assert_eq!(actual, expected, "{} in {}", c.query, c.text);
        }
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
                                        o.rule_path.iter().map(|r| r.as_str()).collect::<Vec<_>>()
                                    ])
                                })
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            hits.push(json!([
                [r.start, r.end],
                c.text[r.clone()],
                fragments,
                hit.recovered,
                paths
            ]));
        }
        println!(
            "{}",
            json!([
                p.enumeration.as_str(),
                p.verification.as_str(),
                p.precision_profile.map(|v| v.as_str()),
                p.presentation_limited,
                hits
            ])
        );
    }
}
