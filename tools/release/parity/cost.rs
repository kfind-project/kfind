use kfind::{Engine, InputScope, ResourceBundle, SearchQueryOptions, SourceOptions};
use serde_json::Value;
use std::{
    fs,
    hint::black_box,
    io::{self, BufRead},
    path::PathBuf,
    time::Instant,
};
fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let read = |p: &str| fs::read(dir.join(p)).unwrap();
    let mut e = Engine::with_resources(ResourceBundle {
        full_pos: Some(&read("lexicon.bin")),
        component: Some(read("morphology-component-compact.kfc")),
        enriched_predicates: Some(std::str::from_utf8(&read("predicates.enriched.tsv")).unwrap()),
    })
    .unwrap();
    e.load_predicate_frames(&read("krdict.kfpf")).unwrap();
    let rows: Vec<Value> = io::stdin()
        .lock()
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();
    for precise in [false, true] {
        for mode in ["details", "matches", "first", "count", "new"] {
            let mut previous = None;
            let mut times = vec![];
            let mut total = 0;
            for row in &rows {
                let q = row["query"].as_str().unwrap();
                let x = row["text"].as_str().unwrap();
                let options = SourceOptions {
                    scope: InputScope::Raw,
                    details: mode == "details",
                    ..Default::default()
                };
                let before = Instant::now();
                if mode == "new"
                    || previous
                        .as_ref()
                        .is_none_or(|(name, _): &(&str, _)| *name != q)
                {
                    previous = Some((
                        q,
                        e.compile(
                            q,
                            SearchQueryOptions {
                                precise,
                                ..Default::default()
                            },
                        )
                        .unwrap(),
                    ));
                }
                let m = &previous.as_ref().unwrap().1;
                let start = if mode == "new" {
                    before
                } else {
                    Instant::now()
                };
                total += match mode {
                    "first" => black_box(m.search_first(x, options)).matches.len(),
                    "count" => {
                        let mut n = 0;
                        let _ = black_box(m.visit_matches(x, options, |_| {
                            n += 1;
                            true
                        }));
                        n
                    }
                    _ => black_box(m.search(x, options)).matches.len(),
                };
                times.push(start.elapsed().as_nanos());
            }
            times.sort_unstable();
            let n = times.len();
            assert!(n > 0, "입력 행이 필요합니다");
            println!(
                "{precise} {mode} {total} {} {} {}",
                times.iter().sum::<u128>(),
                times[n / 2],
                times[(n * 95).div_ceil(100) - 1]
            );
        }
    }
}
