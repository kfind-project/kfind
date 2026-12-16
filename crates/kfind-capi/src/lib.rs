#![deny(unsafe_code, unsafe_op_in_unsafe_fn)]
#[allow(unsafe_code)]
mod boundary;
mod engine;
mod result;

use serde::Deserialize;
use serde_json::{Value, json};

struct Failure(i32, Value);
type Result<T> = std::result::Result<T, Failure>;
fn fail(code: i32, message: impl ToString) -> Failure {
    Failure(code, json!({"code":code,"message":message.to_string()}))
}
fn options<T: for<'a> Deserialize<'a>>(s: &str) -> Result<T> {
    let input = if s.is_empty() { "{}" } else { s };
    if !input.trim_start().starts_with('{') {
        return Err(fail(1, "expected JSON object"));
    }
    serde_json::from_str(input).map_err(|e| {
        let mut f = fail(1, &e);
        f.1["line"] = json!(e.line());
        f.1["column"] = json!(e.column());
        f
    })
}
