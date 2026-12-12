use std::error::Error;
use std::time::Instant;

use kfind::expert::EngineExt;
use kfind::{Engine, InputScope, SearchMode, SearchQueryOptions, SourceOptions};
use kfind_sqlite::SourceIndex;
use rusqlite::params_from_iter;
use serde_json::json;

use super::{NAME, connect, ms};

pub(super) fn read(path: &str, repeats: usize, precise: bool) -> Result<(), Box<dyn Error>> {
    let db = connect(path)?;
    let index = SourceIndex::open(&db, NAME)?;
    let engine = Engine::new()?;
    let source_options = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..SourceOptions::default()
    };
    let workloads = if precise {
        &[
            ("v:검증하다", SearchMode::Exact),
            ("(n:권한 | n:사용자) v:확인하다", SearchMode::Exact),
        ][..]
    } else {
        &[
            ("kfind-rare-probe", SearchMode::Literal),
            ("API", SearchMode::Exact),
            ("(n:권한 | n:사용자) v:확인하다", SearchMode::Exact),
            ("v:하다", SearchMode::Exact),
        ][..]
    };
    for &(query, mode) in workloads {
        let query_options = SearchQueryOptions {
            mode,
            precise,
            ..SearchQueryOptions::default()
        };
        let paths = ["scan", "expert", "public"];
        let mut reference = None;
        let mut previous_candidates = None;
        for round in 0..repeats {
            for offset in 0..paths.len() {
                let path = paths[(round + offset) % paths.len()];
                let started = Instant::now();
                let matcher = engine.compile(query, query_options)?;
                let compile_ms = ms(started.elapsed());
                let started = Instant::now();
                let filter = match path {
                    "scan" => None,
                    "expert" => {
                        let expert = if mode == SearchMode::Literal {
                            engine.compile_literal(query)?
                        } else {
                            engine.compile_morphology(query, &mode.compile_options(false, None))?
                        };
                        index.candidate_ids(&expert.candidate_plan())?
                    }
                    "public" => index.candidate_ids(&matcher.candidate_plan(source_options))?,
                    _ => unreachable!("only the declared paths are used"),
                };
                let filter_ms = ms(started.elapsed());
                let sql = filter.as_ref().map_or_else(
                    || "SELECT id, body FROM documents ORDER BY id".to_owned(),
                    |ids| {
                        format!(
                            "SELECT id, body FROM documents WHERE id IN ({}) ORDER BY id",
                            ids.sql()
                        )
                    },
                );
                let started = Instant::now();
                let mut statement = db.prepare(&sql)?;
                let prepare_ms = ms(started.elapsed());
                let started = Instant::now();
                let mut rows = statement.query(params_from_iter(
                    filter.iter().flat_map(|ids| ids.parameters()),
                ))?;
                let mut candidates = 0;
                let mut results = Vec::new();
                while let Some(row) = rows.next()? {
                    candidates += 1;
                    let result = matcher.search(row.get_ref(1)?.as_str()?, source_options);
                    if !result.matches.is_empty() {
                        results.push((row.get::<_, i64>(0)?, result.matches, result.progress));
                    }
                }
                let search_ms = ms(started.elapsed());
                assert_eq!(&results, reference.get_or_insert_with(|| results.clone()));
                if path != "scan" {
                    assert_eq!(candidates, *previous_candidates.get_or_insert(candidates));
                }
                println!(
                    "{}",
                    json!({
                        "query": query, "path": path, "round": round, "candidates": candidates,
                        "docs": results.len(), "matches": results.iter().map(|(_, hits, _)| hits.len()).sum::<usize>(),
                        "compileMs": compile_ms, "filterMs": filter_ms, "prepareMs": prepare_ms, "searchMs": search_ms,
                    })
                );
            }
        }
    }
    Ok(())
}
