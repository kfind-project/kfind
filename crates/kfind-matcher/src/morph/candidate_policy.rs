#[cfg(feature = "robust")]
use std::borrow::Cow;

use kfind_morph::{
    ConstraintResolver, ParticleVerifier, verify_copula_surface_after_nominal,
    verify_predicate_continuation,
};
#[cfg(feature = "robust")]
use kfind_query::PhraseMatch;
use kfind_query::{
    AtomPlan, BoundaryPolicy, CandidateConsumption, CandidateDecision, CandidateProgram, Origin,
    PronounContractions, QueryComposition,
};

use crate::boundary::{is_boundary_after, is_boundary_before, surrounding_token_span};

use super::{
    ADNOMINAL_RULE_IDS, ExecutedCandidate, MorphMatcher, StructuralCache, context,
    source_aligned_compound_predicate_position,
};

mod competing_analyses;
mod punctuated_particle;
pub(super) use punctuated_particle::{preceding_quote, quoted_word_before};

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ProgramPolicy {
    pub(super) redirected: bool,
    pub(super) pronoun_context: Option<PronounContext>,
    checks_possibility_subject: bool,
    attested_nominal_prefix: bool,
}

impl ProgramPolicy {
    pub(super) fn prepare(
        program: &CandidateProgram,
        atom: &AtomPlan,
        contractions: PronounContractions,
    ) -> Self {
        Self {
            redirected: program.is_redirected_adverb(atom),
            pronoun_context: PronounContext::select(
                contractions,
                atom.boundary,
                program.decision.is_structural(),
            ),
            checks_possibility_subject: program.checks_possibility_subject(atom),
            attested_nominal_prefix: matches!(
                program.core_mapping,
                kfind_query::CoreMapping::PrefixBytes(_)
            ) && matches!(
                program.consumption,
                CandidateConsumption::NominalParticleChain { .. }
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PronounContext {
    Attributive,
    Topic,
    Object,
}

impl PronounContext {
    fn select(
        contractions: PronounContractions,
        boundary: BoundaryPolicy,
        structural: bool,
    ) -> Option<Self> {
        let priority = match boundary {
            BoundaryPolicy::Any => [Self::Topic, Self::Object, Self::Attributive],
            _ if structural => [Self::Attributive, Self::Topic, Self::Object],
            _ => return None,
        };
        priority.into_iter().find(|context| match context {
            Self::Attributive => contractions.attributive,
            Self::Topic => contractions.topic,
            Self::Object => contractions.object,
        })
    }

    pub(super) fn accepts(
        self,
        haystack: &[u8],
        candidate: &ExecutedCandidate,
        resolver: &ConstraintResolver,
    ) -> bool {
        let span = &candidate.verified.token;
        match self {
            Self::Attributive => context::accepts_attributive_pronoun(haystack, span, resolver),
            Self::Topic => context::accepts_pronoun_topic(haystack, span, resolver),
            Self::Object => context::accepts_pronoun_object(haystack, span, resolver),
        }
    }
}

impl MorphMatcher {
    pub(crate) fn possibility_subject_start(&self, haystack: &[u8], start: usize) -> Option<usize> {
        if !is_boundary_before(haystack, start) {
            return None;
        }
        possibility_subject(
            haystack,
            start,
            self.constraint_resolver.as_ref()?,
            &self.particle_verifier,
        )
    }

    #[cfg(feature = "robust")]
    pub(crate) fn verify_recovered_possibility_subject<'a>(
        &self,
        source: &[u8],
        source_start: usize,
        matched: &'a PhraseMatch,
    ) -> Option<Cow<'a, PhraseMatch>> {
        let [query] = self.plan.atoms.as_slice() else {
            return Some(Cow::Borrowed(matched));
        };
        let [atom] = matched.atoms.as_slice() else {
            return Some(Cow::Borrowed(matched));
        };
        let is_action = |origin: &Origin| query.is_action_itda_origin(origin);
        if query.boundary != BoundaryPolicy::Smart
            || !atom.origins.iter().any(is_action)
            || self
                .possibility_subject_start(source, source_start)
                .is_none()
        {
            return Some(Cow::Borrowed(matched));
        }
        if atom.origins.iter().all(is_action) {
            return None;
        }
        let mut matched = matched.clone();
        matched.atoms[0].origins.retain(|origin| !is_action(origin));
        Some(Cow::Owned(matched))
    }

    pub(super) fn accepts_program<'a>(
        &self,
        haystack: &'a [u8],
        candidate: &mut ExecutedCandidate,
        branch: &CandidateProgram,
        atom: &AtomPlan,
        policy: ProgramPolicy,
        structural_cache: &mut StructuralCache<'a>,
    ) -> bool {
        let boundary = atom.boundary;
        if policy.attested_nominal_prefix {
            let accepted = is_boundary_before(haystack, candidate.anchor.start)
                && (is_boundary_after(haystack, candidate.consumed.end) || {
                    let whole = surrounding_token_span(haystack, candidate.anchor.clone());
                    context::normalized_token(haystack, candidate.anchor.clone()).is_some_and(
                        |host| {
                            context::normalized_token(haystack, candidate.anchor.end..whole.end)
                                .is_some_and(|suffix| {
                                    host.chars().next_back().is_some_and(|last| {
                                        verify_copula_surface_after_nominal(last, &suffix)
                                    })
                                })
                        },
                    )
                });
            if accepted {
                candidate.consumed = candidate.verified.core.clone();
                candidate.verified.token = candidate.verified.core.clone();
                if !candidate.verified.origins.is_empty() {
                    candidate.verified.origins.clone_from(&branch.origins);
                }
                candidate.suffix_rules.clear();
            }
            return accepted;
        }
        if boundary == BoundaryPolicy::Smart
            && punctuated_particle::rejects(
                haystack,
                &candidate.consumed,
                &candidate.verified.core,
                branch,
                atom,
                &self.particle_verifier,
            )
        {
            return false;
        }
        if boundary == BoundaryPolicy::Any && branch.is_dependent_nominal_copula_ending() {
            return self.constraint_resolver.as_ref().is_some_and(|resolver| {
                self.accepts_nominal_copula_ending(haystack, candidate, branch, resolver, &[])
            });
        }
        if boundary == BoundaryPolicy::Any
            && let Some(pronoun) = policy.pronoun_context
        {
            return self
                .constraint_resolver
                .as_ref()
                .is_some_and(|resolver| pronoun.accepts(haystack, candidate, resolver));
        }
        if boundary == BoundaryPolicy::Any && branch.consumption.composes_copula_host() {
            return is_boundary_before(haystack, candidate.consumed.start)
                && is_boundary_after(haystack, candidate.consumed.end)
                && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                    self.accepts_lost_span_copula_ending(haystack, candidate, branch, resolver)
                });
        }
        if boundary == BoundaryPolicy::Smart
            && let CandidateConsumption::PredicateContinuation {
                source_positions, ..
            } = branch.consumption
            && source_positions
                == kfind_morph::PredicatePosSet::one(kfind_morph::PredicatePos::Adjective)
            && !branch.origins.is_empty()
            && branch.origins.iter().all(|origin| {
                origin
                    .rule_path
                    .last()
                    .is_some_and(|rule| rule.as_str() == "ending.present-adnominal")
            })
            && !is_boundary_before(haystack, candidate.verified.core.start)
            && !self.constraint_resolver.as_ref().is_some_and(|resolver| {
                let core = &candidate.verified.core;
                let whole = surrounding_token_span(haystack, core.clone());
                source_aligned_compound_predicate_position(
                    haystack,
                    core,
                    &whole,
                    source_positions,
                    resolver,
                )
            })
        {
            return false;
        }
        if boundary == BoundaryPolicy::Smart
            && competing_analyses::copula_attachment_violation(haystack, candidate, branch)
                .is_some()
        {
            return false;
        }
        if boundary == BoundaryPolicy::Any
            && let Some((first, rest)) = branch.origins.split_first()
            && let Some(rule) = first.rule_path.last()
            && matches!(
                rule.as_str(),
                "ending.archaic-honorific-sa" | "ending.humble-wa"
            )
            && rest
                .iter()
                .all(|origin| origin.rule_path.last() == Some(rule))
            && !is_boundary_after(haystack, candidate.consumed.end)
        {
            return false;
        }
        if boundary == BoundaryPolicy::Smart
            && competing_analyses::ending_boundary_violation(
                haystack,
                candidate,
                branch,
                &self.particle_verifier,
            )
            .is_some()
        {
            return false;
        }
        if policy.checks_possibility_subject
            && self
                .possibility_subject_start(haystack, candidate.verified.token.start)
                .is_some()
        {
            let is_action = |origin: &Origin| atom.is_action_itda_origin(origin);
            if branch.origins.iter().all(is_action) {
                return false;
            }
            candidate
                .verified
                .origins
                .retain(|origin| !is_action(origin));
        }
        if boundary == BoundaryPolicy::Smart
            && let CandidateConsumption::PredicateContinuation {
                source_positions,
                pos,
                ..
            }
            | CandidateConsumption::StructuralPredicateEnding {
                source_positions,
                pos,
                ..
            } = branch.consumption
            && (source_positions.contains(kfind_morph::PredicatePos::AuxiliaryVerb)
                || source_positions.contains(kfind_morph::PredicatePos::AuxiliaryAdjective))
        {
            // A single accusative noun cannot supply a predicate connective.
            // Keep nominalizations and incomplete or intervening contexts open.
            let auxiliary = |origin: &Origin| {
                let analysis = &atom.analyses[usize::from(origin.analysis_index)];
                analysis.fine_pos == kfind_morph::FinePos::AuxiliaryVerb
                    && ConstraintResolver::requires_predicate_host(&analysis.lemma)
            };
            if source_positions.contains(kfind_morph::PredicatePos::Verb)
                && source_positions.contains(kfind_morph::PredicatePos::AuxiliaryVerb)
                && candidate.verified.origins.iter().any(auxiliary)
                && let Some(resolver) = self.constraint_resolver.as_ref()
                && let Some(span) =
                    competing_analyses::preceding_clause(haystack, candidate.consumed.start)
                && let Some(prefix) = context::normalized_token(haystack, span)
                && let Some(noun) = prefix.trim().strip_suffix(['을', '를'])
                && !noun.ends_with(['기', '음'])
                && noun.chars().all(crate::is_token_character)
                && resolver.has_object_marked_nominal(prefix.trim())
                && !candidate.verified.origins.iter().all(auxiliary)
            {
                candidate
                    .verified
                    .origins
                    .retain(|origin| !auxiliary(origin));
            }
            let requires_connective = |origin: &kfind_query::Origin| {
                let analysis = &atom.analyses[usize::from(origin.analysis_index)];
                matches!(&analysis.morphology, kfind_query::Morphology::Predicate(predicate)
                    if kfind_morph::requires_negative_connective(&analysis.lemma, predicate.pos))
            };
            if branch.origins.iter().any(requires_connective) {
                let host_must_match = |origin: &kfind_query::Origin| {
                    let analysis = &atom.analyses[usize::from(origin.analysis_index)];
                    matches!(&analysis.morphology, kfind_query::Morphology::Predicate(predicate)
                        if kfind_morph::requires_matching_negative_host_class(&analysis.lemma, predicate.pos))
                };
                let host_requirement = self
                    .constraint_resolver
                    .as_ref()
                    .filter(|_| branch.origins.iter().any(host_must_match))
                    .map(|resolver| competing_analyses::NegativeHostRequirement {
                        resolver,
                        particles: &self.particle_verifier,
                        pos: pos.coarse(),
                    });
                let allows_daga = |origin: &kfind_query::Origin| {
                    let analysis = &atom.analyses[usize::from(origin.analysis_index)];
                    matches!(&analysis.morphology, kfind_query::Morphology::Predicate(predicate)
                        if kfind_morph::allows_daga_auxiliary_host(&analysis.lemma, predicate.pos))
                };
                let allows_go = |origin: &kfind_query::Origin| {
                    let analysis = &atom.analyses[usize::from(origin.analysis_index)];
                    matches!(&analysis.morphology, kfind_query::Morphology::Predicate(predicate)
                        if kfind_morph::allows_go_auxiliary_host(&analysis.lemma, predicate.pos))
                };
                if let Some(evidence) = competing_analyses::negative_connective_violation(
                    haystack,
                    candidate,
                    host_requirement,
                ) {
                    let has_daga = branch.origins.iter().any(allows_daga)
                        && evidence.has_possible_daga_host(haystack);
                    let has_go = branch.origins.iter().any(allows_go)
                        && evidence.has_possible_go_host(haystack);
                    let rejects = |origin: &kfind_query::Origin| {
                        let violated = if evidence.is_negative_host_pos_violation() {
                            host_must_match(origin)
                        } else {
                            requires_connective(origin)
                        };
                        violated
                            && !(has_daga && allows_daga(origin) || has_go && allows_go(origin))
                    };
                    if branch.origins.iter().all(rejects) {
                        return false;
                    }
                    candidate.verified.origins.retain(|origin| !rejects(origin));
                }
            }
        }
        if boundary == BoundaryPolicy::Smart
            && let Some(resolver) = self.constraint_resolver.as_ref()
            && let Some(accepts) = decide_request_dalla(haystack, candidate, branch, atom, resolver)
        {
            return accepts;
        }
        if boundary == BoundaryPolicy::Smart
            && matches!(
                branch.consumption,
                CandidateConsumption::PredicateContinuation {
                    pos: kfind_morph::PredicatePos::Copula,
                    ..
                }
            )
            && is_boundary_before(haystack, candidate.verified.core.start)
            && candidate
                .suffix_rules
                .iter()
                .any(|rule| rule.as_str() == "ending.connective-meuro")
        {
            return false;
        }
        if boundary == BoundaryPolicy::Smart
            && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                punctuated_particle::rejects_quoted_determiner_prefix(
                    haystack,
                    &candidate.verified.core,
                    branch,
                    atom,
                    resolver,
                    &self.particle_verifier,
                ) || {
                    let assessment = competing_analyses::assess(
                        haystack,
                        candidate,
                        branch,
                        atom,
                        resolver,
                        &self.particle_verifier,
                    );
                    #[cfg(feature = "structured-profile")]
                    if let Some(output) = &mut structural_cache.observation {
                        *output = format!("{assessment:?}");
                    }
                    matches!(
                        assessment,
                        competing_analyses::CompetitionAssessment::Violated(_)
                    )
                }
            })
        {
            return false;
        }
        if boundary == BoundaryPolicy::Smart
            && matches!(
                branch.consumption,
                CandidateConsumption::PredicateContinuation {
                    pos: kfind_morph::PredicatePos::Verb,
                    ..
                }
            )
            && (candidate
                .suffix_rules
                .last()
                .is_some_and(|rule| rule.as_str() == "ending.connective-go")
                || (candidate.suffix_rules.is_empty()
                    && branch.origins.iter().any(|origin| {
                        origin
                            .rule_path
                            .last()
                            .is_some_and(|rule| rule.as_str() == "ending.connective-go")
                    })))
            && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                has_object_marked_adverbial_connective(haystack, &candidate.consumed, resolver)
            })
        {
            return true;
        }
        // 활용 검증기가 조건형 뒤의 강조 조사와 어절 끝을 확인했다.
        // 어절 내부에서 시작한 후보에는 앞 성분 검증이 필요하다.
        if boundary == BoundaryPolicy::Smart
            && candidate
                .suffix_rules
                .last()
                .is_some_and(|rule| rule.as_str() == "ending.necessity-yaman")
            && is_boundary_before(haystack, candidate.verified.core.start)
            && !is_boundary_after(haystack, candidate.consumed.end)
            && let Some(tail) = haystack.get(
                candidate.consumed.end
                    ..surrounding_token_span(haystack, candidate.consumed.clone()).end,
            )
            && (tail == "이".as_bytes() || tail == "이".as_bytes())
        {
            return true;
        }
        // The continuation verifier has checked the following inflected 하-.
        // Its separate token is outside the preceding verb's match.
        if boundary == BoundaryPolicy::Smart
            && is_boundary_before(haystack, candidate.consumed.start)
            && !is_boundary_after(haystack, candidate.consumed.end)
            && candidate
                .suffix_rules
                .last()
                .is_some_and(|rule| rule.as_str() == "ending.intentive-goja")
        {
            return true;
        }
        let accepted = match &branch.decision {
            CandidateDecision::Boundary(_) => {
                self.accepts_token_boundary(haystack, &candidate.verified, branch)
                    || self.accepts_boundary_adnominal_interrogative(haystack, candidate, branch)
            }
            CandidateDecision::Structural(_) => self.accepts_structural(
                haystack,
                candidate,
                branch,
                atom,
                policy.pronoun_context,
                structural_cache,
            ),
        };
        if accepted
            && boundary == BoundaryPolicy::Any
            && branch.can_extend_attached_auxiliary()
            && let Some(end) = self.verified_any_auxiliary_end(haystack, candidate, branch)
        {
            candidate.verified.token.end = end;
        }
        accepted
            || (boundary == BoundaryPolicy::Smart
                && matches!(
                    branch.consumption,
                    CandidateConsumption::PredicateContinuation {
                        pos: kfind_morph::PredicatePos::Adjective,
                        ..
                    } | CandidateConsumption::StructuralPredicateEnding {
                        pos: kfind_morph::PredicatePos::Adjective,
                        ..
                    }
                )
                && branch.origins.iter().any(|origin| {
                    candidate
                        .suffix_rules
                        .last()
                        .or_else(|| origin.rule_path.last())
                        .is_some_and(|rule| ADNOMINAL_RULE_IDS.contains(&rule.as_str()))
                })
                && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                    let consumed = &candidate.consumed;
                    let whole = surrounding_token_span(haystack, consumed.clone());
                    consumed.start > whole.start
                        && consumed.end == whole.end
                        && context::normalized_token(haystack, whole.start..consumed.start)
                            .zip(context::normalized_token(haystack, whole.clone()))
                            .is_some_and(|(left, token)| {
                                resolver.has_attached_adjective_adnominal(&token, left.len())
                                    && context::next_word_on_line(haystack, whole.end).is_some_and(
                                        |(_, head)| resolver.has_independent_nominal_head(&head),
                                    )
                            })
                }))
            || (self.plan.composition == QueryComposition::Phrase
                && self.plan.atoms.len() > 1
                && self.accepts_joined_nominal_phrase_component(haystack, candidate, branch, atom))
    }
}

