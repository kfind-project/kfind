//! PostgreSQL predicates and ordered document verification. The caller owns the snapshot.
pub use crate::database::Page;
use crate::{CandidateExpr, CandidatePlan, SearchMatcher, SourceOptions};
use crate::{ProjectedMatch, ScopedSearchResult, SearchEnumeration};
use std::fmt::Write;
use std::num::NonZeroUsize;

/// Prepared once per query and source scope.
pub struct Search<'a> {
    inner: crate::database::Search<'a, Predicate>,
}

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
            inner: crate::database::Search::prepare(matcher, options, fields.len(), condition),
        })
    }

    pub fn session<K>(
        &self,
        policy: crate::database::Policy,
    ) -> Result<crate::database::Session<'_, 'a, Predicate, K>, &'static str> {
        self.inner.start(
            policy,
            self.predicate().fallback,
            self.predicate().parameters.len(),
        )
    }

    #[must_use]
    pub fn predicate(&self) -> &Predicate {
        self.inner.condition()
    }

    /// Emit matches in field order until the visitor stops or the page fills.
    pub fn visit_matches<K, T: AsRef<str>, E: From<&'static str>>(
        &self,
        rows: impl IntoIterator<Item = Result<(K, Vec<Option<T>>), E>>,
        limit: NonZeroUsize,
        emit: impl FnMut(&K, usize, ProjectedMatch) -> Result<bool, E>,
    ) -> Result<(Page, SearchEnumeration), E> {
        self.inner.visit_matches(rows, limit, emit)
    }

    /// Resume with the same snapshot and the last completed document key.
    pub fn page<K, T: AsRef<str>, E: From<&'static str>>(
        &self,
        rows: impl IntoIterator<Item = Result<(K, Vec<Option<T>>), E>>,
        limit: NonZeroUsize,
        visit: impl FnMut(K, Vec<(usize, ScopedSearchResult)>) -> Result<(), E>,
    ) -> Result<Page, E> {
        self.inner.page(rows, limit, visit)
    }
}
