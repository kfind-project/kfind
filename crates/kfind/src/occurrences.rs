use crate::{ProjectedMatch, SearchEnumeration, SearchMatcher, SearchProgress, SourceOptions};
use std::num::NonZeroUsize;

impl SearchMatcher {
    /// Visits complete runs of detailed matches sharing a start. Group indices
    /// refer to the borrowed run. The verifier's status applies to the whole visit.
    pub fn visit_occurrences(
        &self,
        source: &str,
        mut options: SourceOptions<'_>,
        max_pending_matches: NonZeroUsize,
        occurrence_limit: Option<NonZeroUsize>,
        mut emit: impl FnMut(&[ProjectedMatch], MatchOccurrence) -> bool,
    ) -> Result<SearchProgress, &'static str> {
        if options.limit.is_some() {
            return Err("physical limit cannot be used with occurrences");
        }
        options.details = true;
        let mut count = 0;
        let mut flush = |run: &mut Vec<ProjectedMatch>| {
            for group in match_occurrences(run) {
                if !emit(run, group) {
                    return SearchEnumeration::Stopped;
                }
                count += 1;
                if occurrence_limit.is_some_and(|limit| limit.get() == count) {
                    return SearchEnumeration::Limited;
                }
            }
            run.clear();
            SearchEnumeration::Complete
        };
        let mut pending: Vec<ProjectedMatch> = Vec::new();
        let mut end = SearchEnumeration::Complete;
        let mut overflow = false;
        let mut progress = self.visit_matches(source, options, |hit| {
            if pending.first().is_some_and(|first| {
                first.routed.matched.span.start != hit.routed.matched.span.start
            }) {
                end = flush(&mut pending);
                if end != SearchEnumeration::Complete {
                    return false;
                }
            }
            if pending.len() == max_pending_matches.get() {
                overflow = true;
                return false;
            }
            pending.push(hit);
            true
        });
        if overflow {
            return Err("max_pending_matches exceeded");
        }
        if progress.enumeration == SearchEnumeration::Complete {
            end = flush(&mut pending);
        }
        if end != SearchEnumeration::Complete {
            progress.enumeration = end;
        }
        Ok(progress)
    }
}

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
