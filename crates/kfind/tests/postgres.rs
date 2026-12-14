use kfind::{
    Engine, SearchEnumeration, SearchMode, SearchQueryOptions, SourceOptions,
    postgres::{Search, predicate},
};
use std::num::NonZeroUsize;

#[test]
fn same_fields_same_bindings_and_verified_page() {
    let matcher = Engine::new()
        .unwrap()
        .compile(
            "%_!",
            SearchQueryOptions {
                mode: SearchMode::Literal,
                ..Default::default()
            },
        )
        .unwrap();
    let source = SourceOptions::default();
    let plan = matcher.candidate_plan(source);
    for name in ["", "a\0b", &"가".repeat(22)] {
        assert!(predicate(&plan, &[name], 0).is_err());
    }
    let fields = ["a\"b", "body"];
    for condition in [
        predicate(&plan, &fields, 65535).unwrap(),
        predicate(&plan, &vec!["x"; 1025], 0).unwrap(),
    ] {
        assert_eq!(condition.sql, "(TRUE)");
        assert!(condition.parameters.is_empty());
        assert!(condition.fallback.is_some());
    }
    let search = Search::new(&matcher, source, &fields, 1).unwrap();
    assert_eq!(search.predicate().parameters, ["%!%!_!!%"]);
    assert!(search.predicate().sql.contains("\"a\"\"b\""));
    assert_eq!(search.predicate().sql.matches("$2").count(), 2);
    let mut rows = [
        Ok((1, vec![None, Some("other")])),
        Ok((2, vec![Some("%_!"), Some("%_! %_!")])),
        Ok((3, vec![None, Some("%_!")])),
        Err("disconnected"),
    ]
    .into_iter();
    let limit = NonZeroUsize::MIN;
    let mut individual = Vec::new();
    let (visited, enumeration) = search
        .visit_matches(rows.clone(), limit, |id, field, hit| {
            assert_eq!(*id, 2);
            individual.push((field, hit));
            Ok(true)
        })
        .unwrap();
    assert_eq!(enumeration, SearchEnumeration::Limited);
    assert_eq!(visited.documents, 1);
    assert!(!visited.exhausted);
    let (stopped, reason) = search
        .visit_matches(rows.clone(), limit, |_, _, _| Ok(false))
        .unwrap();
    assert_eq!(reason, SearchEnumeration::Stopped);
    assert_eq!(stopped.documents, 1);
    assert!(!stopped.exhausted);
    assert_eq!(
        search
            .visit_matches(rows.clone(), limit, |_, _, _| Err("output"))
            .unwrap_err(),
        "output"
    );
    let page = search
        .page(&mut rows, limit, |id, hits| {
            assert_eq!(id, 2);
            assert_eq!(hits.len(), 2);
            assert_eq!(hits[1].1.matches.len(), 2);
            let expected: Vec<_> = hits
                .into_iter()
                .flat_map(|(field, result)| result.matches.into_iter().map(move |hit| (field, hit)))
                .collect();
            assert_eq!(individual, expected);
            Ok(())
        })
        .unwrap();
    assert!(!page.exhausted);
    assert_eq!(
        search
            .page(&mut rows, limit, |_, _| Err("cancelled"))
            .unwrap_err(),
        "cancelled"
    );
    assert_eq!(
        search.page(&mut rows, limit, |_, _| Ok(())).unwrap_err(),
        "disconnected"
    );
    assert!(
        search
            .page(&mut rows, limit, |_, _| Ok(()))
            .unwrap()
            .exhausted
    );
}
