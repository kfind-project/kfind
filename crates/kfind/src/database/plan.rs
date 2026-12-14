use crate::{CandidateExpr, CandidatePlan};

pub(crate) enum Term<'a> {
    Constant(bool),
    Contains(&'a str, &'a str),
    Group(bool, Vec<Self>),
}

impl<'a> Term<'a> {
    fn group(and: bool, mut terms: Vec<Self>) -> Self {
        if terms
            .iter()
            .any(|t| matches!(t, Self::Constant(value) if *value!=and))
        {
            return Self::Constant(!and);
        }
        terms.retain(|t| !matches!(t, Self::Constant(_)));
        match terms.len() {
            0 => Self::Constant(and),
            1 => terms.remove(0),
            _ => Self::Group(and, terms),
        }
    }
}

/// Bound graph expansion across all independent fields before rendering.
pub(crate) fn expand<'a>(
    plan: &CandidatePlan<'a>,
    fields: &[&'a str],
) -> Result<Term<'a>, &'static str> {
    if plan.nodes().len() > 1024 || fields.len() > 1024 {
        return Err("expression budget");
    }
    let mut budget = Budget {
        terms: 1024,
        bytes: 256 * 1024,
    };
    let mut terms = Vec::new();
    for field in fields {
        terms.push(budget.visit(plan.nodes(), plan.root(), field, 0)?);
    }
    Ok(Term::group(false, terms))
}

struct Budget {
    terms: usize,
    bytes: usize,
}
impl Budget {
    fn visit<'a>(
        &mut self,
        nodes: &[CandidateExpr<'a>],
        index: usize,
        field: &'a str,
        depth: usize,
    ) -> Result<Term<'a>, &'static str> {
        if self.terms == 0 || depth > 40 {
            return Err("expression budget");
        }
        self.terms -= 1;
        Ok(match &nodes[index] {
            CandidateExpr::All => Term::Constant(true),
            CandidateExpr::None => Term::Constant(false),
            CandidateExpr::Contains(bytes) => {
                if bytes.is_empty() {
                    return Ok(Term::Constant(true));
                }
                if bytes.len() > 8192 || bytes.len() + field.len() > self.bytes {
                    return Err("anchor budget");
                }
                self.bytes -= bytes.len() + field.len();
                Term::Contains(
                    field,
                    std::str::from_utf8(bytes).map_err(|_| "invalid UTF8")?,
                )
            }
            CandidateExpr::And(children) | CandidateExpr::Or(children) => {
                let mut terms = Vec::new();
                for &child in children {
                    terms.push(self.visit(nodes, child, field, depth + 1)?);
                }
                Term::group(matches!(nodes[index], CandidateExpr::And(_)), terms)
            }
            _ => return Err("unknown expression"),
        })
    }
}
