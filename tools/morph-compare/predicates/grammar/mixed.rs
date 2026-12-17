use kfind::expert::EngineExt;
use kfind::{Engine, InputScope, ResourceBundle, SearchMode, SourceOptions};
use std::{env, fs, path::PathBuf};

fn main() {
    let data = PathBuf::from(env::args().nth(1).unwrap());
    let engine = Engine::with_resources(ResourceBundle {
        full_pos: Some(&fs::read(data.join("lexicon.bin")).unwrap()),
        enriched_predicates: Some(
            &fs::read_to_string(data.join("predicates.enriched.tsv")).unwrap(),
        ),
        component: Some(fs::read(data.join("morphology-component-compact.kfc")).unwrap()),
    })
    .unwrap();
    let file = fs::read_to_string(env::args().nth(2).unwrap()).unwrap();
    let mut count = 0;
    for line in file.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        let query = format!("v:{}", fields[1]);
        let text = fields[3];
        let matcher = engine.compile(&query, Default::default()).unwrap();
        let expert = engine
            .compile_morphology(&query, &SearchMode::Smart.compile_options(false, None))
            .unwrap();
        let direct = expert.find_all_with_routes(text.as_bytes());
        let spans = direct
            .iter()
            .map(|h| (h.matched.span.start, h.matched.span.end))
            .collect::<Vec<_>>();
        assert_eq!(format!("{spans:?}"), fields[4], "{line}");
        assert!(spans.is_empty() || expert.candidate_plan().accepts(text.as_bytes()));
        for details in [true, false] {
            let result = matcher.search(
                text,
                SourceOptions {
                    scope: InputScope::Raw,
                    details,
                    ..Default::default()
                },
            );
            assert_eq!(
                result
                    .matches
                    .iter()
                    .map(|h| (h.routed.matched.span.start, h.routed.matched.span.end))
                    .collect::<Vec<_>>(),
                spans
            );
        }
        count += 1;
    }
    assert_eq!(count, 732);
    println!("{count}");
}
