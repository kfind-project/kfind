#[cfg(test)]
mod relations;
#[cfg(test)]
mod resume;

use futures_util::TryStreamExt;
use kfind::{
    Engine, SearchMatcher, SearchMode, SearchQueryOptions, SourceOptions, mongodb as mongo, mysql,
};
use mongodb::{
    Client,
    bson::{Bson, Document, doc},
};
use mysql_async::{Params, Pool, Value, prelude::Queryable};
use std::{env, error::Error, sync::Arc};
use tokio::{sync::mpsc, task};

type Failure = Box<dyn Error + Send + Sync>;

fn bson(query: &mongo::Query) -> Document {
    use mongo::Query::*;
    match query {
        All => doc! {},
        None => doc! {"$expr":false},
        Regex { path, pattern } => doc! {(path):{"$regex":pattern}},
        And(parts) => doc! {"$and":parts.iter().map(bson).collect::<Vec<_>>()},
        Or(parts) => doc! {"$or":parts.iter().map(bson).collect::<Vec<_>>()},
    }
}

async fn verify<K: Clone + Send + std::fmt::Debug + 'static>(
    matcher: Arc<SearchMatcher>,
    rows: Vec<(K, String)>,
) -> Result<(), Failure> {
    let (send, mut recv) = mpsc::channel(64);
    let worker = task::spawn_blocking(move || {
        let options = SourceOptions {
            details: true,
            ..Default::default()
        };
        for (id, body) in rows {
            let progress = matcher.visit_matches(&body, options, |hit| {
                send.blocking_send((id.clone(), hit)).is_ok()
            });
            if progress.verification != kfind::SearchStatus::Complete
                || progress.presentation_limited
            {
                return Err("incomplete verification");
            }
            if send.is_closed() {
                break;
            }
        }
        Ok::<_, &'static str>(())
    });
    while let Some((id, hit)) = recv.recv().await {
        println!("{id:?} {:?}", hit.routed.matched.span);
    }
    worker.await??;
    Ok(())
}

async fn mysql_rows(pool: &Pool, matcher: Arc<SearchMatcher>) -> Result<(), Failure> {
    let mut conn = pool.get_conn().await?;
    conn.query_drop("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .await?;
    let mut tx = conn
        .start_transaction(mysql_async::TxOpts::default())
        .await?;
    let plan = mysql::Search::new(&matcher, SourceOptions::default(), &["body"], 2)?;
    let sql = format!(
        "SELECT id,body FROM wiki_lines WHERE tenant=? AND id>? AND {} ORDER BY id LIMIT 64",
        plan.predicate().sql
    );
    let result = async {
        let mut after = 0_i32;
        loop {
            let mut args = vec![Value::from(1), Value::from(after)];
            args.extend(
                plan.predicate()
                    .parameters
                    .iter()
                    .map(|s| Value::from(s.as_str())),
            );
            let rows: Vec<(i32, String)> = tx.exec(&sql, Params::Positional(args)).await?;
            let Some(last) = rows.last() else { break };
            after = last.0;
            verify(matcher.clone(), rows).await?;
        }
        Ok::<_, Failure>(())
    }
    .await;
    tx.rollback().await?;
    result
}

async fn mongo_rows(client: &Client, matcher: Arc<SearchMatcher>) -> Result<(), Failure> {
    let collection = client
        .default_database()
        .ok_or("database required")?
        .collection::<Document>("wiki_lines");
    let plan = mongo::Search::new(&matcher, SourceOptions::default(), &["body"])?;
    let filter = doc! {"$and":[doc!{"tenant":1},bson(&plan.filter().query)]};
    let mut session = client.start_session().snapshot(true).await?;
    let mut cursor = collection
        .find(filter)
        .sort(doc! {"_id":1})
        .batch_size(64)
        .session(&mut session)
        .await?;
    let mut stream = cursor.stream(&mut session);
    let mut rows = Vec::<(Bson, String)>::new();
    while let Some(row) = stream.try_next().await? {
        rows.push((
            row.get("_id").ok_or("missing id")?.clone(),
            row.get_str("body")?.to_owned(),
        ));
        if rows.len() == 64 {
            verify(matcher.clone(), std::mem::take(&mut rows)).await?;
        }
    }
    if !rows.is_empty() {
        verify(matcher, rows).await?;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let matcher = Arc::new(Engine::new()?.compile(
        "인공지능",
        SearchQueryOptions {
            mode: SearchMode::Literal,
            ..Default::default()
        },
    )?);
    let pool = Pool::from_url(env::var("MYSQL_URL")?)?;
    let client = Client::with_uri_str(env::var("MONGO_URL")?).await?;
    let result = tokio::select! {
        result = async {
            mysql_rows(&pool, matcher.clone()).await?;
            mongo_rows(&client, matcher).await
        } => result,
        _ = tokio::signal::ctrl_c() => Err("cancelled".into()),
    };
    pool.disconnect().await?;
    client.shutdown().await;
    result
}