fn possibility_subject(
    haystack: &[u8],
    predicate_start: usize,
    resolver: &ConstraintResolver,
    particles: &ParticleVerifier,
) -> Option<usize> {
    let (subject_start, subject) = context::previous_word_on_line(haystack, predicate_start)?;
    let tail = subject.strip_prefix('수')?;
    let has_subject_ending = tail.is_empty()
        || particles.verify_auxiliary_exact("수", tail).is_some()
        || particles.verify_exact("수", tail).is_some_and(|matched| {
            matched
                .rule_path
                .first()
                .is_some_and(|rule| rule.as_str() == "particle.subject")
        });
    if !has_subject_ending {
        return None;
    }
    let (start, modifier) = context::previous_word_on_line(haystack, subject_start)?;
    (resolver.has_predicate_adnominal_analysis(&modifier)
        || modifier
            .strip_suffix(['일', '인'])
            .is_some_and(|host| resolver.has_complete_nominal_surface(host)))
    .then_some(start)
}

fn has_object_marked_adverbial_connective(
    haystack: &[u8],
    span: &std::ops::Range<usize>,
    resolver: &ConstraintResolver,
) -> bool {
    use kfind_morph::{PredicatePos, PredicatePosSet};
    let whole = surrounding_token_span(haystack, span.clone());
    if span.start <= whole.start || span.end != whole.end {
        return false;
    }
    let verbs = PredicatePosSet::one(PredicatePos::Verb);
    context::normalized_token(haystack, whole.start..span.start)
        .is_some_and(|prefix| resolver.has_exact_adverb_surface(&prefix))
        && context::previous_word(haystack, whole.start)
            .is_some_and(|previous| resolver.has_object_marked_nominal(&previous))
        && context::normalized_token(haystack, span.clone()).is_some_and(|surface| {
            resolver.has_exact_predicate_connective_path(&surface, verbs)
                || surface
                    .strip_suffix('고')
                    .is_some_and(|stem| resolver.has_exact_action_predicate_surface(stem))
        })
        && context::next_word_on_line(haystack, whole.end).is_some_and(|(_, next)| {
            resolver.has_exact_predicate_ending_path(&next, PredicatePos::Verb)
                || resolver.has_predicate_adnominal_surface(&next)
        })
}

