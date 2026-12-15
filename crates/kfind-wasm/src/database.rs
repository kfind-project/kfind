use super::{JsSourceOptions, SearchMatcher, nonnegative_u32};
use js_sys::{Array, Object, Reflect};
use kfind::mongodb::Query;
use wasm_bindgen::prelude::*;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Candidates {
    original: &'static str,
    effective: &'static str,
    anchor_bytes: Option<usize>,
    nodes: usize,
    bindings: usize,
}

pub(super) fn candidates(
    plan: &kfind::CandidatePlan<'_>,
    fallback: Option<&str>,
    bindings: usize,
) -> Candidates {
    use kfind::database::Coverage;
    let (original, bytes) = match kfind::database::coverage(plan) {
        Coverage::All => ("all", None),
        Coverage::Empty => ("empty", None),
        Coverage::Restricted(n) => ("restricted", Some(n)),
    };
    Candidates {
        original,
        effective: if fallback.is_some() { "all" } else { original },
        anchor_bytes: bytes.filter(|_| fallback.is_none()),
        nodes: plan.nodes().len(),
        bindings,
    }
}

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
        let plan = self.inner.candidate_plan(options.source_options());
        let condition = kfind::mysql::predicate(
            &plan,
            &fields.iter().map(String::as_str).collect::<Vec<_>>(),
            nonnegative_u32(bound, "bound")?,
        )
        .map_err(JsError::new)?;
        let result = entry("sql", condition.sql.into())?;
        Reflect::set(
            &result,
            &"candidates".into(),
            &serde_wasm_bindgen::to_value(&candidates(
                &plan,
                condition.fallback,
                condition.parameters.len(),
            ))?,
        )?;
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
        let plan = self.inner.candidate_plan(options.source_options());
        let condition = kfind::mongodb::filter(
            &plan,
            &fields.iter().map(String::as_str).collect::<Vec<_>>(),
        )
        .map_err(JsError::new)?;
        let result = entry("filter", bson(condition.query)?)?;
        Reflect::set(
            &result,
            &"candidates".into(),
            &serde_wasm_bindgen::to_value(&candidates(&plan, condition.fallback, 0))?,
        )?;
        if let Some(reason) = condition.fallback {
            Reflect::set(&result, &"fallback".into(), &reason.into())?;
        }
        Ok(result)
    }
}
