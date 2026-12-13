use rusqlite::{Connection, OptionalExtension, Result};

use super::MissingIndexSchema;
use crate::user_error;

// Compare only the DDL emitted by this crate. SQLite strips the database
// qualifier on the created object and the statement's final semicolon.
pub(super) fn validate(db: &Connection, schema: &str) -> Result<()> {
    let mut lookup = db.prepare_cached(
        "SELECT sql FROM main.sqlite_schema WHERE name=?1 COLLATE NOCASE AND type=?2",
    )?;
    let mut expected = tokens(schema).peekable();
    while expected.peek().is_some() {
        let mut header = expected.clone();
        let kind = header
            .find(|s| matches!(*s, "TABLE" | "TRIGGER" | "VIEW"))
            .expect("generated object type");
        let name = header.nth(2).expect("generated main.object");
        let sql: Option<String> = lookup
            .query_row((name, kind.to_ascii_lowercase()), |row| row.get(0))
            .optional()?;
        let Some(sql) = sql else {
            return Err(user_error(MissingIndexSchema));
        };
        let mut actual = tokens(&sql);
        let mut in_header = true;
        while let Some(token) = expected.next() {
            if in_header && token == "main" {
                assert_eq!(expected.next(), Some("."));
                in_header = false;
                continue;
            }
            if token == ";" && matches!(expected.peek(), None | Some(&"CREATE")) {
                break;
            }
            if !actual.next().is_some_and(|value| {
                if token.starts_with(['\'', '"']) {
                    value == token
                } else {
                    value.eq_ignore_ascii_case(token)
                }
            }) {
                return Err(user_error(MissingIndexSchema));
            }
        }
        if actual.next().is_some() {
            return Err(user_error(MissingIndexSchema));
        }
    }
    Ok(())
}

// Keep quoted identifiers and literal values intact, including doubled quotes
// and comment delimiters embedded in caller-supplied table or column names.
fn tokens(mut sql: &str) -> impl Iterator<Item = &str> + Clone {
    std::iter::from_fn(move || {
        loop {
            sql = sql.trim_ascii_start();
            if let Some(rest) = sql.strip_prefix("--") {
                sql = rest.split_once('\n').map_or("", |(_, tail)| tail);
            } else if let Some(rest) = sql.strip_prefix("/*") {
                sql = rest.split_once("*/").map_or("", |(_, tail)| tail);
            } else {
                break;
            }
        }
        let first = sql.chars().next()?;
        let word =
            |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$') || !ch.is_ascii();
        let end = if matches!(first, '\'' | '"') {
            let mut pos = 1;
            while let Some(skip) = sql[pos..].find(first) {
                pos += skip + 1;
                if !sql[pos..].starts_with(first) {
                    break;
                }
                pos += 1;
            }
            pos
        } else if word(first) {
            sql.find(|ch| !word(ch)).unwrap_or(sql.len())
        } else {
            first.len_utf8()
        };
        let (token, rest) = sql.split_at(end);
        sql = rest;
        Some(token)
    })
}
