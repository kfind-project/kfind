use super::{FACTS, Fact, RuleId, inflection_evidence};
use kfind_data::{EndingCategory, evidence::*};
use std::ops::Range;

fn missing(reason: &'static str) -> Location {
    Location {
        status: "unavailable",
        range: None,
        reason: Some(reason),
    }
}
struct Surface<'a> {
    text: &'a str,
    start: usize,
    blocked: Option<&'static str>,
}
impl Surface<'_> {
    fn point(&self, r: Range<usize>, shared: bool) -> Location {
        if let Some(reason) = self.blocked {
            return missing(reason);
        }
        if r.is_empty() || self.text.get(r.clone()).is_none() {
            return missing("unresolved-boundary");
        }
        Location {
            status: if shared { "shared" } else { "exact" },
            range: Some(self.start + r.start..self.start + r.end),
            reason: None,
        }
    }

    fn coordinates(&self, v: &MorphologyEvidence, path: &[RuleId], end: usize) -> Coordinates {
        let absent = missing(self.blocked.unwrap_or("unresolved-boundary"));
        let mut c = Coordinates {
            prefinals: vec![absent.clone(); v.prefinals.len()],
            ending: v.ending.as_ref().map(|_| absent),
        };
        if self.blocked.is_some() || v.ending.is_none() {
            return c;
        }
        let limit = path
            .iter()
            .position(|r| matches!(FACTS.get(r.as_str()), Some(Fact::PredicateBoundary)))
            .unwrap_or(path.len());
        let Some(rule) = path[..limit]
            .iter()
            .rev()
            .find_map(|r| match FACTS.get(r.as_str()) {
                Some(Fact::Ending(e)) if e.category != EndingCategory::Prefinal => Some(e),
                _ => None,
            })
        else {
            return c;
        };
        let prefix = &self.text[..end];
        let Some(form) = rule
            .forms
            .iter()
            .filter(|s| prefix.ends_with(s.as_str()) && prefix.len() > s.len())
            .max_by_key(|s| s.len())
        else {
            return c;
        };
        let mut cursor = end - form.len();
        c.ending = Some(self.point(cursor..end, false));
        for i in (0..v.prefinals.len()).rev() {
            let before = &prefix[..cursor];
            let Some((start, last)) = before.char_indices().next_back() else {
                break;
            };
            let shared = match (v.prefinals[i], last) {
                ("-었-", '셨') if i > 0 && v.prefinals[i - 1] == "-시-" => {
                    c.prefinals[i] = self.point(start..cursor, true);
                    c.prefinals[i - 1] = c.prefinals[i].clone();
                    break;
                }
                ("-었-", '였')
                    if v.applied_changes
                        .iter()
                        .any(|change| change.starts_with("contraction.")) =>
                {
                    true
                }
                ("-었-", '았' | '었' | '였') | ("-시-", '시') | ("-겠-", '겠') if start > 0 => {
                    false
                }
                ("-었-", _)
                    if crate::decompose_syllable(last).is_some_and(|s| s.jongseong == 20) =>
                {
                    true
                }
                _ => break,
            };
            c.prefinals[i] = self.point(start..cursor, shared);
            cursor = start;
        }
        c
    }
    fn predicate(&self, lemma: &'static str, v: MorphologyEvidence, path: &[RuleId]) -> Following {
        Following {
            lemma,
            form: self.point(0..self.text.len(), false),
            coordinates: self.coordinates(&v, path, self.text.len()),
            applied_changes: v.applied_changes,
            prefinals: v.prefinals,
            ending: v.ending,
        }
    }
}

fn attached(s: &Surface<'_>, path: &[RuleId]) -> (usize, Vec<Following>) {
    let Some(at) = path
        .iter()
        .position(|r| matches!(FACTS.get(r.as_str()), Some(Fact::PredicateBoundary)))
    else {
        return (s.text.len(), vec![]);
    };
    let lemma = match path[at].as_str() {
        "ending.auxiliary-gada" => "가다",
        "ending.auxiliary-oda" => "오다",
        "ending.auxiliary-boda" => "보다",
        "ending.auxiliary-jida" => "지다",
        "ending.auxiliary-naeda" => "내다",
        "ending.auxiliary-stative-hada" => "하다",
        _ => return (0, vec![]),
    };
    let mut out = vec![];
    let mut boundary = 0;
    for (i, _) in s.text.char_indices().skip(1) {
        let tail = &s.text[i..];
        crate::structure::probes::following_forms("vowel", tail, &mut |name, entry, rules| {
            if name != lemma {
                return;
            }
            let view = inflection_evidence(Some(entry), rules, tail, false);
            if view.coverage.inflection != "complete" {
                return;
            }
            let next = Surface {
                text: tail,
                start: s.start + i,
                blocked: s.blocked,
            }
            .predicate(name, view, rules);
            if !out.contains(&next) {
                out.push(next);
            }
            boundary = i;
        });
    }
    (boundary, out)
}

