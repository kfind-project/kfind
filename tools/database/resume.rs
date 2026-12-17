//! 실제 드라이버가 같은 스냅샷에서 읽은 전체 행, 후보, 재조회 행을 대조한다.
use kfind::{
    Engine, InputScope, SearchMode, SearchQueryOptions, SourceOptions,
    database::{Policy, Session, Stop},
    mongodb, mysql, postgres,
};
use serde_json::{Value, json};
use std::num::NonZeroUsize;
fn check<'s, 'a: 's, C: 's>(
    data: &Value,
    mut session: impl FnMut(Policy) -> Session<'s, 'a, C, i64>,
) {
    let mongo = data["db"] == "mongo";
    let run = |session: &mut Session<'_, '_, C, i64>, name: &str, out: &mut Vec<Value>| {
        let mut rows = data[name]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let body = if mongo {
                    &r["parts"][1]["body"]
                } else {
                    &r["body"]
                };
                Ok::<_, &'static str>((
                    r["id"].as_i64().unwrap(),
                    vec![r["title"].as_str(), body.as_str()],
                ))
            })
            .peekable();
        let result = session
            .page(&mut rows, NonZeroUsize::MAX, |id, fields| {
                for (index, res) in fields {
                    let field = if index == 0 {
                        "title"
                    } else if mongo {
                        "parts.1.body"
                    } else {
                        "body"
                    };
                    for h in res.matches {
                        let r = h.routed.matched.span;
                        out.push(json!([id, field, r.start, r.end]));
                    }
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(result.page.verification, kfind::SearchStatus::Complete);
        assert!(!result.page.presentation_limited);
        result
    };
    let mut gold = Vec::new();
    assert!(
        run(&mut session(Policy::default()), "all", &mut gold)
            .page
            .exhausted
    );
    let mut full = Vec::new();
    let all = run(&mut session(Policy::default()), "selected", &mut full);
    assert_eq!(all.reason, Stop::Exhausted);
    assert_eq!(gold, full);
    for n in [1, 2, 3, 4] {
        for bytes in [false, true] {
            let mut policy = Policy::default();
            if bytes {
                policy.max_candidate_bytes = Some(all.bytes + n - 2);
            } else {
                policy.max_candidate_documents = Some(n);
            }
            let mut hits = Vec::new();
            let page = run(&mut session(policy), "selected", &mut hits);
            if page.page.exhausted {
                assert!(if bytes { n >= 2 } else { n >= 3 });
                assert_eq!(page.last_verified, Some(4));
            } else {
                assert_eq!(
                    page.reason,
                    if bytes { Stop::Bytes } else { Stop::Documents }
                );
                let last = page.last_verified.unwrap();
                assert_eq!(last, if !bytes && n == 1 { 1 } else { 3 });
                let end = run(
                    &mut session(Policy::default()),
                    &last.to_string(),
                    &mut hits,
                );
                assert!(end.page.exhausted);
            }
            assert_eq!(hits, gold);
        }
    }
    println!("{}", json!(gold));
}
fn main() {
    let data: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let m = Engine::new()
        .unwrap()
        .compile(
            "API",
            SearchQueryOptions {
                mode: SearchMode::Literal,
                ..Default::default()
            },
        )
        .unwrap();
    let opts = SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    };
    let fields = ["title", "body"];
    match data["db"].as_str().unwrap() {
        "postgres" => {
            let s = postgres::Search::new(&m, opts, &fields, 2).unwrap();
            assert_eq!(data["sql"], s.predicate().sql);
            assert_eq!(data["parameters"], json!(s.predicate().parameters));
            check(&data, |p| s.session(p).unwrap());
        }
        "mysql" => {
            let s = mysql::Search::new(&m, opts, &fields, 2).unwrap();
            assert_eq!(data["sql"], s.predicate().sql);
            assert_eq!(data["parameters"], json!(s.predicate().parameters));
            check(&data, |p| s.session(p).unwrap());
        }
        "mongo" => {
            let s = mongodb::Search::new(&m, opts, &["title", "parts.body"]).unwrap();
            let mongodb::Query::Or(terms) = &s.filter().query else {
                panic!()
            };
            let paths: Vec<_> = terms
                .iter()
                .map(|term| {
                    let mongodb::Query::Regex { path, pattern } = term else {
                        panic!()
                    };
                    json!({(path):{"$regex":pattern}})
                })
                .collect();
            assert_eq!(data["filter"], json!({"$or":paths}));
            check(&data, |p| s.session(p).unwrap());
        }
        _ => panic!(),
    }
}
