use kfind::{
    Engine, InputScope, SearchEnumeration, SearchMatcher, SearchMode, SearchQueryOptions,
    SearchStatus, SourceOptions, postgres::Search,
};
use std::{env, error::Error, num::NonZeroUsize, sync::Arc, time::Duration};
use tokio::{
    sync::{Semaphore, mpsc},
    task,
};
use tokio_postgres::{IsolationLevel, NoTls, Transaction, types::ToSql};

type Failure = Box<dyn Error + Send + Sync>;

fn source() -> SourceOptions<'static> {
    SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    }
}

async fn search(
    tx: &Transaction<'_>,
    matcher: Arc<SearchMatcher>,
    workers: Arc<Semaphore>,
    slow: bool,
) -> Result<usize, Failure> {
    let plan = Search::new(&matcher, source(), &["body"], 1)?;
    let sql = format!(
        "DECLARE docs NO SCROLL CURSOR FOR SELECT id,body FROM posts WHERE tenant=$1 AND {} ORDER BY id",
        plan.predicate().sql
    );
    let mut params: Vec<&(dyn ToSql + Sync)> = vec![&7_i32];
    for value in &plan.predicate().parameters {
        params.push(value)
    }
    tx.execute(&sql, &params).await?;
    let mut count = 0;
    loop {
        let rows = tx.query("FETCH 16 FROM docs", &[]).await?;
        if rows.is_empty() {
            break;
        }
        let permit = workers.clone().acquire_owned().await?;
        let compiled = matcher.clone();
        let (send, mut receive) = mpsc::channel(128);
        let producer = task::spawn_blocking(move || -> Result<_, Failure> {
            let _permit = permit;
            let search = Search::new(&compiled, source(), &["body"], 1)?;
            let input = rows.into_iter().map(|row| -> Result<_, Failure> {
                Ok((
                    row.try_get::<_, i32>(0)?,
                    vec![row.try_get::<_, Option<String>>(1)?],
                ))
            });
            search.visit_matches(input, NonZeroUsize::MAX, |id, _, hit| {
                Ok(send.blocking_send((*id, hit)).is_ok())
            })
        });
        while let Some((id, hit)) = receive.recv().await {
            if id != 1 || hit.routed.matched.span != (count * 4..count * 4 + 3) {
                return Err("unexpected result order".into());
            }
            count += 1;
            if slow && count.is_multiple_of(256) {
                tokio::time::sleep(Duration::from_millis(3)).await
            }
        }
        let (page, enumeration) = producer.await??;
        if enumeration != SearchEnumeration::Complete
            || page.verification != SearchStatus::Complete
            || page.presentation_limited
        {
            return Err("incomplete search".into());
        }
    }
    tx.batch_execute("CLOSE docs").await?;
    Ok(count)
}

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Failure> {
    fn shared<T: Send + Sync>() {}
    shared::<Engine>();
    shared::<SearchMatcher>();
    let (mut client, connection) =
        tokio_postgres::connect(&env::var("DATABASE_URL")?, NoTls).await?;
    let driver = tokio::spawn(connection);
    client
        .batch_execute(
            "CREATE TEMP TABLE posts(id int PRIMARY KEY,tenant int,body text);
        INSERT INTO posts VALUES (1,7,repeat('API ',100001)), (2,8,'API'), (3,7,NULL)",
        )
        .await?;
    let matcher = task::spawn_blocking(|| -> Result<_, Failure> {
        let engine = Engine::new()?;
        Ok(Arc::new(engine.compile(
            "API",
            SearchQueryOptions {
                mode: SearchMode::Literal,
                ..Default::default()
            },
        )?))
    })
    .await??;
    let workers = Arc::new(Semaphore::new(2));
    let tx = client
        .build_transaction()
        .read_only(true)
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await?;
    let cancel = async {
        if let Ok(ms) = env::var("SEARCH_TIMEOUT_MS") {
            tokio::time::sleep(Duration::from_millis(ms.parse()?)).await;
            return Err::<usize, Failure>("timeout".into());
        }
        std::future::pending().await
    };
    let result = tokio::select! {
        value=search(&tx,matcher,workers,env::args().any(|arg|arg=="--slow"))=>value,
        reason=cancel=>reason,
        result=tokio::signal::ctrl_c()=>{result?;Err("cancelled".into())},
    };
    match &result {
        Ok(100001) => tx.commit().await?,
        _ => tx.rollback().await?,
    }
    drop(client);
    driver.await??;
    let count = result?;
    if count != 100001 {
        return Err("unexpected count".into());
    }
    println!("{count}");
    Ok(())
}
