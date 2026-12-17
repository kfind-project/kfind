use super::*;
use kfind::{ProjectedMatch, SearchEnumeration, SearchProgress};

// Only the Worker's explicit Literal mode uses this cursor. Its one forced
// atom consumes the whole anchor without normalization or boundary tests.
#[wasm_bindgen(skip_typescript)]
pub struct LiteralCursor {
    morphology: bool,
    text: String,
    position: usize,
    offsets: (usize, u64),
    hit: ProjectedMatch,
    progress: SearchProgress,
    remaining: Option<usize>,
    matcher: RustSearchMatcher,
}

#[wasm_bindgen]
impl SearchMatcher {
    #[wasm_bindgen(js_name = literalCursor, skip_typescript)]
    pub fn literal_cursor(&self, text: String, options: JsValue) -> Result<LiteralCursor, JsError> {
        let options = JsSourceOptions::parse(options)?;
        let mut source = options.source_options();
        let remaining = source.limit.take();
        let plan = self.inner.plan();
        if !plan.explicit_literal || self.relations.is_some() || plan.raw_query.is_empty() {
            return Err(JsError::new("expected physical literal"));
        }
        // Obtain the same origins and progress as the normal visitor once.
        let mut sample = self.inner.search(&plan.raw_query, source);
        let hit = sample
            .matches
            .pop()
            .ok_or_else(|| JsError::new("missing literal atom"))?;
        Ok(LiteralCursor {
            morphology: options.morphology,
            text,
            position: 0,
            offsets: (0, 0),
            hit,
            progress: sample.progress,
            remaining,
            matcher: self.inner.clone(),
        })
    }
}

#[wasm_bindgen]
impl LiteralCursor {
    pub fn advance(&mut self) -> Result<JsValue, JsError> {
        if self.remaining == Some(0) {
            self.progress.enumeration = SearchEnumeration::Limited;
            return Ok(JsValue::UNDEFINED);
        }
        let plan = self.matcher.plan();
        let needle = plan.raw_query.as_ref();
        let Some(delta) = self.text[self.position..].find(needle) else {
            self.position = self.text.len();
            return Ok(JsValue::UNDEFINED);
        };
        let start = self.position + delta;
        self.position = start + needle.len();
        let matched = &mut self.hit.routed.matched;
        matched.span = start..self.position;
        matched.atoms[0].core = matched.span.clone();
        matched.atoms[0].token = matched.span.clone();
        if let Some(left) = &mut self.remaining {
            *left -= 1;
        }
        serialize_visited_match(
            &self.text,
            &self.hit,
            plan,
            &mut self.offsets,
            None,
            self.morphology.then_some(&self.matcher),
        )
    }

    pub fn progress(&self) -> Result<JsValue, JsError> {
        serialize_progress(self.progress)
    }
}
