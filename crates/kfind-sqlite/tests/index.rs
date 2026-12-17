use std::ops::ControlFlow;

use kfind::expert::{EngineExt, MorphologyMatcher as Matcher};
use kfind::{BoundaryPolicy, CompileOptions, Engine, NormalizationMode, SearchMode as QueryMode};
use kfind_data::{
    COMPONENT_RESOURCE_SOURCE_DIGEST, MecabSourceMorphologyEntry, encode_component_resource,
};
use kfind_sqlite::{IndexedStore, SearchMode, SearchOptions, VerifiedDocument};
use rusqlite::Connection;
use rusqlite::limits::Limit;

fn collect(store: &IndexedStore<'_>, matcher: &Matcher, mode: SearchMode) -> Vec<VerifiedDocument> {
    let mut found = Vec::new();
    let result = store
        .search(matcher, mode, |document| {
            found.push(document);
            ControlFlow::Continue(())
        })
        .unwrap();
    assert!(result.exhausted);
    found
}

fn options() -> CompileOptions {
    CompileOptions {
        boundary: BoundaryPolicy::Any,
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    }
}

#[test]
fn direct_timeout_guards_fetch_and_resume() {
    use kfind::database::Policy;
    use kfind_sqlite::{BudgetStop, CandidateBudget, verify_rows_with_budget};
    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::Duration,
    };
    let mut db = Connection::open_in_memory().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    db.create_scalar_function(
        "probe",
        0,
        rusqlite::functions::FunctionFlags::SQLITE_UTF8,
        move |_| {
            observed.fetch_add(1, Ordering::SeqCst);
            Ok(None::<String>)
        },
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let matcher = Engine::new()
        .unwrap()
        .compile_morphology("lit:a", &options())
        .unwrap();
    for sql in [
        "SELECT 1,NULL WHERE 0",
        "SELECT 1,NULL",
        "SELECT 1,'a'",
        "SELECT 1,probe() UNION ALL SELECT 2,probe() UNION ALL SELECT 3,'a'",
    ] {
        let mut stmt = tx.prepare(sql).unwrap();
        let mut budget = CandidateBudget::new(Policy {
            timeout: Some(Duration::ZERO),
            ..Policy::default()
        });
        let status = verify_rows_with_budget(
            &mut stmt.query([]).unwrap(),
            &matcher,
            None,
            &mut budget,
            |_| panic!("expired"),
        )
        .unwrap();
        assert_eq!(
            (budget.stop, status.exhausted),
            (BudgetStop::Timeout, false)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            (budget.documents, budget.bytes, budget.last_verified),
            (0, 0, None)
        );
        budget.extend(0, 0, Duration::from_secs(60));
        let resumed = verify_rows_with_budget(
            &mut stmt.query([]).unwrap(),
            &matcher,
            None,
            &mut budget,
            |_| ControlFlow::Continue(()),
        )
        .unwrap();
        assert!(resumed.exhausted);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    // Advance past the actual deadline inside the first SQL step, even on a NULL row.
    let calls_in_sql = calls.clone();
    let limit = Duration::from_millis(100);
    tx.create_scalar_function(
        "expire",
        0,
        rusqlite::functions::FunctionFlags::SQLITE_UTF8,
        move |_| {
            let start = std::time::Instant::now();
            while start.elapsed() < limit {
                std::thread::yield_now();
            }
            calls_in_sql.fetch_add(1, Ordering::SeqCst);
            Ok(None::<String>)
        },
    )
    .unwrap();
    let mut stmt = tx
        .prepare("SELECT 1,expire() UNION ALL SELECT 2,probe()")
        .unwrap();
    let mut rows = stmt.query([]).unwrap();
    let mut budget = CandidateBudget::new(Policy {
        timeout: Some(limit),
        ..Policy::default()
    });
    let status = verify_rows_with_budget(&mut rows, &matcher, None, &mut budget, |_| {
        panic!("expired")
    })
    .unwrap();
    assert_eq!(
        (budget.stop, status.exhausted),
        (BudgetStop::Timeout, false)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert_eq!(budget.last_verified, None);
}

#[test]
fn candidate_budget_commits_only_verified_documents() {
    use kfind::database::Policy;
    use kfind_sqlite::{BudgetStop, CandidateBudget, Selection, verify_rows_with_budget};
    use std::time::Duration;
    let mut db = Connection::open_in_memory().unwrap();
    IndexedStore::create(&mut db).unwrap();
    let tx = db.transaction().unwrap();
    let store = IndexedStore::open(&tx).unwrap();
    for (id, text) in [(-7, "🙂"), (-1, ""), (4, "원문"), (19, "원문 원문")] {
        store.upsert(id, text).unwrap();
    }
    let matcher = Engine::new()
        .unwrap()
        .compile_morphology("lit:원문", &options())
        .unwrap();
    let expected = collect(&store, &matcher, SearchMode::Scan);
    assert_eq!(expected.len(), 2);
    for mode in [SearchMode::Scan, SearchMode::Indexed] {
        let mut state = CandidateBudget::new(Policy {
            max_candidate_documents: Some(0),
            max_candidate_bytes: Some(3),
            ..Policy::default()
        });
        let mut actual = Vec::new();
        let mut page = |state: &mut CandidateBudget| {
            store
                .search_with_budget(&matcher, mode, state, |doc| {
                    actual.push(doc);
                    ControlFlow::Continue(())
                })
                .unwrap()
                .exhausted
        };
        assert!(!page(&mut state));
        assert_eq!(state.stop, BudgetStop::Documents);
        state.extend(3, 0, Duration::ZERO);
        assert!(!page(&mut state));
        assert_eq!(state.stop, BudgetStop::Bytes);
        assert_eq!(state.last_verified, None);
        state.extend(0, 7, Duration::ZERO);
        assert!(!page(&mut state));
        assert_eq!(state.last_verified, Some(4));
        if mode == SearchMode::Scan {
            assert_eq!((state.documents, state.bytes), (3, 10));
        }
        state.extend(1, 13, Duration::ZERO);
        assert!(page(&mut state));
        assert_eq!(state.last_verified, Some(19));
        assert_eq!(actual, expected);
    }
    let mut state = CandidateBudget::new(Policy {
        allow_full_scan: false,
        ..Policy::default()
    });
    let old = tx
        .set_limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 1)
        .unwrap();
    let status = store
        .search_with_budget(&matcher, SearchMode::Indexed, &mut state, |_| {
            panic!("scan")
        })
        .unwrap();
    assert!(!status.exhausted);
    assert_eq!(
        (state.documents, state.stop, state.selection),
        (0, BudgetStop::FullScan, Selection::All)
    );
    tx.set_limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER, old)
        .unwrap();
    state.policy.timeout = Some(Duration::ZERO);
    store
        .search_with_budget(&matcher, SearchMode::Indexed, &mut state, |_| {
            panic!("expired")
        })
        .unwrap();
    assert_eq!(state.stop, BudgetStop::Timeout);
    let mut stmt = tx
        .prepare("SELECT id,body FROM kfind_documents ORDER BY id")
        .unwrap();
    let mut rows = stmt.query([]).unwrap();
    let mut direct = CandidateBudget::new(Policy::default());
    let mut actual = Vec::new();
    verify_rows_with_budget(&mut rows, &matcher, None, &mut direct, |doc| {
        actual.push(doc);
        ControlFlow::Continue(())
    })
    .unwrap();
    assert_eq!(actual, expected);
    assert_eq!((direct.documents, direct.bytes), (4, 23));
}