fn decide_request_dalla(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    atom: &AtomPlan,
    resolver: &ConstraintResolver,
) -> Option<bool> {
    use kfind_morph::CoarsePos;

    let start = candidate.verified.core.start;
    let tail = haystack.get(start..)?;
    if !(tail.starts_with("달라".as_bytes()) || tail.starts_with("달라".as_bytes())) {
        return None;
    }
    let (first, rest) = branch.origins.split_first()?;
    let analysis = atom.analyses.get(usize::from(first.analysis_index))?;
    let is_request = match (analysis.lemma.as_ref(), analysis.coarse_pos) {
        ("달다", CoarsePos::Verb) => true,
        ("다르다", CoarsePos::Adjective) => false,
        _ => return None,
    };
    if rest.iter().any(|origin| {
        atom.analyses
            .get(usize::from(origin.analysis_index))
            .is_none_or(|other| {
                other.lemma != analysis.lemma || other.coarse_pos != analysis.coarse_pos
            })
    }) {
        return None;
    }

    let span = surrounding_token_span(haystack, candidate.verified.core.clone());
    let token = context::normalized_token(haystack, start..span.end)?;
    if span.start < start {
        if !(token == "달라" || is_request_quotative(&token))
            || (is_request && candidate.consumed.end != span.end)
            || span.len() > super::MAX_CONSUMPTION_BYTES
        {
            return None;
        }
        let whole = context::normalized_token(haystack, span.clone())?;
        let prefix = context::normalized_token(haystack, span.start..start)?;
        let core = context::normalized_token(haystack, candidate.verified.core.clone())?;
        return match resolver
            .request_auxiliary_host(&whole, prefix.len()..prefix.len() + core.len())
        {
            Some(true) => Some(is_request),
            Some(false) if is_request => Some(false),
            _ => None,
        };
    }
    if token != "달라" {
        return (!is_request && is_request_quotative(&token)).then_some(false);
    }
    if !is_request {
        return None;
    }
    let next = context::next_word(haystack, span.end);
    if candidate.consumed == span
        && matches!(candidate.suffix_rules.as_slice(), [rule] if rule.as_str() == "ending.directive-ra")
        && next
            .as_deref()
            .and_then(|word| word.strip_prefix('하'))
            .is_some_and(|ending| {
                verifies_directive("하", ending, |rule| {
                    matches!(rule, "ending.directive-ra" | "ending.directive-quotative")
                })
            })
    {
        return Some(true);
    }
    None
}

