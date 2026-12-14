use kfind::{Engine, SearchEnumeration, SearchMode, SearchQueryOptions, SourceOptions};

#[test]
fn existing_options_and_enumeration() {
    let engine = Engine::new().unwrap();
    let options = SearchQueryOptions {
        mode: SearchMode::Literal,
        derived: false,
        max_gap: None,
        fuzzy: false,
        precise: false,
    };
    let search = engine.compile("길", options).unwrap();
    let result = search.search("긴 길", SourceOptions::default());
    assert_eq!(result.progress.enumeration, SearchEnumeration::Complete);
    match options.mode {
        SearchMode::Literal => assert_eq!(result.matches[0].routed.matched.span, 4..7),
        SearchMode::Smart | SearchMode::Exact | SearchMode::Broad => panic!("unexpected mode"),
    }
}

#[cfg(feature = "robust")]
#[test]
fn recovery_entry_points() {
    use kfind::expert::{EngineExt, RecoveryRule, RobustnessPolicy};
    let engine = Engine::new().unwrap();
    // A consumer without component data must receive the resource diagnostic.
    assert!(matches!(
        engine.compile_robust("n:학교", &Default::default(), RobustnessPolicy::Exploratory),
        Err(kfind::CompileMatcherError::ComponentResourceRequired)
    ));
    assert_eq!(RecoveryRule::ReplaceJamo.id(), "hangul-typo.replace-jamo");
    let options = SearchQueryOptions {
        precise: cfg!(feature = "contextual-evidence"),
        ..Default::default()
    };
    let prepared = engine.prepare_fuzzy_recall("n:학교", options).unwrap();
    let _ = prepared.component_requirement();
}

#[cfg(feature = "contextual-evidence")]
#[test]
fn contextual_entry_point() {
    use kfind::expert::EngineExt;
    let engine = Engine::new().unwrap();
    assert!(matches!(
        engine.compile_contextual("n:학교", &Default::default()),
        Err(kfind::CompileMatcherError::ComponentResourceRequired)
    ));
}