#[test]
fn owned_connection_interrupt_and_reuse() {
    let db = Connection::open_in_memory().unwrap();
    let handle = db.get_interrupt_handle();
    db.create_scalar_function(
        "cancel_test",
        0,
        rusqlite::functions::FunctionFlags::default(),
        move |_| {
            handle.interrupt();
            Ok(1)
        },
    )
    .unwrap();
    let error=db.query_row("WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<1000) SELECT sum(cancel_test()) FROM n",[],|row|row.get::<_,i64>(0)).unwrap_err();
    assert_eq!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::OperationInterrupted)
    );
    assert_eq!(
        db.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn indexed_results_match_the_original_bytes_under_all_fallbacks() {
    let mut db = Connection::open_in_memory().unwrap();
    let docs = [
        (1, "🦀 사과를 먹었다."),
        (2, "배를 먹고 길을 걸었다."),
        (3, "사과를 먹었다."),
        (4, "사과\n먹었다."),
        (5, "표시 %_\" 다음\0까\0지."),
        (6, "🦀𐐷é é ￿"),
        (7, "길을 걷고 사과를 먼저 먹자."),
        (8, ""),
        (9, "사과를 먹었다."),
        (10, "길을 걸었다."),
    ];
    {
        let store = IndexedStore::create(&mut db).unwrap();
        for (id, body) in docs {
            store.upsert(id, body).unwrap();
        }
        store.check_integrity().unwrap();
    }
    let store = IndexedStore::open(&db).unwrap();
    let engine = Engine::new().unwrap();
    for normalization in [
        NormalizationMode::None,
        NormalizationMode::Nfc,
        NormalizationMode::Canonical,
    ] {
        for query in [
            "(n:사과 | n:배) v:먹다",
            "lit:까",
            "lit:𐐷é",
            "lit:￿",
            "lit:\"%_\"",
            "lit:\"\0까\0\"",
            "v:걷다",
            "j:이",
        ] {
            let matcher = engine
                .compile_morphology(
                    query,
                    &CompileOptions {
                        normalization,
                        ..options()
                    },
                )
                .unwrap();
            let original = docs
                .iter()
                .filter_map(|(id, body)| {
                    let matches = matcher.find_all_with_routes(body.as_bytes());
                    (!matches.is_empty()).then_some(VerifiedDocument { id: *id, matches })
                })
                .collect::<Vec<_>>();
            assert_eq!(
                collect(&store, &matcher, SearchMode::Scan),
                original,
                "{query}"
            );
            assert_eq!(
                collect(&store, &matcher, SearchMode::Indexed),
                original,
                "{query}"
            );
        }
    }

    let component_entries = ["사과", "배", "길"].map(|surface| MecabSourceMorphologyEntry {
        surface: surface.into(),
        pos: "NNG".into(),
        left_id: 0,
        right_id: 0,
        word_cost: 0,
        analysis_type: "*".into(),
        start_pos: "*".into(),
        end_pos: "*".into(),
        expression: "*".into(),
    });
    let component =
        encode_component_resource(COMPONENT_RESOURCE_SOURCE_DIGEST, &component_entries).unwrap();
    let component_engine = Engine::with_component_resource(component).unwrap();
    for mode in [QueryMode::Smart, QueryMode::Exact, QueryMode::Broad] {
        for max_gap in [1, 5] {
            let matcher = component_engine
                .compile_morphology(
                    "(n:사과 | n:배) v:먹다 | (n:길 v:걷다)",
                    &mode.compile_options(true, Some(max_gap)),
                )
                .unwrap();
            let scanned = collect(&store, &matcher, SearchMode::Scan);
            assert!(!scanned.is_empty(), "{mode:?} gap {max_gap}");
            assert_eq!(
                collect(&store, &matcher, SearchMode::Indexed),
                scanned,
                "{mode:?} gap {max_gap}",
            );
        }
    }

    let matcher = engine
        .compile_morphology("lit:사과 | lit:배", &options())
        .unwrap();
    let expected = collect(&store, &matcher, SearchMode::Scan);
    for limit in [
        Limit::SQLITE_LIMIT_COMPOUND_SELECT,
        Limit::SQLITE_LIMIT_VARIABLE_NUMBER,
    ] {
        let old = db.set_limit(limit, 1).unwrap();
        assert_eq!(collect(&store, &matcher, SearchMode::Indexed), expected);
        db.set_limit(limit, old).unwrap();
    }
    let result = store
        .search(&matcher, SearchMode::Indexed, |_| ControlFlow::Break(()))
        .unwrap();
    assert!(!result.exhausted);
}

#[test]
fn backfill_updates_deletes_rollback_and_reopens_one_consistent_index() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("documents.db");
    let matcher = Engine::new()
        .unwrap()
        .compile_morphology("lit:원문", &options())
        .unwrap();
    let ids = |store: &IndexedStore<'_>| {
        collect(store, &matcher, SearchMode::Indexed)
            .into_iter()
            .map(|row| row.id)
            .collect::<Vec<_>>()
    };
    {
        let mut db = Connection::open(&path).unwrap();
        IndexedStore::create(&mut db).unwrap();
        let transaction = db.transaction().unwrap();
        let store = IndexedStore::open(&transaction).unwrap();
        for (id, text) in [(1, "원문 첫째"), (2, "원문 둘째"), (3, "다른 문서")] {
            store.upsert(id, text).unwrap();
        }
        transaction.commit().unwrap();
        let transaction = db.transaction().unwrap();
        let store = IndexedStore::open(&transaction).unwrap();
        assert!(store.delete(1).unwrap());
        store.upsert(2, "대체 문장").unwrap();
        store.upsert(3, "원문 셋째").unwrap();
        assert_eq!(ids(&store), [3]);
        transaction.rollback().unwrap();
        let store = IndexedStore::open(&db).unwrap();
        assert_eq!(ids(&store), [1, 2]);
        store.upsert(3, "원문 수정").unwrap();
        assert!(store.delete(1).unwrap());
        assert!(!store.delete(1).unwrap());
        store.check_integrity().unwrap();
    }
    let db = Connection::open(&path).unwrap();
    let store = IndexedStore::open(&db).unwrap();
    assert_eq!(ids(&store), [2, 3]);
    store.rebuild().unwrap();
    assert_eq!(ids(&store), [2, 3]);
    store.check_integrity().unwrap();
}