pub fn locate(
    mut v: MorphologyEvidence,
    path: &[RuleId],
    text: &str,
    start: usize,
    discontinuous: bool,
    mut read: impl FnMut(Range<usize>) -> String,
) -> LocatedEvidence {
    let blocked = if v.basis == "corrected" {
        Some("corrected-unmapped")
    } else if discontinuous {
        Some("discontinuous")
    } else {
        None
    };
    let surface = Surface {
        text,
        start,
        blocked,
    };
    let (mut end, following) = attached(&surface, path);
    let compound = std::mem::take(&mut v.compound)
        .into_iter()
        .map(|c| {
            let verified = crate::structure::compound::verified(path, &c);
            let bound = c.connective.len();
            let (first_stem, connection, head_form) = if verified && text.starts_with(c.connective)
            {
                end = bound;
                let (split, last) = c
                    .connective
                    .char_indices()
                    .next_back()
                    .expect("nonempty link");
                let exact = matches!(last, '아' | '어')
                    && split > 0
                    && c.first.strip_suffix('다').is_some_and(|stem| {
                        stem.chars().count() == c.connective[..split].chars().count()
                    });
                let (stem, link) = if exact {
                    (
                        surface.point(0..split, false),
                        surface.point(split..bound, false),
                    )
                } else {
                    (
                        missing("unresolved-boundary"),
                        missing("unresolved-boundary"),
                    )
                };
                (stem, link, surface.point(bound..text.len(), false))
            } else {
                (
                    missing("dictionary-candidates"),
                    missing("dictionary-candidates"),
                    missing("dictionary-candidates"),
                )
            };
            CompoundProof {
                first: c.first,
                connective: c.connective,
                head: c.head,
                lemma: c.lemma,
                position: c.position,
                evidence: if verified { "verified" } else { "candidate" },
                first_stem,
                connection,
                head_form,
            }
        })
        .collect();
    let coordinates = surface.coordinates(&v, path, end);
    let auxiliaries: Vec<_> = std::mem::take(&mut v.auxiliaries)
        .into_iter()
        .map(|a| {
            let raw = read(a.auxiliary.clone());
            let s = Surface {
                text: &raw,
                start: a.auxiliary.start,
                blocked,
            };
            let mut analyses = vec![];
            crate::structure::probes::following_forms(
                a.relation,
                &raw,
                &mut |lemma, entry, rules| {
                    let view = inflection_evidence(Some(entry), rules, &raw, false);
                    if view.coverage.inflection == "complete"
                        && view
                            .ending
                            .as_ref()
                            .is_some_and(|ending| a.ending == Some(ending.category))
                    {
                        let next = s.predicate(lemma, view, rules);
                        if !analyses.contains(&next) {
                            analyses.push(next);
                        }
                    }
                },
            );
            let reason = match analyses.len() {
                _ if a.evidence != "morphology-supported" => Some(a.evidence),
                0 => Some("auxiliary-lemma-unresolved"),
                1 => None,
                _ => Some("competing-analyses"),
            };
            AuxiliaryProof {
                host_lemma: a.host_lemma,
                host: a.host,
                auxiliary: a.auxiliary,
                relation: a.relation,
                evidence: a.evidence,
                ending: a.ending,
                analyses,
                reason,
            }
        })
        .collect();
    if !auxiliaries.is_empty() && auxiliaries.iter().all(|a| a.reason.is_none()) {
        v.coverage
            .reasons
            .retain(|r| *r != "auxiliary-lemma-unresolved");
        v.coverage.auxiliaries = "complete";
    } else if !auxiliaries.is_empty() {
        v.coverage
            .reasons
            .retain(|r| *r != "auxiliary-lemma-unresolved");
        for reason in auxiliaries.iter().filter_map(|a| a.reason) {
            if !v.coverage.reasons.contains(&reason) {
                v.coverage.reasons.push(reason);
            }
        }
    }
    LocatedEvidence {
        basis: v.basis,
        alternation: v.alternation,
        applied_changes: v.applied_changes,
        prefinals: v.prefinals,
        ending: v.ending,
        compound,
        auxiliaries,
        coverage: v.coverage,
        coordinates,
        following,
    }
}
