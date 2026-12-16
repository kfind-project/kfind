use kfind::{Engine, ResourceBundle, ResourceProfile, SearchQueryOptions, SourceOptions};
fn main() {
    let dir = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
    let read = |p: &str| std::fs::read(dir.join(p)).unwrap();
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
    let matcher = engine
        .compile("v:걷다", SearchQueryOptions::default())
        .unwrap();
    for _ in 0..std::env::args()
        .nth(2)
        .unwrap_or("1".into())
        .parse::<usize>()
        .unwrap()
    {
        let r = matcher.search(
            std::hint::black_box("길을 걸었다."),
            SourceOptions::default(),
        );
        assert_eq!(r.matches.len(), 1);
        assert_eq!(r.matches[0].routed.matched.span, 7..16);
        assert_eq!(r.progress.enumeration.as_str(), "complete");
        assert_eq!(r.progress.verification.as_str(), "complete");
        assert!(!r.progress.presentation_limited);
    }
}
