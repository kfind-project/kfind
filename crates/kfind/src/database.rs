use crate::{
    ProjectedMatch, ScopedSearchResult, SearchEnumeration, SearchMatcher, SearchStatus,
    SourceOptions,
};
pub(crate) mod plan;
mod policy;
pub use policy::{BudgetPage, Coverage, Policy, Session, Stop, coverage};
use std::num::NonZeroUsize;
/// Prepared once per query and source scope.
pub struct Search<'a, C> {
    matcher: &'a SearchMatcher,
    options: SourceOptions<'a>,
    fields: usize,
    condition: C,
}

#[derive(Debug, Default)]
pub struct Page {
    pub documents: usize,
    pub exhausted: bool,
    pub verification: SearchStatus,
    pub presentation_limited: bool,
}

impl<'a, C> Search<'a, C> {
    pub(crate) fn prepare(
        matcher: &'a SearchMatcher,
        mut options: SourceOptions<'a>,
        fields: usize,
        condition: C,
    ) -> Self {
        options.limit = None;
        options.details = true;
        Self {
            matcher,
            options,
            fields,
            condition,
        }
    }
    pub(crate) fn condition(&self) -> &C {
        &self.condition
    }
    /// Emit individual matches in field order. Returning false stops the page
    /// inside the current document. Verification covers only the visited prefix.
    pub fn visit_matches<K, T: AsRef<str>, E: From<&'static str>>(
        &self,
        rows: impl IntoIterator<Item = Result<(K, Vec<Option<T>>), E>>,
        limit: NonZeroUsize,
        mut emit: impl FnMut(&K, usize, ProjectedMatch) -> Result<bool, E>,
    ) -> Result<(Page, SearchEnumeration), E> {
        let mut page = Page::default();
        for row in rows {
            let (key, fields) = row?;
            if fields.len() != self.fields {
                return Err("unexpected document field count".into());
            }
            let mut matched = false;
            for (index, field) in fields.into_iter().enumerate() {
                let Some(text) = field else { continue };
                let mut error = None;
                let progress = self
                    .matcher
                    .visit_matches(text.as_ref(), self.options, |hit| {
                        if !matched {
                            page.documents += 1;
                            matched = true;
                        }
                        match emit(&key, index, hit) {
                            Ok(next) => next,
                            Err(e) => {
                                error = Some(e);
                                false
                            }
                        }
                    });
                if let Some(e) = error {
                    return Err(e);
                }
                page.verification = page.verification.max(progress.verification);
                page.presentation_limited |= progress.presentation_limited;
                if progress.enumeration != SearchEnumeration::Complete {
                    return Ok((page, progress.enumeration));
                }
            }
            if page.documents == limit.get() {
                return Ok((page, SearchEnumeration::Limited));
            }
        }
        page.exhausted = true;
        Ok((page, SearchEnumeration::Complete))
    }

    /// Consume a fallible cursor until EOF or a full document page. Resume the same
    /// iterator or use the last visited key in the same read-only snapshot.
    pub fn page<K, T: AsRef<str>, E: From<&'static str>>(
        &self,
        rows: impl IntoIterator<Item = Result<(K, Vec<Option<T>>), E>>,
        limit: NonZeroUsize,
        mut visit: impl FnMut(K, Vec<(usize, ScopedSearchResult)>) -> Result<(), E>,
    ) -> Result<Page, E> {
        let mut status = Page::default();
        for row in rows {
            let (key, fields) = row?;
            if fields.len() != self.fields {
                return Err("unexpected document field count".into());
            }
            let mut hits = Vec::new();
            for (i, field) in fields.into_iter().enumerate() {
                let Some(text) = field else { continue };
                let result = self.matcher.search(text.as_ref(), self.options);
                status.verification = status.verification.max(result.progress.verification);
                status.presentation_limited |= result.progress.presentation_limited;
                if !result.matches.is_empty() {
                    hits.push((i, result));
                }
            }
            if !hits.is_empty() {
                visit(key, hits)?;
                status.documents += 1;
                if status.documents == limit.get() {
                    return Ok(status);
                }
            }
        }
        status.exhausted = true;
        Ok(status)
    }
}
