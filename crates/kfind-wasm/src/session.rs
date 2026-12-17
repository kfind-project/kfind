use wasm_bindgen::prelude::*;

use super::{
    JsSourceOptions, MatcherExt, RustSearchMatcher, SearchMatcher, serialize_progress,
    serialize_visited_match,
};

#[wasm_bindgen]
impl SearchMatcher {
    #[wasm_bindgen(skip_typescript)]
    pub fn session(&self, workspace: f64, options: JsValue) -> Result<SearchSession, JsError> {
        if self.relations.is_some() {
            return Err(JsError::new(
                "relation search requires a complete raw region",
            ));
        }
        let options = JsSourceOptions::parse(options)?;
        let workspace = super::nonnegative_u32(workspace, "workspaceBytes")?;
        let matcher = if options.morphology {
            self.inner.with_morphology()
        } else {
            self.inner.clone()
        };
        Ok(SearchSession {
            morphology: options.morphology,
            inner: matcher.session(options.source_options(), workspace),
            matcher,
            offset: 0,
            line: 1,
            column: 1,
        })
    }
}

#[wasm_bindgen]
pub struct SearchSession {
    morphology: bool,
    inner: kfind::SearchSession,
    matcher: RustSearchMatcher,
    offset: u64,
    line: u64,
    column: u64,
}

const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

fn advance(text: &str, line: &mut u64, column: &mut u64) {
    if let Some((head, tail)) = text.rsplit_once('\n') {
        *line += 1 + head.matches('\n').count() as u64;
        *column = 1 + tail.encode_utf16().count() as u64;
    } else {
        *column += text.encode_utf16().count() as u64;
    }
}

#[wasm_bindgen]
impl SearchSession {
    #[wasm_bindgen(js_name = takeReplayPrefix)]
    pub fn take_replay_prefix(&mut self) -> Option<String> {
        self.inner.take_replay_prefix()
    }

    #[wasm_bindgen(js_name = scanReferences)]
    pub fn scan_references(&mut self, text: &str, eof: bool) -> Result<(), JsError> {
        self.inner.scan_references(text, eof).map_err(JsError::new)
    }

    #[wasm_bindgen(getter, js_name = pendingBytes)]
    pub fn pending_bytes(&self) -> usize {
        self.inner.pending_bytes()
    }

    #[wasm_bindgen(skip_typescript)]
    pub fn push(
        &mut self,
        text: &str,
        eof: bool,
        emit: &js_sys::Function,
    ) -> Result<JsValue, JsValue> {
        self.feed(text, eof, emit, None)
    }

    #[wasm_bindgen(skip_typescript, js_name = pushOutput)]
    pub fn push_output(
        &mut self,
        text: &str,
        eof: bool,
        emit: &js_sys::Function,
        json: bool,
    ) -> Result<JsValue, JsValue> {
        self.feed(text, eof, emit, Some(json))
    }
}

impl SearchSession {
    fn feed(
        &mut self,
        text: &str,
        eof: bool,
        emit: &js_sys::Function,
        output_json: Option<bool>,
    ) -> Result<JsValue, JsValue> {
        let mut cache = (output_json == Some(true)).then(super::output::OutputOrigins::default);
        if self.offset > MAX_SAFE_INTEGER {
            return Err(JsError::new("UTF-16 position overflow").into());
        }
        let mut cursor = (0, self.offset);
        let mut processed = 0;
        let (mut line, mut column, mut at) = (self.line, self.column, 0);
        let plan = self.matcher.plan();
        let mut error = None;
        let discarded = self
            .inner
            .push_with_prefix(text, eof, |_, prefix, window, hit| {
                if prefix.len() > processed {
                    let previous = &prefix[processed..];
                    advance(&previous[at..], &mut line, &mut column);
                    cursor = (
                        0,
                        cursor.1 + previous[cursor.0..].encode_utf16().count() as u64,
                    );
                    processed = prefix.len();
                    at = 0;
                }
                let span = &hit.routed.matched.span;
                advance(&window[at..span.start], &mut line, &mut column);
                at = span.start;
                if line > MAX_SAFE_INTEGER || column > MAX_SAFE_INTEGER {
                    error = Some(JsError::new("line or column overflow").into());
                    return false;
                }
                let result = if output_json == Some(false) {
                    Ok(JsValue::UNDEFINED)
                } else {
                    serialize_visited_match(
                        window,
                        &hit,
                        plan,
                        &mut cursor,
                        cache.as_mut(),
                        self.morphology.then_some(&self.matcher),
                    )
                }
                .map_err(JsValue::from)
                .and_then(|value| {
                    emit.call4(
                        &JsValue::UNDEFINED,
                        &value,
                        &window[span.clone()].into(),
                        &JsValue::from_f64(line as f64),
                        &JsValue::from_f64(column as f64),
                    )
                });
                match result {
                    Ok(response) => response.as_bool() != Some(false),
                    Err(failure) => {
                        error = Some(failure);
                        false
                    }
                }
            })
            .map_err(JsError::new)?;
        if let Some(error) = error {
            return Err(error);
        }
        // A raw window may retain context preceding its last emitted match.
        if processed + at <= discarded.len() {
            self.line = line;
            self.column = column;
            advance(
                &discarded[processed + at..],
                &mut self.line,
                &mut self.column,
            );
        } else {
            advance(discarded, &mut self.line, &mut self.column);
        }
        let (byte, units) = cursor;
        self.offset = if processed + byte <= discarded.len() {
            units + discarded[processed + byte..].encode_utf16().count() as u64
        } else {
            self.offset + discarded.encode_utf16().count() as u64
        };
        if self.offset > MAX_SAFE_INTEGER {
            return Err(JsError::new("UTF-16 position overflow").into());
        }
        Ok(serialize_progress(self.inner.progress())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_lines_and_columns_exceed_the_wasm_address_space() {
        let boundary = u64::from(u32::MAX);
        let (mut line, mut column) = (boundary, boundary);
        advance("😀길", &mut line, &mut column);
        assert_eq!(column, boundary + 3);
        advance("\r\n\n😀", &mut line, &mut column);
        assert_eq!((line, column), (boundary + 2, 3));
    }
}
