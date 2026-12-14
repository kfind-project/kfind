use crate::ProjectedMatch;

/// Indices into detailed results from one query and one input.
#[derive(Debug, PartialEq, Eq)]
pub struct MatchOccurrence {
    pub primary_index: usize,
    pub alternative_indices: Vec<usize>,
}

fn same_occurrence(a: &ProjectedMatch, b: &ProjectedMatch) -> bool {
    let left = &a.routed.matched.atoms;
    let right = &b.routed.matched.atoms;
    !left.is_empty()
        && left.len() == right.len()
        && a.routed.query_atom_indices == b.routed.query_atom_indices
        && left.iter().zip(right).enumerate().all(|(i, (x, y))| {
            x.core == y.core
                && a.atoms.get(i).map_or(&[][..], |p| p.core.as_slice())
                    == b.atoms.get(i).map_or(&[][..], |p| p.core.as_slice())
                && !x.origins.is_empty()
                && x.origins
                    .iter()
                    .map(|o| o.analysis_index)
                    .eq(y.origins.iter().map(|o| o.analysis_index))
        })
}

/// Groups token interpretations without copying matches or changing enumeration.
#[must_use]
pub fn match_occurrences(matches: &[ProjectedMatch]) -> Vec<MatchOccurrence> {
    let mut groups: Vec<MatchOccurrence> = Vec::new();
    let mut from = 0;
    for (i, hit) in matches.iter().enumerate() {
        if i > 0 && matches[i - 1].routed.matched.span.start != hit.routed.matched.span.start {
            from = groups.len();
        }
        if let Some(group) = groups[from..]
            .iter_mut()
            .find(|g| same_occurrence(&matches[g.primary_index], hit))
        {
            group.alternative_indices.push(i);
        } else {
            groups.push(MatchOccurrence {
                primary_index: i,
                alternative_indices: vec![],
            });
        }
    }
    let rank = |i: usize| (!matches[i].recovered, matches[i].routed.matched.span.end);
    for group in &mut groups {
        let first = group.primary_index;
        for &i in &group.alternative_indices {
            if rank(i) > rank(group.primary_index) {
                group.primary_index = i;
            }
        }
        if group.primary_index != first {
            group
                .alternative_indices
                .retain(|&i| i != group.primary_index);
            group.alternative_indices.insert(0, first);
        }
    }
    groups
}
