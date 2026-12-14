//! PostgreSQL predicates and ordered document verification. The caller owns the snapshot.
use crate::{
    CandidateExpr, CandidatePlan, ProjectedMatch, ScopedSearchResult, SearchEnumeration,
    SearchMatcher, SearchStatus, SourceOptions,
};
use std::fmt::Write;
use std::num::NonZeroUsize;

/// A parenthesized SQL condition. Append parameters after the existing bindings.
#[derive(Debug)]
pub struct Predicate {
    pub sql: String,
    pub parameters: Vec<String>,
    pub fallback: Option<&'static str>,
}

/// Lower a plan over independent, unqualified text or varchar column names.
/// Use the same field order for verification. PostgreSQL server and client must use UTF8.
pub fn predicate(
    plan: &CandidatePlan<'_>,
    fields: &[&str],
    bound: usize,
) -> Result<Predicate, &'static str> {
    if fields.is_empty()
        || fields
            .iter()
            .any(|name| name.is_empty() || name.len() > 63 || name.contains('\0'))
    {
        return Err("expected PostgreSQL column names of 1..63 bytes without NUL");
    }
    if bound > 65535 {
        return Err("too many existing PostgreSQL parameters");
    }
    let mut output = Writer {
        result: Predicate {
            sql: "(".into(),
            parameters: Vec::new(),
            fallback: None,
        },
        bound,
        slots: vec![None; plan.nodes().len()],
        terms: 0,
    };
    for (index, field) in fields.iter().enumerate() {
        if index != 0 {
            output.result.sql.push_str(" OR ");
        }
        let column = format!(
            "\"{}\"::text COLLATE pg_catalog.\"C\"",
            field.replace('"', "\"\"")
        );
        if let Err(reason) = output.emit(plan.nodes(), plan.root(), &column, 0) {
            return Ok(Predicate {
                sql: "(TRUE)".into(),
                parameters: vec![],
                fallback: Some(reason),
            });
        }
    }
    output.result.sql.push(')');
    Ok(output.result)
}

struct Writer {
    result: Predicate,
    bound: usize,
    slots: Vec<Option<usize>>,
    terms: usize,
}

impl Writer {
    fn emit(
        &mut self,
        nodes: &[CandidateExpr<'_>],
        index: usize,
        column: &str,
        depth: usize,
    ) -> Result<(), &'static str> {
        // Shared graph prefixes can expand exponentially in SQL. Bound expanded work,
        // including across fields, before allocating or descending into the next term.
        self.terms += 1;
        if self.terms > 1024 || depth > 48 {
            return Err("expression budget");
        }
        match &nodes[index] {
            CandidateExpr::All => self.result.sql.push_str("TRUE"),
            CandidateExpr::None => self.result.sql.push_str("FALSE"),
            CandidateExpr::Contains(bytes) => {
                let slot = if let Some(slot) = self.slots[index] {
                    slot
                } else {
                    let slot = self.bound + self.result.parameters.len() + 1;
                    if slot > 65535 {
                        return Err("parameter budget");
                    }
                    let anchor = std::str::from_utf8(bytes).map_err(|_| "invalid UTF8")?;
                    if anchor.contains('\0') {
                        return Err("NUL");
                    }
                    let mut pattern = String::from("%");
                    for ch in anchor.chars() {
                        if matches!(ch, '!' | '%' | '_') {
                            pattern.push('!');
                        }
                        pattern.push(ch);
                    }
                    pattern.push('%');
                    self.result.parameters.push(pattern);
                    self.slots[index] = Some(slot);
                    slot
                };
                write!(self.result.sql, "{column} LIKE ${slot} ESCAPE '!'").unwrap();
            }
            CandidateExpr::And(children) | CandidateExpr::Or(children) => {
                let sep = if matches!(nodes[index], CandidateExpr::And(_)) {
                    " AND "
                } else {
                    " OR "
                };
                self.result.sql.push('(');
                for (n, &child) in children.iter().enumerate() {
                    if n != 0 {
                        self.result.sql.push_str(sep);
                    }
                    self.emit(nodes, child, column, depth + 1)?;
                }
                self.result.sql.push(')');
            }
            _ => return Err("unknown expression"),
        }
        Ok(())
    }
}

/// Prepared once per query and source scope.
pub struct Search<'a> {
    matcher: &'a SearchMatcher,
    options: SourceOptions<'a>,
    fields: usize,
    condition: Predicate,
}

#[derive(Debug, Default)]
pub struct Page {
    pub documents: usize,
    pub exhausted: bool,
    pub verification: SearchStatus,
    pub presentation_limited: bool,
}

impl<'a> Search<'a> {
    pub fn new(
        matcher: &'a SearchMatcher,
        mut options: SourceOptions<'a>,
        fields: &[&str],
        bound: usize,
    ) -> Result<Self, &'static str> {
        options.limit = None;
        options.details = true;
        let condition = predicate(&matcher.candidate_plan(options), fields, bound)?;
        Ok(Self {
            matcher,
            options,
            fields: fields.len(),
            condition,
        })
    }

    #[must_use]
    pub fn predicate(&self) -> &Predicate {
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
                return Err("unexpected PostgreSQL field count".into());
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
                return Err("unexpected PostgreSQL field count".into());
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