pub(super) fn is_request_quotative(text: &str) -> bool {
    text.starts_with("달라")
        && verifies_directive("달", &text["달".len()..], |rule| {
            rule == "ending.directive-quotative"
        })
}

fn verifies_directive(stem: &str, ending: &str, accepts_rule: impl FnOnce(&str) -> bool) -> bool {
    use kfind_morph::{ContinuationState, PredicatePos};

    verify_predicate_continuation(ContinuationState::Eu, PredicatePos::Verb, stem, ending)
        .is_some_and(|matched| {
            matched.consumed_bytes == ending.len()
                && matches!(matched.rule_path.as_slice(), [rule] if accepts_rule(rule.as_str()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_pronoun_origins_use_the_priority_of_each_verification_path() {
        let all = PronounContractions {
            attributive: true,
            topic: true,
            object: true,
        };
        assert_eq!(
            PronounContext::select(all, BoundaryPolicy::Any, false),
            Some(PronounContext::Topic)
        );
        assert_eq!(
            PronounContext::select(all, BoundaryPolicy::Smart, true),
            Some(PronounContext::Attributive)
        );
        assert_eq!(
            PronounContext::select(all, BoundaryPolicy::Smart, false),
            None
        );
        let without_topic = PronounContractions {
            topic: false,
            ..all
        };
        assert_eq!(
            PronounContext::select(without_topic, BoundaryPolicy::Any, false),
            Some(PronounContext::Object)
        );
        let without_attributive = PronounContractions {
            attributive: false,
            ..all
        };
        assert_eq!(
            PronounContext::select(without_attributive, BoundaryPolicy::Smart, true),
            Some(PronounContext::Topic)
        );
    }
}
