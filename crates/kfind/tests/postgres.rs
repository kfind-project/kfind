use kfind::{
    Engine, SearchEnumeration, SearchMode, SearchQueryOptions, SourceOptions,
    postgres::{Search, predicate},
};
use std::num::NonZeroUsize;

#[test]
fn candidate_limits_keep_rejected_rows_and_resume_at_the_first_unverified_key() {
    use kfind::database::{Policy, Stop};
    let matcher = Engine::new()
        .unwrap()
        .compile(
            "가",
            SearchQueryOptions {
                mode: SearchMode::Literal,
                ..Default::default()
            },
        )
        .unwrap();
    let fields = ["a", "b"];
    let strict = Policy {
        allow_full_scan: false,
        max_candidate_documents: Some(2),
        max_candidate_bytes: Some(7),
        ..Default::default()
    };
    let forced = Search::new(&matcher, SourceOptions::default(), &fields, 65535).unwrap();
    assert!(forced.session::<i32>(strict).is_err());
    let search = Search::new(&matcher, SourceOptions::default(), &fields, 0).unwrap();
    let mut session = search.session(strict).unwrap();
    let mut rows = [
        Ok::<_, &'static str>((1, vec![None, Some("🙂")])),
        Ok((2, vec![Some("가"), Some("")])),
        Ok((3, vec![None, Some("가")])),
    ]
    .into_iter()
    .peekable();
    let mut keys = vec![];
    let mut emit = |k, _| {
        keys.push(k);
        Ok(())
    };
    let first = session
        .page(&mut rows, NonZeroUsize::MIN, &mut emit)
        .unwrap();
    assert_eq!(first.reason, Stop::Page);
    assert_eq!(
        (first.candidates, first.bytes, first.last_verified),
        (2, 7, Some(2))
    );
    let second = session
        .page(&mut rows, NonZeroUsize::MIN, &mut emit)
        .unwrap();
    assert_eq!(second.reason, Stop::Documents);
    assert_eq!(rows.peek().unwrap().as_ref().unwrap().0, 3);
    let mut resumed = search.session(strict).unwrap();
    let last = resumed
        .page(&mut rows, NonZeroUsize::new(2).unwrap(), &mut emit)
        .unwrap();
    assert!(last.page.exhausted);
    assert_eq!(keys, [2, 3]);
}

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
