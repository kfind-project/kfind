use super::{JsSourceOptions, SearchMatcher, nonnegative_u32};
use js_sys::{Array, Object, Reflect};
use kfind::mongodb::Query;
use wasm_bindgen::prelude::*;

fn entry(key: &str, value: JsValue) -> Result<JsValue, JsValue> {
    let obj = Object::new();
    Reflect::set(&obj, &key.into(), &value)?;
    Ok(obj.into())
}

fn bson(query: Query) -> Result<JsValue, JsValue> {
    let op = if matches!(query, Query::And(_)) {
        "$and"
    } else {
        "$or"
    };
    match query {
        Query::All => Ok(Object::new().into()),
        Query::None => entry("$expr", JsValue::FALSE),
        Query::Regex { path, pattern } => entry(&path, entry("$regex", pattern.into())?),
        Query::And(parts) | Query::Or(parts) => {
            let values = Array::new();
            for part in parts {
                values.push(&bson(part)?);
            }
            entry(op, values.into())
        }
    }
}

#[wasm_bindgen]
impl SearchMatcher {
    #[wasm_bindgen(js_name=mysqlPredicate,skip_typescript)]
    pub fn mysql_predicate(
        &self,
        fields: JsValue,
        bound: f64,
        options: JsValue,
    ) -> Result<JsValue, JsValue> {
        let options = JsSourceOptions::parse(options)?;
        let fields: Vec<String> = serde_wasm_bindgen::from_value(fields)?;
        let condition = kfind::mysql::predicate(
            &self.inner.candidate_plan(options.source_options()),
            &fields.iter().map(String::as_str).collect::<Vec<_>>(),
            nonnegative_u32(bound, "bound")?,
        )
        .map_err(JsError::new)?;
        let result = entry("sql", condition.sql.into())?;
        Reflect::set(
            &result,
            &"parameters".into(),
            &serde_wasm_bindgen::to_value(&condition.parameters)?,
        )?;
        if let Some(reason) = condition.fallback {
            Reflect::set(&result, &"fallback".into(), &reason.into())?;
        }
        Ok(result)
    }

    #[wasm_bindgen(js_name=mongoFilter,skip_typescript)]
    pub fn mongo_filter(&self, fields: JsValue, options: JsValue) -> Result<JsValue, JsValue> {
        let options = JsSourceOptions::parse(options)?;
        let fields: Vec<String> = serde_wasm_bindgen::from_value(fields)?;
        let condition = kfind::mongodb::filter(
            &self.inner.candidate_plan(options.source_options()),
            &fields.iter().map(String::as_str).collect::<Vec<_>>(),
        )
        .map_err(JsError::new)?;
        let result = entry("filter", bson(condition.query)?)?;
        if let Some(reason) = condition.fallback {
            Reflect::set(&result, &"fallback".into(), &reason.into())?;
        }
        Ok(result)
    }
}
