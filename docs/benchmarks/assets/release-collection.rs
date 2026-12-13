use kfind_matcher::MorphMatcher;
use kfind_query::{BoundaryPolicy, CompileOptions, LexiconQueryAnalyzer, Lexicons, compile_query};
use kfind_search::{InputOptions, InputSearcher, SearchProgram};
use std::sync::Arc;

fn main() {
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    let options = CompileOptions {
        boundary: BoundaryPolicy::Token,
        ..CompileOptions::default()
    };
    let plan = compile_query("v:걷다", &options, &analyzer).unwrap();
    let program: SearchProgram = Arc::new(MorphMatcher::new(Arc::new(plan)).unwrap()).into();
    let mut searcher = InputSearcher::new(InputOptions {
        capture_details: true,
        ..Default::default()
    });
    let input = "걸었다. ".repeat(100_000);
    let result = match std::env::args().nth(1).as_deref() {
        Some("collect") => searcher.search_reader(&program, "-".into(), input.as_bytes()),
        #[cfg(visitor)]
        Some("visit") => {
            searcher.search_reader_stream(&program, "-".into(), input.as_bytes(), |record| {
                std::hint::black_box(record);
                true
            })
        }
        _ => panic!("expected collect or visit"),
    }
    .unwrap();
    assert_eq!(result.matched_spans, Some(100_000));
    println!("{}", result.matched_spans.unwrap());
}