#[test]
fn opening_rejects_replaced_maintenance_objects() {
    for ddl in [
        "DROP TRIGGER kfind_documents_insert; CREATE TRIGGER kfind_documents_insert AFTER INSERT ON kfind_documents BEGIN SELECT 1; END;",
        "DROP TRIGGER kfind_documents_update; CREATE TRIGGER kfind_documents_update AFTER UPDATE ON kfind_documents BEGIN SELECT 1; END;",
        "DROP TRIGGER kfind_documents_delete; CREATE TRIGGER kfind_documents_delete AFTER DELETE ON kfind_documents BEGIN SELECT 1; END;",
        "DROP VIEW kfind_index_content; CREATE VIEW kfind_index_content AS SELECT id, body AS tokens FROM kfind_documents;",
        "DROP TABLE kfind_grams; CREATE VIRTUAL TABLE kfind_grams USING fts5(tokens,content='kfind_index_content',content_rowid='id',tokenize='unicode61',detail=none);",
    ] {
        let mut db = Connection::open_in_memory().unwrap();
        IndexedStore::create(&mut db).unwrap();
        db.execute_batch(ddl).unwrap();
        assert!(
            matches!(IndexedStore::open(&db),Err(error) if error.to_string().contains("schema")),
            "{ddl}"
        );
    }
}

