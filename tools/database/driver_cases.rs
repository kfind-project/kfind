//! 전용 컨테이너에서 드라이버가 직접 가져온 행과 재조회 결과를 비교한다.
use kfind::{
    Engine, InputScope, SearchMatcher, SearchMode, SearchQueryOptions, SearchStatus, SourceOptions,
    database::{Policy, Session, Stop},
};
use std::{num::NonZeroUsize, time::Duration};

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Row = (i32, Option<String>, String);
pub fn rows() -> Vec<Row> {
    [255, 0, 256, 257, 1]
        .into_iter()
        .zip(1..)
        .map(|(n, id)| {
            (
                id,
                (n > 0).then(|| "한글".to_owned()),
                "가 한글 ".repeat(if n == 0 { 0 } else { n - 1 }),
            )
        })
        .collect()
}
pub fn matcher() -> Result<SearchMatcher, Error> {
    Ok(Engine::new()?.compile(
        "한글",
        SearchQueryOptions {
            mode: SearchMode::Literal,
            ..Default::default()
        },
    )?)
}
pub fn options() -> SourceOptions<'static> {
    SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    }
}

pub async fn check<'s, 'a: 's, C: 's>(
    matcher: &SearchMatcher,
    paths: [&str; 2],
    session: impl Fn(Policy) -> Session<'s, 'a, C, i32>,
    mut read: impl AsyncFnMut(i32, bool) -> Result<Vec<Row>, Error>,
) -> Result<(), Error> {
    let all = read(0, false).await?;
    assert_eq!(all, rows()[..4]);
    let selected = read(0, true).await?;
    assert_eq!(
        selected,
        vec![all[0].clone(), all[2].clone(), all[3].clone()]
    );
    let run = |input: &[Row], policy: Policy, hits: &mut Vec<_>| {
        let mut input = input
            .iter()
            .map(|(id, title, body)| {
                Ok::<_, &'static str>((*id, vec![title.as_deref(), Some(body)]))
            })
            .peekable();
        let status = session(policy)
            .page(&mut input, NonZeroUsize::MAX, |id, fields| {
                for (index, field) in fields {
                    for h in field.matches {
                        hits.push((id, paths[index], h.routed.matched.span));
                    }
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(status.page.verification, SearchStatus::Complete);
        assert!(!status.page.presentation_limited);
        status
    };
    let mut gold = vec![];
    assert!(run(&all, Policy::default(), &mut gold).page.exhausted);
    assert_eq!(gold.len(), 768);
    let mut full = vec![];
    let total = run(&selected, Policy::default(), &mut full);
    assert_eq!(full, gold);
    for (stop, key) in [
        (1, 0),
        (2, 0),
        (255, 0),
        (256, 1),
        (257, 1),
        (511, 1),
        (512, 3),
        (513, 3),
        (768, 3),
    ] {
        let mut confirmed = vec![];
        let mut last = 0;
        let mut calls = 0;
        'documents: for (id, title, body) in &selected {
            let mut pending = vec![];
            for (path, text) in paths
                .into_iter()
                .zip([title.as_deref(), Some(body.as_str())])
            {
                let Some(text) = text else { continue };
                let status = matcher.visit_matches(text, options(), |h| {
                    calls += 1;
                    pending.push((*id, path, h.routed.matched.span));
                    calls < stop
                });
                assert_eq!(status.verification, SearchStatus::Complete);
                if calls == stop {
                    assert_ne!(status.enumeration, kfind::SearchEnumeration::Complete);
                    break 'documents;
                }
            }
            confirmed.extend(pending);
            last = *id;
        }
        assert_eq!((last, calls), (key, stop));
        assert!(
            run(&read(last, true).await?, Policy::default(), &mut confirmed)
                .page
                .exhausted
        );
        assert_eq!(confirmed, gold);

        // 소비자 오류를 page가 그대로 전파하고 이후 행을 호출하지 않아야 한다.
        let mut input = selected
            .iter()
            .map(|(id, title, body)| {
                Ok::<_, &'static str>((*id, vec![title.as_deref(), Some(body)]))
            })
            .peekable();
        let mut confirmed = vec![];
        let mut calls = 0;
        let mut last = 0;
        let result =
            session(Policy::default()).page(&mut input, NonZeroUsize::MAX, |id, fields| {
                let mut pending = vec![];
                for (index, field) in fields {
                    for h in field.matches {
                        calls += 1;
                        if calls == stop {
                            return Err("consumer");
                        }
                        pending.push((id, paths[index], h.routed.matched.span));
                    }
                }
                confirmed.extend(pending);
                last = id;
                Ok(())
            });
        assert_eq!(result.unwrap_err(), "consumer");
        assert_eq!((last, calls), (key, stop));
        assert!(
            run(&read(last, true).await?, Policy::default(), &mut confirmed)
                .page
                .exhausted
        );
        assert_eq!(confirmed, gold);
    }
    for (limit, reason) in [(3, Stop::Documents), (total.bytes, Stop::Bytes)] {
        for n in [limit - 1, limit, limit + 1] {
            let mut policy = Policy::default();
            if reason == Stop::Bytes {
                policy.max_candidate_bytes = Some(n)
            } else {
                policy.max_candidate_documents = Some(n)
            }
            let mut hits = vec![];
            let page = run(&selected, policy, &mut hits);
            assert_eq!(
                &page.reason,
                if n < limit { &reason } else { &Stop::Exhausted }
            );
            let key = page.last_verified.unwrap();
            assert_eq!(key, if n < limit { 3 } else { 4 });
            assert!(
                run(&read(key, true).await?, Policy::default(), &mut hits)
                    .page
                    .exhausted
            );
            assert_eq!(hits, gold);
        }
    }
    let mut hits = vec![];
    let timed = run(
        &selected,
        Policy {
            timeout: Some(Duration::ZERO),
            ..Default::default()
        },
        &mut hits,
    );
    assert_eq!(timed.reason, Stop::Timeout);
    assert_eq!(timed.last_verified, None);
    assert!(hits.is_empty());
    run(&read(0, true).await?, Policy::default(), &mut hits);
    assert_eq!(hits, gold);
    Ok(())
}
