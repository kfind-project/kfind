use wasm_bindgen::prelude::*;

use super::{
    JsSourceOptions, MatcherExt, RustSearchMatcher, SearchMatcher, serialize_progress,
    serialize_visited_match,
};

#[wasm_bindgen]
impl SearchMatcher {
    #[wasm_bindgen(skip_typescript)]
    pub fn session(&self, workspace: f64, options: JsValue) -> Result<SearchSession, JsError> {
        let options = JsSourceOptions::parse(options)?;
        let workspace = super::nonnegative_u32(workspace, "workspaceBytes")?;
        Ok(SearchSession {
            inner: self.inner.session(options.source_options(), workspace),
            matcher: self.inner.clone(),
            offset: 0,
            line: 1,
            column: 1,
        })
    }
}

#[wasm_bindgen]
pub struct SearchSession {
    inner: kfind::SearchSession,
    matcher: RustSearchMatcher,
    offset: usize,
    line: usize,
    column: usize,
}

fn advance(text: &str, line: &mut usize, column: &mut usize) {
    if let Some((head, tail)) = text.rsplit_once('\n') {
        *line += 1 + head.matches('\n').count();
        *column = 1 + tail.encode_utf16().count();
    } else {
        *column += text.encode_utf16().count();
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
                    cursor = (0, cursor.1 + previous[cursor.0..].encode_utf16().count());
                    processed = prefix.len();
                    at = 0;
                }
                let span = &hit.routed.matched.span;
                advance(&window[at..span.start], &mut line, &mut column);
                at = span.start;
                let result = serialize_visited_match(window, &hit, plan, &mut cursor)
                    .map_err(JsValue::from)
                    .and_then(|value| {
                        emit.call4(
                            &JsValue::UNDEFINED,
                            &value,
                            &window[span.clone()].into(),
                            &line.into(),
                            &column.into(),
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
        advance(discarded, &mut self.line, &mut self.column);
        self.offset = self
            .offset
            .checked_add(discarded.encode_utf16().count())
            .ok_or_else(|| JsError::new("UTF-16 position overflow"))?;
        Ok(serialize_progress(self.inner.progress())?)
    }
}