#[test]
fn corrupt_snapshot_and_unknown_format_are_reported() {
    let mut db = Connection::open_in_memory().unwrap();
    IndexedStore::create(&mut db).unwrap();
    let store = IndexedStore::open(&db).unwrap();
    store.upsert(1, "원문").unwrap();
    // Insert a posting without an original document to simulate a corrupt index.
    db.execute(
        "INSERT INTO kfind_grams(rowid, tokens) VALUES(99, kfind_gram_terms('원문'))",
        [],
    )
    .unwrap();
    assert!(store.check_integrity().is_err());
    let matcher = Engine::new()
        .unwrap()
        .compile_morphology("lit:원문", &options())
        .unwrap();
    assert!(
        store
            .search(&matcher, SearchMode::Indexed, |_| ControlFlow::Continue(()))
            .is_err()
    );
    store.rebuild().unwrap();
    store.check_integrity().unwrap();
    db.execute("UPDATE kfind_index_format SET version=999", [])
        .unwrap();
    assert!(
        matches!(IndexedStore::open(&db), Err(error) if error.to_string().contains("index format"))
    );
}

#[test]
fn unbounded_visits_preserve_bounded_routes_and_order() {
    let mut db = Connection::open_in_memory().unwrap();
    IndexedStore::create(&mut db).unwrap();
    let store = IndexedStore::open(&db).unwrap();
    for (id, body) in [
        (1, "길이 길이다. 길을 걸었다."),
        (2, "사과를 먹고 걸었다."),
        (3, "길이 길이"),
    ] {
        store.upsert(id, body).unwrap();
    }
    let engine = Engine::new().unwrap();
    for query in [
        "j:이",
        "이다",
        "(n:길 | n:사과) v:걷다",
        "lit:길 | lit:사과",
    ] {
        let matcher = engine.compile_morphology(query, &options()).unwrap();
        let mut expected = vec![];
        store
            .search(
                &matcher,
                SearchOptions {
                    mode: SearchMode::Scan,
                    max_matches_per_document: Some(usize::MAX),
                    ..Default::default()
                },
                |doc| {
                    expected.push(doc);
                    ControlFlow::Continue(())
                },
            )
            .unwrap();
        assert!(!expected.is_empty(), "{query}");
        for mode in [SearchMode::Indexed, SearchMode::Scan] {
            assert_eq!(collect(&store, &matcher, mode), expected, "{query}");
        }
    }
}

