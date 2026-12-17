use std::collections::{HashMap, HashSet};

use kfind::{CandidateExpr, CandidatePlan};

use super::super::grams;

pub(super) enum Predicate {
    All,
    Empty,
    Match(String),
    Shared,
}

#[derive(Clone, Copy)]
enum Condition {
    All,
    Empty,
    Node(usize),
    Shared,
}

enum Node {
    Term(String),
    Boolean {
        and: bool,
        children: Vec<usize>,
        flat: bool,
    },
}

pub(super) fn flat_disjunction(
    plan: &CandidatePlan<'_>,
    children: &[usize],
    max_bytes: usize,
) -> Option<String> {
    let mut seen = HashSet::new();
    let mut output = String::new();
    for &child in children {
        let CandidateExpr::Contains(anchor) = plan.nodes()[child] else {
            return None;
        };
        let gram = grams::probe(anchor)?;
        if !seen.insert(gram.clone()) {
            continue;
        }
        if !output.is_empty() {
            output.push_str(" OR ");
        }
        output.push_str(&gram);
        if output.len() > max_bytes {
            return None;
        }
    }
    (!output.is_empty()).then_some(output)
}

pub(super) fn expression(
    plan: &CandidatePlan<'_>,
    max_bytes: usize,
    relaxed: &mut bool,
) -> Predicate {
    let mut conditions = Vec::with_capacity(plan.nodes().len());
    let mut nodes = Vec::new();
    let mut terms = HashMap::new();
    for expr in plan.nodes() {
        let condition = match expr {
            CandidateExpr::Contains(anchor) => {
                if let Some(gram) = grams::probe(anchor) {
                    Condition::Node(*terms.entry(gram.clone()).or_insert_with(|| {
                        let id = nodes.len();
                        nodes.push(Node::Term(gram));
                        id
                    }))
                } else {
                    *relaxed = true;
                    Condition::All
                }
            }
            CandidateExpr::None => Condition::Empty,
            CandidateExpr::And(children) | CandidateExpr::Or(children) => combine(
                children,
                &conditions,
                &mut nodes,
                matches!(expr, CandidateExpr::And(_)),
            ),
            _ => Condition::All,
        };
        conditions.push(condition);
    }
    match conditions[plan.root()] {
        Condition::All => Predicate::All,
        Condition::Empty => Predicate::Empty,
        Condition::Shared => Predicate::Shared,
        Condition::Node(root) => {
            let mut output = String::new();
            if serialize(root, &nodes, &mut output, max_bytes) {
                Predicate::Match(output)
            } else {
                Predicate::Shared
            }
        }
    }
}

fn combine(
    indices: &[usize],
    conditions: &[Condition],
    nodes: &mut Vec<Node>,
    and: bool,
) -> Condition {
    let mut children = Vec::new();
    let mut shared = false;
    for &index in indices {
        let id = match conditions[index] {
            Condition::All if !and => return Condition::All,
            Condition::Empty if and => return Condition::Empty,
            Condition::All | Condition::Empty => continue,
            Condition::Shared => {
                shared = true;
                continue;
            }
            Condition::Node(id) => id,
        };
        match &nodes[id] {
            Node::Boolean {
                and: op,
                children: inner,
                ..
            } if *op == and => children.extend(inner),
            Node::Boolean { flat: false, .. } => shared = true,
            _ => children.push(id),
        }
    }
    // Retain deeply nested conditions as shared CTEs to avoid expanding paths
    // and leaving FTS parser depth dependent on query nesting.
    if shared {
        return Condition::Shared;
    }
    let mut seen = HashSet::new();
    children.retain(|id| seen.insert(*id));
    if !and && children.len() > 1 {
        // The index contains every 1..=3 scalar prefix of an indexed gram.
        // In an OR, the shorter probe already covers all rows of the longer one.
        let terms: HashSet<_> = children
            .iter()
            .filter_map(|&id| match &nodes[id] {
                Node::Term(term) => Some(term.as_str()),
                _ => None,
            })
            .collect();
        children.retain(|&id| match &nodes[id] {
            Node::Term(term) => !(3..term.len())
                .step_by(2)
                .any(|end| terms.contains(&term[..end])),
            _ => true,
        });
    }
    match children.as_slice() {
        [] if and => Condition::All,
        [] => Condition::Empty,
        [child] => Condition::Node(*child),
        _ => {
            let flat = children
                .iter()
                .all(|&id| matches!(nodes[id], Node::Term(_)));
            // A homogeneous group can absorb other groups of the same
            // operator. An alternating group may contain only flat groups.
            if children
                .iter()
                .any(|&id| matches!(nodes[id], Node::Boolean { flat: false, .. }))
            {
                return Condition::Shared;
            }
            let id = nodes.len();
            nodes.push(Node::Boolean {
                and,
                children,
                flat,
            });
            Condition::Node(id)
        }
    }
}

fn serialize(id: usize, nodes: &[Node], output: &mut String, max_bytes: usize) -> bool {
    match &nodes[id] {
        Node::Term(gram) => output.push_str(gram),
        Node::Boolean { and, children, .. } => {
            output.push('(');
            let join = if *and { " AND " } else { " OR " };
            for (position, &child) in children.iter().enumerate() {
                if position != 0 {
                    output.push_str(join);
                }
                if !serialize(child, nodes, output, max_bytes) {
                    return false;
                }
            }
            output.push(')');
        }
    }
    output.len() <= max_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_coverage_is_local_to_a_disjunction() {
        let mut nodes: Vec<_> = ["길이", "길", "김", "길에서"]
            .map(|s| Node::Term(grams::probe(s.as_bytes()).unwrap()))
            .into();
        let conditions = (0..4).map(Condition::Node).collect::<Vec<_>>();
        for (and, expected) in [(false, vec![1, 2]), (true, vec![0, 1, 2, 3])] {
            let Condition::Node(id) = combine(&[0, 1, 2, 3], &conditions, &mut nodes, and) else {
                panic!("expected a boolean expression")
            };
            let Node::Boolean { children, .. } = &nodes[id] else {
                panic!("expected a group")
            };
            assert_eq!(*children, expected);
        }
    }
}
