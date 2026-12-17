use super::*;
#[path = "../driver_cases.rs"]
mod cases;
use cases::{check, options, rows};

#[tokio::test]
async fn mysql_resume() -> Result<(), Failure> {
    let pool = Pool::from_url(env::var("MYSQL_URL")?)?;
    let mut writer = pool.get_conn().await?;
    let mut db = pool.get_conn().await?;
    let id = db.id();
    writer.query_drop("CREATE TABLE resume_rows(id INT PRIMARY KEY,tenant INT,title TEXT,body TEXT) CHARSET=utf8mb4").await?;
    for (key, title, body) in rows() {
        writer
            .exec_drop(
                "INSERT INTO resume_rows VALUES(?,?,?,?)",
                (key, if key == 5 { 2 } else { 1 }, title, body),
            )
            .await?;
    }
    let matcher = cases::matcher()?;
    let paths = ["title", "body"];
    let search = mysql::Search::new(&matcher, options(), &paths, 2)?;
    db.query_drop("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .await?;
    db.query_drop("START TRANSACTION WITH CONSISTENT SNAPSHOT")
        .await?;
    writer
        .query_drop("UPDATE resume_rows SET body='' WHERE id=4")
        .await?;
    check(
        &matcher,
        paths,
        |p| search.session(p).unwrap(),
        async |key, candidate| {
            let mut after = key;
            let mut result = vec![];
            loop {
                let mut sql =
                    String::from("SELECT id,title,body FROM resume_rows WHERE tenant=? AND id>?");
                let mut args = vec![Value::from(1), Value::from(after)];
                if candidate {
                    sql.push_str(" AND ");
                    sql.push_str(&search.predicate().sql);
                    args.extend(
                        search
                            .predicate()
                            .parameters
                            .iter()
                            .map(|s| Value::from(s.as_str())),
                    );
                }
                sql.push_str(" ORDER BY id LIMIT 2");
                let batch: Vec<cases::Row> = db.exec(sql, Params::Positional(args)).await?;
                let Some(last) = batch.last() else { break };
                after = last.0;
                result.extend(batch);
            }
            Ok(result)
        },
    )
    .await?;
    let cancel = async {
        let running =
            "SELECT ID FROM information_schema.processlist WHERE ID=? AND INFO LIKE '%SLEEP(10)%'";
        while writer
            .exec_first::<u32, _, _>(running, (id,))
            .await?
            .is_none()
        {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        writer.query_drop(format!("KILL QUERY {id}")).await
    };
    let (result, signal) = tokio::join!(
        db.query::<i32, _>("SELECT id FROM resume_rows WHERE id>0 AND SLEEP(10)=0 ORDER BY id"),
        tokio::time::timeout(std::time::Duration::from_secs(10), cancel)
    );
    signal??;
    assert!(
        matches!(result,Err(mysql_async::Error::Server(ref e)) if e.code==1317),
        "{result:?}"
    );
    assert_eq!(
        db.query_first::<String, _>("SELECT body FROM resume_rows WHERE id=4")
            .await?
            .unwrap(),
        rows()[3].2
    );
    db.query_drop("ROLLBACK").await?;
    db.disconnect().await?;
    assert_eq!(
        writer
            .exec_first::<u32, _, _>(
                "SELECT ID FROM information_schema.processlist WHERE ID=?",
                (id,)
            )
            .await?,
        None
    );
    writer.query_drop("DROP TABLE resume_rows").await?;
    drop(writer);
    pool.disconnect().await?;
    Ok(())
}

#[tokio::test]
async fn mongo_resume() -> Result<(), Failure> {
    let client = Client::with_uri_str(env::var("MONGO_URL")?).await?;
    let db = client.default_database().ok_or("database required")?;
    let coll = db.collection::<Document>("resume_rows");
    for (key, title, body) in rows() {
        coll.insert_one(doc!{"_id":key,"tenant":if key==5{2}else{1},"title":title,"parts":[{"body":""},{"body":body}]}).await?;
    }
    let matcher = cases::matcher()?;
    let search = mongo::Search::new(&matcher, options(), &["title", "parts.body"])?;
    let mut snapshot = client.start_session().snapshot(true).await?;
    let original = coll
        .find_one(doc! {"_id":4})
        .session(&mut snapshot)
        .await?
        .unwrap();
    coll.update_one(doc! {"_id":4}, doc! {"$set":{"parts.1.body":""}})
        .await?;
    check(
        &matcher,
        ["title", "parts.1.body"],
        |p| search.session(p).unwrap(),
        async |key, candidate| {
            let mut filter = doc! {"tenant":1,"_id":{"$gt":key}};
            if candidate {
                filter.insert("$and", vec![bson(&search.filter().query)]);
            }
            let mut cursor = coll
                .find(filter)
                .sort(doc! {"_id":1})
                .batch_size(2)
                .session(&mut snapshot)
                .await?;
            let mut result = vec![];
            while let Some(row) = cursor.next(&mut snapshot).await {
                let row = row?;
                result.push((
                    row.get_i32("_id")?,
                    row.get_str("title").ok().map(str::to_owned),
                    row.get_array("parts")?[1]
                        .as_document()
                        .unwrap()
                        .get_str("body")?
                        .to_owned(),
                ));
            }
            Ok(result)
        },
    )
    .await?;
    let admin = client.database("admin");
    let active = async || -> Result<_, Failure> {
        let result = admin
            .run_command(doc! {"currentOp":1,"command.comment":"resume-wait"})
            .await?;
        Ok(result
            .get_array("inprog")?
            .first()
            .map(|x| x.as_document().unwrap()["opid"].clone()))
    };
    let cancel = async {
        loop {
            if let Some(id) = active().await? {
                admin.run_command(doc! {"killOp":1,"op":id}).await?;
                break Ok::<_, Failure>(());
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    let wait = async {
        coll.find(doc! {"$where":"function(){sleep(1000);return true;}"})
            .comment("resume-wait")
            .await
    };
    let (result, signal) = tokio::join!(
        wait,
        tokio::time::timeout(std::time::Duration::from_secs(5), cancel)
    );
    signal??;
    let err = result.err().ok_or("query completed before cancellation")?;
    assert!(
        matches!(err.kind.as_ref(),mongodb::error::ErrorKind::Command(e) if e.code==11601),
        "{err}"
    );
    assert!(active().await?.is_none());
    assert_eq!(
        coll.find_one(doc! {"_id":4})
            .session(&mut snapshot)
            .await?
            .unwrap(),
        original
    );
    drop(snapshot);
    coll.drop().await?;
    client.shutdown().await;
    Ok(())
}
