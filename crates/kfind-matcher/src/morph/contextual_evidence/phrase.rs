use super::{
    ContextualUnavailable, DEFAULT_ANALYSIS_WINDOW_LIMITS, DEFAULT_LATTICE_NODE_LIMIT,
    LocalSyntaxRole, MorphMatcher, hard_sentence_break, is_token_character, normalize_window,
};
use crate::SearchStatus;
use kfind_morph::{Judgment, Uncertainty};

impl MorphMatcher {
    /// Checks gaps of verified atoms in one logical region. Violations carry
    /// the original byte offset of the terminal punctuation.
    pub fn sentence_boundary_check<'a>(
        &'a self,
        text: &'a str,
        status: &'a std::cell::Cell<SearchStatus>,
    ) -> impl FnMut(usize, usize) -> Judgment<usize> + 'a {
        // Cache by source offset within this logical region, including replay.
        let mut last = None;
        move |end, start| {
            // Once an insertion opens, later stops may belong to it.
            let Some(source) = text.get(end..start) else {
                return Judgment::Undetermined(Uncertainty::InsufficientSpan);
            };
            let mut outcome = Judgment::Undetermined(Uncertainty::NoSelectedPath);
            let gap = source
                .split(['(', '[', '{', '“', '‘', '"', '\'', '「', '『', '（'])
                .next()
                .unwrap_or_default();
            for (offset, stop) in gap.match_indices(hard_sentence_break) {
                let at = end + offset;
                if stop.starts_with(char::is_whitespace)
                    || !text[at + stop.len()..start].starts_with(char::is_whitespace)
                {
                    continue;
                }
                if last.is_none_or(|(previous, _)| previous != at) {
                    let decision = self.independent_end(text, at).unwrap_or_else(|reason| {
                        status.set(status.get().max(reason.search_status()));
                        Judgment::Undetermined(reason.uncertainty())
                    });
                    last = Some((at, decision));
                }
                if let Some((_, decision)) = last {
                    outcome = decision;
                    if matches!(outcome, Judgment::Violated(_)) {
                        break;
                    }
                }
            }
            outcome
        }
    }

    fn independent_end(
        &self,
        text: &str,
        at: usize,
    ) -> Result<Judgment<usize>, ContextualUnavailable> {
        let limits = DEFAULT_ANALYSIS_WINDOW_LIMITS;
        let mut from = at;
        for (offset, ch) in text[..at].char_indices().rev() {
            if !is_token_character(ch) {
                break;
            }
            from = offset;
            if at - from > limits.raw_sentence_bytes() {
                return Err(ContextualUnavailable::Window(
                    crate::AnalysisWindowError::RawBytes {
                        minimum: at - from,
                        limit: limits.raw_sentence_bytes(),
                    },
                ));
            }
        }
        if from == at {
            return Ok(Judgment::Undetermined(Uncertainty::MissingContext));
        }
        let resolver = self
            .constraint_resolver
            .as_ref()
            .ok_or(ContextualUnavailable::ComponentResource)?;
        let window =
            normalize_window(text, from..at, limits).map_err(ContextualUnavailable::Window)?;
        let word = window.normalized();
        let syntax = resolver
            .local_syntax(
                word,
                0..word.len(),
                DEFAULT_LATTICE_NODE_LIMIT,
                is_token_character,
            )
            .map_err(ContextualUnavailable::LocalStructure)?;
        if syntax.paths.iter().any(|path| {
            matches!(
                path.role,
                LocalSyntaxRole::Nominal
                    | LocalSyntaxRole::Subject
                    | LocalSyntaxRole::Object
                    | LocalSyntaxRole::Genitive
            )
        }) {
            return Ok(Judgment::Undetermined(Uncertainty::MultipleAnalyses));
        }
        if syntax
            .paths
            .iter()
            .any(|path| path.role == LocalSyntaxRole::Final)
        {
            return Ok(Judgment::Violated(at));
        }
        Ok(Judgment::Undetermined(Uncertainty::NoSelectedPath))
    }
}
