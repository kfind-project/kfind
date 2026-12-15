//! Driver-independent MongoDB query tree for scalar and array text fields.
pub use crate::database::Page;
use crate::{
    CandidatePlan, SearchMatcher, SourceOptions,
    database::plan::{Term, expand},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Query {
    All,
    None,
    Regex { path: String, pattern: String },
    And(Vec<Self>),
    Or(Vec<Self>),
}

#[derive(Debug)]
pub struct Filter {
    pub query: Query,
    pub fallback: Option<&'static str>,
}

pub fn filter(plan: &CandidatePlan<'_>, fields: &[&str]) -> Result<Filter, &'static str> {
    if fields.is_empty()
        || fields.iter().any(|path| {
            path.len() > 4096
                || path.split('.').count() > 100
                || path.split('.').any(|part| {
                    part.is_empty()
                        || part.contains(['\0', '$'])
                        || part.bytes().all(|b| b.is_ascii_digit())
                        || matches!(part, "__proto__" | "prototype" | "constructor")
                })
        })
    {
        return Err("invalid MongoDB path");
    }
    Ok(match expand(plan, fields).and_then(query) {
        Ok(query) => Filter {
            query,
            fallback: None,
        },
        Err(reason) => Filter {
            query: Query::All,
            fallback: Some(reason),
        },
    })
}

fn query(term: Term<'_>) -> Result<Query, &'static str> {
    Ok(match term {
        Term::Constant(true) => Query::All,
        Term::Constant(false) => Query::None,
        Term::Contains(path, anchor) => {
            if anchor.contains('\0') {
                return Err("NUL");
            }
            let mut pattern = String::new();
            for ch in anchor.chars() {
                if r"\.^$|?*+()[]{}".contains(ch) {
                    pattern.push('\\')
                }
                pattern.push(ch);
            }
            Query::Regex {
                path: path.to_owned(),
                pattern,
            }
        }
        Term::Group(and, terms) => {
            let parts = terms.into_iter().map(query).collect::<Result<_, _>>()?;
            if and {
                Query::And(parts)
            } else {
                Query::Or(parts)
            }
        }
    })
}

pub type Search<'a> = crate::database::Search<'a, Filter>;
impl<'a> Search<'a> {
    pub fn new(
        matcher: &'a SearchMatcher,
        options: SourceOptions<'a>,
        fields: &[&str],
    ) -> Result<Self, &'static str> {
        let condition = filter(&matcher.candidate_plan(options), fields)?;
        Ok(Self::prepare(matcher, options, fields.len(), condition))
    }
    pub fn session<K>(
        &self,
        policy: crate::database::Policy,
    ) -> Result<crate::database::Session<'_, 'a, Filter, K>, &'static str> {
        self.start(policy, self.filter().fallback, 0)
    }

    #[must_use]
    pub fn filter(&self) -> &Filter {
        self.condition()
    }
}
