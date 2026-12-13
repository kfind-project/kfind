use kfind::{Engine, InputScope, SearchMode, SearchQueryOptions, SourceOptions, postgres::Search};
use postgres::{Client, IsolationLevel, NoTls, types::ToSql};
use std::{error::Error, num::NonZeroUsize};

fn main() -> Result<(), Box<dyn Error>> {
    let mut db = Client::connect(&std::env::var("DATABASE_URL")?, NoTls)?;
    db.batch_execute(
        "CREATE TEMP TABLE posts(id integer PRIMARY KEY, tenant integer, body text);
        INSERT INTO posts VALUES (1,7,'권한 권한'),(2,7,NULL),(3,8,'권한'),(4,7,'권한');",
    )?;
    let engine = Engine::new()?;
    let matcher = engine.compile(
        "권한",
        SearchQueryOptions {
            mode: SearchMode::Literal,
            ..Default::default()
        },
    )?;
    let search = Search::new(
        &matcher,
        SourceOptions {
            scope: InputScope::Raw,
            ..Default::default()
        },
        &["body"],
        1,
    )?;
    let condition = search.predicate();
    let sql = format!(
        "DECLARE hits NO SCROLL CURSOR FOR SELECT id,body FROM posts WHERE tenant=$1 AND {} ORDER BY id",
        condition.sql
    );
    let mut parameters: Vec<&(dyn ToSql + Sync)> = vec![&7_i32];
    for pattern in &condition.parameters {
        parameters.push(pattern);
    }
    let mut tx = db
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()?;
    tx.execute(&sql, &parameters)?;
    let mut batch = Vec::new().into_iter();
    let mut rows = std::iter::from_fn(|| -> Option<Result<_, Box<dyn Error>>> {
        if batch.len() == 0 {
            match tx.query("FETCH 128 FROM hits", &[]) {
                Ok(next) => batch = next.into_iter(),
                Err(error) => return Some(Err(error.into())),
            }
        }
        batch.next().map(|row| {
            Ok((
                row.try_get::<_, i32>(0)?,
                vec![row.try_get::<_, Option<String>>(1)?],
            ))
        })
    });
    loop {
        let page = search.page(&mut rows, NonZeroUsize::MIN, |id, hits| {
            println!("{id} {}", hits[0].1.matches.len());
            Ok(())
        })?;
        println!("{page:?}");
        if page.exhausted {
            break;
        }
    }
    tx.commit()?;
    Ok(())
}
