use kfind::{Engine, InputScope, ResourceBundle, SearchQueryOptions, SourceOptions};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead},
    path::PathBuf,
    time::Instant,
};
// Keep the historical span stream independent of the richer route ledger.
fn residual(engine: &Engine) {
    use std::io::Write;
    let mut args = std::env::args_os().skip(3);
    let queries = fs::read_to_string(args.next().expect("query JSONL")).unwrap();
    let mut ledger =
        io::BufWriter::new(fs::File::create_new(args.next().expect("route JSONL")).unwrap());
    let documents: Vec<String> = io::stdin()
        .lock()
        .lines()
        .enumerate()
        .map(|(index, line)| {
            let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
            assert_eq!(row["index"], index);
            row["text"].as_str().unwrap().to_owned()
        })
        .collect();
    assert!(!documents.is_empty());
    let mut count = 0;
    for line in queries.lines() {
        let (id, word, tag): (String, String, String) = serde_json::from_str(line).unwrap();
        let prefix = match tag.as_str() {
            "VA" => "adj:",
            "VV" => "v:",
            _ => panic!("unexpected POS {tag}"),
        };
        for query in [word.clone(), format!("{prefix}{word}")] {
            let matcher = engine
                .compile(&query, SearchQueryOptions::default())
                .unwrap();
            for (index, text) in documents.iter().enumerate() {
                let result = matcher.search(
                    text,
                    SourceOptions {
                        scope: InputScope::Raw,
                        details: true,
                        ..Default::default()
                    },
                );
                count += 1;
                let p = result.progress;
                if result.matches.is_empty()
                    && p.enumeration.as_str() == "complete"
                    && p.verification.as_str() == "complete"
                    && !p.presentation_limited
                {
                    continue;
                }
                let mut ranges = Vec::new();
                for hit in result.matches {
                    let span = &hit.routed.matched.span;
                    ranges.push([span.start, span.end]);
                    let mut routes = Vec::new();
                    for route in std::iter::once(&hit.routed)
                        .chain(hit.alternatives.iter().map(|a| &a.routed))
                    {
                        for (i, atom) in route.matched.atoms.iter().enumerate() {
                            let slot = route.query_atom_indices.get(i).copied().unwrap_or(i);
                            for origin in &atom.origins {
                                let a = matcher.analysis(slot, origin.analysis_index).unwrap();
                                routes.push(json!([
                                    a.lemma,
                                    format!("{:?}", a.fine_pos),
                                    a.source.as_str(),
                                    origin
                                        .rule_path
                                        .iter()
                                        .map(|rule| rule.as_str())
                                        .collect::<Vec<_>>()
                                ]));
                            }
                        }
                    }
                    writeln!(
                        ledger,
                        "{}",
                        json!([
                            id,
                            query,
                            index,
                            span.start,
                            span.end,
                            routes,
                            p.enumeration.as_str(),
                            p.verification.as_str()
                        ])
                    )
                    .unwrap();
                }
                println!("{}", json!([id, query, index, ranges, format!("{p:?}")]));
            }
        }
    }
    ledger.flush().unwrap();
    eprintln!("{count} searches");
}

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
    if mode.as_deref() == Some("residual") {
        residual(&engine);
        return;
    }
    let modes: &[bool] = match mode.as_deref() {
        None | Some("audit" | "debug" | "replay" | "derived") => &[false, true],
        Some("smart") => &[false],
        Some("precise") => &[true],
        _ => panic!("expected smart, precise, audit, debug, replay, derived or residual"),
    };
    let mut previous = None;
    let individual = std::env::args().nth(3).as_deref() == Some("individual");
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let q = row["query"].as_str().unwrap();
        let text = row["text"].as_str().unwrap();
        if individual
            || previous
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
                                derived: mode.as_deref() == Some("derived"),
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
                Err(error) if matches!(mode.as_deref(), Some("replay" | "derived")) => {
                    println!("{}", json!([row["index"], precise, format!("{error:?}")]));
                    continue;
                }
                Err(kfind::SearchCompileError::Policy(
                    kfind::SearchPolicyError::RequiresMorphology,
                )) if precise && matches!(mode.as_deref(), Some("audit" | "debug")) => {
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
            if mode.as_deref() == Some("debug") {
                println!("{} {precise} {result:?}", row["index"]);
                continue;
            }
            let detail = matches!(mode.as_deref(), Some("replay" | "derived"))
                .then(|| format!("{result:?}"));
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
                    detail.map_or_else(|| json!(ns), Value::String)
                ])
            );
        }
    }
}
