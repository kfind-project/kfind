#[path = "../../../database/driver_cases.rs"]
mod cases;
use cases::*;
use tokio_postgres::{IsolationLevel, NoTls, types::ToSql};

#[tokio::test]
async fn resume() -> Result<(), Error> {
    let url = std::env::var("DATABASE_URL")?;
    let (mut db, connection) = tokio_postgres::connect(&url, NoTls).await?;
    let driver = tokio::spawn(connection);
    let (writer, connection) = tokio_postgres::connect(&url, NoTls).await?;
    let background = tokio::spawn(connection);
    writer
        .batch_execute(
            "CREATE TABLE resume_rows(id int primary key, tenant int,title text,body text)",
        )
        .await?;
    for (id, title, body) in rows() {
        writer
            .execute(
                "INSERT INTO resume_rows VALUES ($1,$2,$3,$4)",
                &[&id, &(if id == 5 { 2 } else { 1 }), &title, &body],
            )
            .await?;
    }
    let matcher = matcher()?;
    let paths = ["title", "body"];
    let search = kfind::postgres::Search::new(&matcher, options(), &paths, 2)?;
    let tx = db
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await?;
    let pid: i32 = tx.query_one("SELECT pg_backend_pid()", &[]).await?.get(0);
    tx.query_one("SELECT count(*) FROM resume_rows", &[])
        .await?;
    writer
        .execute("UPDATE resume_rows SET body='' WHERE id=4", &[])
        .await?;
    let read = async |key: i32, candidate: bool| {
        let mut sql = String::from(
            "DECLARE items NO SCROLL CURSOR FOR SELECT id,title,body FROM resume_rows WHERE tenant=$1 AND id>$2",
        );
        let mut args: Vec<&(dyn ToSql + Sync)> = vec![&1_i32, &key];
        if candidate {
            sql.push_str(" AND ");
            sql.push_str(&search.predicate().sql);
            for p in &search.predicate().parameters {
                args.push(p);
            }
        }
        sql.push_str(" ORDER BY id");
        tx.execute(&sql, &args).await?;
        let mut result = vec![];
        loop {
            let batch = tx.query("FETCH 2 FROM items", &[]).await?;
            if batch.is_empty() {
                break;
            }
            for r in batch {
                result.push((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?));
            }
        }
        tx.batch_execute("CLOSE items").await?;
        assert!(
            tx.query("SELECT name FROM pg_cursors WHERE name='items'", &[])
                .await?
                .is_empty()
        );
        Ok(result)
    };
    check(&matcher, paths, |p| search.session(p).unwrap(), read).await?;
    // 대기 중인 요청만 취소하고 savepoint로 동일 스냅샷을 복구한다.
    tx.batch_execute("SAVEPOINT waiting").await?;
    let cancel = async {
        loop {
            if !writer
                .query(
                    "SELECT 1 FROM pg_stat_activity WHERE pid=$1 AND wait_event='PgSleep'",
                    &[&pid],
                )
                .await?
                .is_empty()
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        tx.cancel_token().cancel_query(NoTls).await
    };
    let (result, signal) = tokio::join!(
        tx.query("SELECT pg_sleep(10)", &[]),
        tokio::time::timeout(std::time::Duration::from_secs(10), cancel)
    );
    signal??;
    assert_eq!(result.unwrap_err().code().unwrap().code(), "57014");
    tx.batch_execute("ROLLBACK TO waiting").await?;
    let body: String = tx
        .query_one("SELECT body FROM resume_rows WHERE id=4", &[])
        .await?
        .get(0);
    assert_eq!(body, rows()[3].2);
    tx.rollback().await?;
    drop(db);
    driver.await??;
    assert!(
        writer
            .query("SELECT 1 FROM pg_stat_activity WHERE pid=$1", &[&pid])
            .await?
            .is_empty()
    );
    writer.batch_execute("DROP TABLE resume_rows").await?;
    drop(writer);
    background.await??;
    Ok(())
}
