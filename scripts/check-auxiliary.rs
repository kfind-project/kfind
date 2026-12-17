use kfind::{Engine, SearchQueryOptions, expert::EngineExt};

fn main() {
    let component = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let engine = Engine::with_component_resource(component).unwrap();
    let expert = engine
        .compile_contextual("v:걷다", &Default::default())
        .unwrap();
    let matcher = engine
        .compile(
            "v:걷다",
            SearchQueryOptions {
                precise: true,
                ..Default::default()
            },
        )
        .unwrap();
    for (text, expected) in [
        ("😀 걷고 있었다", Some("있었다")),
        ("걷지 않았다", Some("않았다")),
        ("걷고 뛰지 않았다", None),
    ] {
        let observed = expert.find_all(text, None).unwrap();
        let atom = &observed[0].matched.atoms[0];
        let links = matcher.auxiliary_links(text, atom);
        let mut found = false;
        for origin in &atom.origins {
            let analysis = matcher.analysis(0, origin.analysis_index).unwrap();
            let view =
                analysis.evidence(&origin.rule_path, &text[atom.token.clone()], false, &links);
            assert!(!view.prefinals.contains(&"-었-"));
            for link in view.auxiliaries {
                assert_eq!(Some(&text[link.auxiliary.clone()]), expected);
                assert!(
                    observed[0].alternatives.as_ref().unwrap().iter().any(
                        |alternative| alternative.supports_query_origin == Some(true)
                            && alternative
                                .compound_predicates
                                .iter()
                                .any(|c| c.host == link.host && c.auxiliary == link.auxiliary)
                    )
                );
                found = true;
            }
        }
        assert_eq!(found, expected.is_some());
    }
}
