//! MySQL utf8mb4 VARCHAR and TEXT candidates for server-side prepared statements.
pub use crate::database::Page;
use crate::{
    CandidatePlan, SearchMatcher, SourceOptions,
    database::plan::{Term, expand},
};
use std::fmt::Write;

#[derive(Debug)]
pub struct Predicate {
    pub sql: String,
    pub parameters: Vec<String>,
    pub fallback: Option<&'static str>,
}

pub fn predicate(
    plan: &CandidatePlan<'_>,
    fields: &[&str],
    bound: usize,
) -> Result<Predicate, &'static str> {
    if fields.is_empty()
        || fields.iter().any(|s| {
            s.is_empty()
                || s.chars().count() > 64
                || s.ends_with(' ')
                || s.chars().any(|c| c == '\0' || c > '\u{ffff}')
        })
    {
        return Err("invalid MySQL column name");
    }
    if bound > 65535 {
        return Err("too many existing parameters");
    }
    let mut output = Predicate {
        sql: "(".into(),
        parameters: vec![],
        fallback: None,
    };
    if let Err(reason) = expand(plan, fields).and_then(|term| output.write(term, bound)) {
        return Ok(Predicate {
            sql: "(TRUE)".into(),
            parameters: vec![],
            fallback: Some(reason),
        });
    }
    output.sql.push(')');
    Ok(output)
}

impl Predicate {
    fn write(&mut self, term: Term<'_>, bound: usize) -> Result<(), &'static str> {
        match term {
            Term::Constant(v) => self.sql.push_str(if v { "TRUE" } else { "FALSE" }),
            Term::Contains(field, anchor) => {
                if bound + self.parameters.len() >= 65535 {
                    return Err("parameter budget");
                }
                let mut pattern = String::from("%");
                for ch in anchor.chars() {
                    if matches!(ch, '!' | '%' | '_') {
                        pattern.push('!')
                    }
                    pattern.push(ch);
                }
                pattern.push('%');
                self.parameters.push(pattern);
                write!(
                    self.sql,
                    "CAST(`{}` AS BINARY) LIKE CAST(? AS BINARY) ESCAPE '!'",
                    field.replace('`', "``")
                )
                .unwrap();
            }
            Term::Group(and, terms) => {
                self.sql.push('(');
                for (i, term) in terms.into_iter().enumerate() {
                    if i > 0 {
                        self.sql.push_str(if and { " AND " } else { " OR " })
                    }
                    self.write(term, bound)?;
                }
                self.sql.push(')');
            }
        }
        if self.sql.len() >= 256 * 1024 {
            return Err("SQL budget");
        }
        Ok(())
    }
}

pub type Search<'a> = crate::database::Search<'a, Predicate>;
impl<'a> Search<'a> {
    pub fn new(
        matcher: &'a SearchMatcher,
        options: SourceOptions<'a>,
        fields: &[&str],
        bound: usize,
    ) -> Result<Self, &'static str> {
        let condition = predicate(&matcher.candidate_plan(options), fields, bound)?;
        Ok(Self::prepare(matcher, options, fields.len(), condition))
    }
    pub fn session<K>(
        &self,
        policy: crate::database::Policy,
    ) -> Result<crate::database::Session<'_, 'a, Predicate, K>, &'static str> {
        self.start(
            policy,
            self.predicate().fallback,
            self.predicate().parameters.len(),
        )
    }

    #[must_use]
    pub fn predicate(&self) -> &Predicate {
        self.condition()
    }
}
