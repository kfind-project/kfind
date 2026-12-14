use kfind::{Engine, SearchMode, SearchQueryOptions, SourceOptions, mongodb, mysql};
use std::num::NonZeroUsize;

#[test]
fn independent_fields_and_bound_literals() {
    let engine = Engine::new().unwrap();
    let options = SearchQueryOptions {
        mode: SearchMode::Literal,
        ..Default::default()
    };
    let matcher = engine.compile("a.*%_!", options).unwrap();
    let fields = ["title", "body"];
    let sql = mysql::Search::new(&matcher, SourceOptions::default(), &fields, 1).unwrap();
    assert_eq!(sql.predicate().parameters, ["%a.*!%!_!!%"; 2]);
    assert_eq!(sql.predicate().sql.matches('?').count(), 2);
    let fallback = mysql::Search::new(&matcher, SourceOptions::default(), &fields, 65534).unwrap();
    assert_eq!(fallback.predicate().sql, "(TRUE)");
    assert!(fallback.predicate().parameters.is_empty());
    let mongo = mongodb::Search::new(&matcher, SourceOptions::default(), &fields).unwrap();
    assert_eq!(
        mongo.filter().query,
        mongodb::Query::Or(
            fields
                .into_iter()
                .map(|path| mongodb::Query::Regex {
                    path: path.to_owned(),
                    pattern: r"a\.\*%_!".into()
                })
                .collect()
        )
    );
    let rows = [
        Ok::<_, &str>((1, vec![Some("a.*"), Some("%_!")])),
        Ok((2, vec![None, Some("a.*%_!")])),
    ];
    let page = mongo
        .page(rows, NonZeroUsize::MIN, |id, hits| {
            assert_eq!((id, hits[0].0), (2, 1));
            Ok(())
        })
        .unwrap();
    assert_eq!(page.documents, 1);
    assert!(!page.exhausted);
}
