use super::*;
use kfind::{
    CompileOptions, NormalizationMode,
    expert::{Dependency, EngineExt, Relation, RelationPolicy, SyntaxRelation},
};

#[tokio::test]
async fn subject_evidence_in_both_databases() -> Result<(), Failure> {
    let engine = Engine::with_full_pos_and_component(
        &std::fs::read("../../../packages/kfind/assets/full-pos.bin")?,
        std::fs::read("../../../packages/kfind/assets/morphology-component-compact.kfc")?,
    )?;
    let matcher = engine.compile_morphology(
        "n:평가 v:마감되다",
        &CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        },
    )?;
    let plan = matcher.candidate_plan();
    let sql = mysql::predicate(&plan, &["body"], 1)?;
    let filter = mongo::filter(&plan, &["body"])?;
    let rows = [
        "평가가 마감되었다.",
        "평가가 끝났고 신청이 마감되었다.",
        "다른 문장.",
        "평가가 마감되었다.",
    ];
    let evidence = |id: i32, body: &str| {
        let hits = matcher
            .find_relations(
                body,
                &[Dependency {
                    left: 0,
                    right: 1,
                    relation: Relation::Direct(SyntaxRelation::NominativePredicate),
                }],
                RelationPolicy::Confirmed,
                1048576,
                100000,
            )
            .unwrap();
        (!hits.is_empty()).then(|| (id, format!("{hits:?}")))
    };
    let expected: Vec<_> = rows
        .iter()
        .zip(1..)
        .filter_map(|(body, id)| evidence(id, body))
        .collect();
    assert_eq!(expected.len(), 2);
    let pool = Pool::from_url(env::var("MYSQL_URL")?)?;
    let mut conn = pool.get_conn().await?;
    conn.query_drop(
        "CREATE TEMPORARY TABLE evidence (id INT, tenant INT, body TEXT) CHARSET=utf8mb4",
    )
    .await?;
    let client = Client::with_uri_str(env::var("MONGO_URL")?).await?;
    let db = client.default_database().ok_or("database required")?;
    let name = format!("evidence_{}", std::process::id());
    db.create_collection(&name).await?;
    let collection = db.collection::<Document>(&name);
    for (body, id) in rows.into_iter().zip(1_i32..) {
        conn.exec_drop("INSERT INTO evidence VALUES (?,1,?)", (id, body))
            .await?;
        collection
            .insert_one(doc! {"_id":id,"tenant":1,"body":body})
            .await?;
    }
    let mut args = vec![Value::from(1)];
    args.extend(sql.parameters.into_iter().map(Value::from));
    let sql_rows: Vec<(i32, String)> = conn
        .exec(
            format!(
                "SELECT id,body FROM evidence WHERE tenant=? AND {} ORDER BY id",
                sql.sql
            ),
            Params::Positional(args),
        )
        .await?;
    let docs: Vec<Document> = collection
        .find(doc! {"$and":[doc!{"tenant":1},bson(&filter.query)]})
        .sort(doc! {"_id":1})
        .await?
        .try_collect()
        .await?;
    collection.drop().await?;
    assert_eq!(
        expected,
        sql_rows
            .iter()
            .filter_map(|(id, text)| evidence(*id, text))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        expected,
        docs.iter()
            .filter_map(|row| evidence(row.get_i32("_id").unwrap(), row.get_str("body").unwrap()))
            .collect::<Vec<_>>()
    );
    drop(conn);
    pool.disconnect().await?;
    client.shutdown().await;
    Ok(())
}