#[test]
fn verified_pages_limits_and_interruptions_are_explicit() {
    let mut db = Connection::open_in_memory().unwrap();
    IndexedStore::create(&mut db).unwrap();
    let transaction = db.transaction().unwrap();
    let store = IndexedStore::open(&transaction).unwrap();
    for (id, body) in [(2, "원문밖"), (3, "원문"), (4, "원문 원문"), (5, "원문")] {
        store.upsert(id, body).unwrap();
    }
    let options = CompileOptions {
        boundary: BoundaryPolicy::Token,
        ..options()
    };
    let matcher = Engine::new()
        .unwrap()
        .compile_morphology("lit:원문", &options)
        .unwrap();
    let mut seen = Vec::new();
    let first = store
        .search(&matcher, SearchMode::Indexed, |match_doc| {
            seen.push(match_doc.id);
            ControlFlow::Break(())
        })
        .unwrap();
    assert!(!first.exhausted);
    assert_eq!(seen, [3]);
    let next = store
        .search(
            &matcher,
            SearchOptions {
                after_id: seen.last().copied(),
                ..SearchOptions::default()
            },
            |match_doc| {
                seen.push(match_doc.id);
                ControlFlow::Continue(())
            },
        )
        .unwrap();
    assert!(next.exhausted);
    assert_eq!(seen, [3, 4, 5]);
    let error = store
        .search(
            &matcher,
            SearchOptions {
                max_matches_per_document: Some(1),
                ..SearchOptions::default()
            },
            |_| ControlFlow::Continue(()),
        )
        .unwrap_err();
    assert!(error.to_string().contains("match count exceeds limit 1"));
    let interrupt = transaction.get_interrupt_handle();
    let error = store
        .search(&matcher, SearchMode::Indexed, |_| {
            interrupt.interrupt();
            ControlFlow::Continue(())
        })
        .unwrap_err();
    assert_eq!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::OperationInterrupted)
    );
}
