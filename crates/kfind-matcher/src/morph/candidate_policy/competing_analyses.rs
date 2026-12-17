use std::ops::Range;

use kfind_morph::{
    CoarsePos, ConstraintResolver, DEFAULT_LATTICE_NODE_LIMIT, ParticleVerifier, PredicatePos,
};
use kfind_query::{AtomPlan, CandidateConsumption, CandidateProgram};
use unicode_general_category::{GeneralCategory, get_general_category};

use crate::boundary::{
    bounded_surrounding_token_span, is_boundary_after, is_boundary_before, next_character_with_end,
    previous_character,
};

use super::super::{ADNOMINAL_RULE_IDS, ExecutedCandidate, MAX_CONSUMPTION_BYTES, context};

mod junction;
mod modifier;
mod nominal;

#[derive(Debug, PartialEq, Eq)]
enum LocalConstraint {
    CopulaAttachment,
    TerminalEndingBoundary,
    AdnominalParticleAttachment,
    AdnominalClauseAttachment,
    MissingNegativeConnective,
    NegativeHostPartOfSpeech,
    DerivationalSuffixBoundary,
    AttachedResultStatePartOfSpeech,
    BoundCaseParticleBoundary,
    AfterClosedPredicate,
    DeclaredCompoundPredicatePos,
    UnlicensedFusedConnective,
    NominalPrefixRole,
    NominalSuffixRole,
    AnnotatedNominalSegmentation,
    BoundPredicateSuffix,
    BareStemJunction,
    DirectiveInNominalPhrase,
    FiniteVerbInDependentNounPhrase,
    ConnectiveInCountedPhrase,
    PredicateInNominalCoordination,
    NominalInsideNegativeConnective,
    NominalWithoutSpeculativeAuxiliaryHost,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CompetitionAssessment {
    Supported {
        head: Range<usize>,
    },
    Ambiguous {
        head: Range<usize>,
        rival: Range<usize>,
    },
    Unresolved,
    Violated(CompetitionViolation),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct CompetitionViolation {
    constraint: LocalConstraint,
    analysis: Range<usize>,
    evidence: Range<usize>,
}

impl CompetitionViolation {
    pub(super) fn is_negative_host_pos_violation(&self) -> bool {
        self.constraint == LocalConstraint::NegativeHostPartOfSpeech
    }

    pub(super) fn has_possible_daga_host(&self, haystack: &[u8]) -> bool {
        self.has_possible_host(haystack, |word| {
            word.strip_suffix("다가")
                .or_else(|| word.strip_suffix('다'))
                .is_some_and(|stem| !stem.is_empty())
        })
    }

    pub(super) fn has_possible_go_host(&self, haystack: &[u8]) -> bool {
        // The marker may be followed by a particle; presence only prevents a rejection.
        self.has_possible_host(haystack, |word| {
            word.chars().skip(1).any(|ch| matches!(ch, '고' | '구'))
        })
    }

    fn has_possible_host(&self, haystack: &[u8], is_possible: impl Fn(&str) -> bool) -> bool {
        context::normalized_token(haystack, self.evidence.clone()).is_none_or(|prefix| {
            prefix
                .split(|ch: char| !crate::boundary::is_token_character(ch))
                .any(is_possible)
        })
    }
}

pub(super) fn copula_attachment_violation(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
) -> Option<CompetitionViolation> {
    if matches!(
        branch.consumption,
        CandidateConsumption::PredicateContinuation {
            pos: PredicatePos::Copula,
            ..
        } | CandidateConsumption::StructuralPredicateEnding {
            pos: PredicatePos::Copula,
            ..
        }
    ) && let Some(evidence) =
        copula_attachment_boundary(haystack, candidate.anchor.start, candidate.consumed.end)
    {
        return Some(CompetitionViolation {
            constraint: LocalConstraint::CopulaAttachment,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    None
}

pub(super) fn ending_boundary_violation(
    haystack: &[u8],
    candidate: &mut ExecutedCandidate,
    branch: &CandidateProgram,
    particles: &ParticleVerifier,
) -> Option<CompetitionViolation> {
    let end = candidate.consumed.end;
    if is_boundary_after(haystack, end) {
        return None;
    }

    let (next_end, _) = next_character_with_end(haystack, end)?;
    let generated = branch
        .origins
        .iter()
        .filter_map(|origin| origin.rule_path.last());
    let executed = candidate.suffix_rules.last();
    let is_adnominal = |rule: &kfind_morph::RuleId| ADNOMINAL_RULE_IDS.contains(&rule.as_str());
    let adnominal_tail =
        if executed.map_or_else(|| generated.clone().any(is_adnominal), is_adnominal) {
            adnominal_particle_tail(haystack, &candidate.consumed, particles)
        } else {
            None
        };
    let rejects = |rule: &kfind_morph::RuleId| match rule.as_str() {
        "ending.hao-final-u" | "ending.connective-doe"
            if bounded_surrounding_token_span(
                haystack,
                candidate.consumed.clone(),
                MAX_CONSUMPTION_BYTES,
            )
            .ok()
            .and_then(|token| context::normalized_token(haystack, end..token.end))
            .is_some_and(|tail| {
                let core = context::normalized_token(haystack, candidate.verified.core.clone());
                let suffix = context::normalized_token(haystack, candidate.verified.core.end..end);
                if core.is_some() && core == suffix {
                    // Repeated stem and suffix permit a different start at the overlap.
                    return false;
                }
                matches!(
                    tail.as_ref(),
                    "지" | "고"
                        | "는"
                        | "니"
                        | "죠"
                        | "며"
                        | "므로"
                        | "면"
                        | "지만"
                        | "니까"
                        | "어"
                        | "어서"
                        | "었다"
                        | "다"
                )
            }) =>
        {
            Some((LocalConstraint::TerminalEndingBoundary, next_end))
        }
        "ending.prospective-final"
        | "ending.humble-wa"
        | "ending.archaic-honorific-sa"
        | "ending.interrogative-na"
        | "ending.connective-na" => Some((LocalConstraint::TerminalEndingBoundary, next_end)),
        _ if is_adnominal(rule) => {
            adnominal_tail.map(|end| (LocalConstraint::AdnominalParticleAttachment, end))
        }
        _ => None,
    };
    let (constraint, evidence_end) = if let Some(rule) = executed {
        rejects(rule)?
    } else {
        let first = generated.filter_map(rejects).next()?;
        if branch
            .origins
            .iter()
            .all(|origin| origin.rule_path.last().and_then(rejects).is_some())
        {
            first
        } else {
            candidate
                .verified
                .origins
                .retain(|origin| origin.rule_path.last().and_then(rejects).is_none());
            return None;
        }
    };
    Some(CompetitionViolation {
        constraint,
        analysis: candidate.consumed.clone(),
        evidence: end..evidence_end,
    })
}

fn adnominal_particle_tail(
    haystack: &[u8],
    consumed: &Range<usize>,
    particles: &ParticleVerifier,
) -> Option<usize> {
    let token =
        bounded_surrounding_token_span(haystack, consumed.clone(), MAX_CONSUMPTION_BYTES).ok()?;
    if consumed.end >= token.end {
        return None;
    }
    let host = context::normalized_token(haystack, consumed.clone())?;
    let suffix = context::normalized_token(haystack, consumed.end..token.end)?;
    particles.verify_exact(&host, &suffix)?;
    Some(token.end)
}

pub(super) struct NegativeHostRequirement<'a> {
    pub resolver: &'a ConstraintResolver,
    pub particles: &'a ParticleVerifier,
    pub pos: CoarsePos,
}

pub(super) fn negative_connective_violation(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    host_requirement: Option<NegativeHostRequirement<'_>>,
) -> Option<CompetitionViolation> {
    let start = candidate.consumed.start;
    let evidence = negative_context(haystack, start)?;
    let prefix = context::normalized_token(haystack, evidence.clone())?;
    if !contains_negative_marker(&prefix) {
        return prefix
            .chars()
            .any(crate::boundary::is_token_character)
            .then(|| CompetitionViolation {
                constraint: LocalConstraint::MissingNegativeConnective,
                analysis: candidate.consumed.clone(),
                evidence,
            });
    }
    let requirement = host_requirement?;
    if start != candidate.verified.token.start {
        return None;
    }
    let (host_start, host) = context::previous_word_on_line(haystack, start)?;
    let earlier = context::normalized_token(haystack, evidence.start..host_start)?;
    if earlier
        .split(|ch: char| !crate::boundary::is_token_character(ch))
        .any(|word| kfind_morph::has_possible_negative_connective_tail(word, requirement.particles))
        || requirement.resolver.separate_negative_host_pos(
            &host,
            requirement.particles,
            DEFAULT_LATTICE_NODE_LIMIT,
        )? == requirement.pos
    {
        return None;
    }
    Some(CompetitionViolation {
        constraint: LocalConstraint::NegativeHostPartOfSpeech,
        analysis: candidate.consumed.clone(),
        evidence,
    })
}

fn negative_context(haystack: &[u8], start: usize) -> Option<Range<usize>> {
    if !previous_character(haystack, start).is_some_and(char::is_whitespace) {
        return None;
    }
    let limit = start.saturating_sub(crate::DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes);
    let line_start = haystack
        .get(limit..start)?
        .iter()
        .rposition(|byte| matches!(byte, b'\r' | b'\n'))
        .map(|offset| limit + offset + 1)
        .or_else(|| (limit == 0).then_some(0))?;
    let line_prefix = std::str::from_utf8(haystack.get(line_start..start)?).ok()?;
    let sentence_start = line_prefix
        .rsplit_once(context::ends_adjacent_token_context)
        .filter(|(before, after)| {
            before.ends_with(
                |character| matches!(character, '\u{ac00}'..='\u{d7a3}' | '\u{1161}'..='\u{11ff}'),
            ) && after.starts_with(char::is_whitespace)
                && !after.contains([
                    ')', ']', '}', '）', '］', '｝', '〉', '》', '」', '』', '”', '’', '"', '\'',
                ])
        })
        .map_or(line_start, |(_, after)| start - after.len());
    Some(sentence_start..start)
}

fn contains_negative_marker(prefix: &str) -> bool {
    let mut previous = ' ';
    let mut space_before_previous = true;
    for character in prefix.chars() {
        let starts_after_space = previous.is_whitespace();
        if kfind_morph::is_negative_connective_marker(character)
            && !starts_after_space
            && !opens_group(previous)
            && !(space_before_previous && matches!(previous, '\'' | '"'))
        {
            return true;
        }
        space_before_previous = starts_after_space;
        previous = character;
    }
    false
}

pub(super) fn assess(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    atom: &AtomPlan,
    resolver: &ConstraintResolver,
    particles: &ParticleVerifier,
) -> CompetitionAssessment {
    let end = candidate.consumed.end;
    let ends_token = is_boundary_after(haystack, end);
    let has_separate_ending = candidate.verified.core.end < end;
    let core = &candidate.verified.core;
    if !ends_token
        && candidate.uses_ending(branch, |r| r.as_str() == "ending.future-adnominal")
        && is_boundary_before(haystack, candidate.consumed.start)
        && let Ok(token) = bounded_surrounding_token_span(
            haystack,
            candidate.consumed.clone(),
            MAX_CONSUMPTION_BYTES,
        )
        && let Some(evidence) = modifier::dependent_noun_phrase(haystack, &token, resolver)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::FiniteVerbInDependentNounPhrase,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    if !ends_token
        && candidate.uses_ending(branch, |r| r.as_str() == "ending.retrospective-adnominal")
        && let Ok(token) = bounded_surrounding_token_span(
            haystack,
            candidate.consumed.clone(),
            MAX_CONSUMPTION_BYTES,
        )
        && let Some(word) = context::normalized_token(haystack, token.clone())
        && let Some(head) = context::normalized_token(haystack, token.start..end)
        && let Some(host) = head.strip_suffix('던')
        && let Some(tail) = word.strip_prefix(host)
        && resolver.has_exact_action_predicate_surface(&format!("{head}지"))
        && resolver.has_attested_predicate_ending_path(tail)
        && resolver.has_attested_predicate_ending_path(&word)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::TerminalEndingBoundary,
            analysis: candidate.consumed.clone(),
            evidence: token,
        });
    }
    // 표준국어대사전 420996·103187. 목적·의도 어미는 붙여 쓰는 모음 연결형이 아니다.
    if !ends_token
        && candidate.uses_ending(branch, |rule| {
            matches!(
                rule.as_str(),
                "ending.purpose-reo" | "ending.intentive-ryeo"
            )
        })
        && let Ok(token) = bounded_surrounding_token_span(
            haystack,
            candidate.consumed.clone(),
            MAX_CONSUMPTION_BYTES,
        )
        && let Some(host) = context::normalized_token(haystack, candidate.consumed.clone())
        && let Some(tail) = context::normalized_token(haystack, end..token.end)
        && (tail == "서"
            || (particles.verify_exact(&host, &tail).is_none()
                && (resolver.has_vowel_auxiliary_inflection(&tail, PredicatePos::Verb)
                    || resolver.has_compound_link(&host, &format!("{host}{tail}")))))
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::UnlicensedFusedConnective,
            analysis: candidate.consumed.clone(),
            evidence: end..token.end,
        });
    }
    if has_separate_ending
        && core.start == candidate.consumed.start
        && (candidate.uses_ending(branch, |rule| rule.as_str() == "ending.connective-ji")
            || (matches!(
                branch.consumption,
                CandidateConsumption::StructuralPredicateEnding { .. }
            ) && matches!(haystack.get(core.end..end), Some(bytes) if bytes == "지".as_bytes() || bytes == "지".as_bytes())))
        && is_boundary_before(haystack, core.start)
        && let Some(evidence) = modifier::counted_phrase(haystack, &candidate.consumed, resolver)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::ConnectiveInCountedPhrase,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    if ends_token
        && (has_separate_ending || candidate.uses_ending(branch, |r| r.as_str() == "ending.aoeo"))
        && core.start == candidate.consumed.start
        && is_boundary_before(haystack, core.start)
        && matches!(
            branch.consumption,
            CandidateConsumption::PredicateContinuation {
                pos: PredicatePos::Verb,
                ..
            } | CandidateConsumption::StructuralPredicateEnding {
                pos: PredicatePos::Verb,
                ..
            }
        )
        && candidate.uses_ending(branch, |rule| {
            matches!(
                rule.as_str(),
                "ending.polite-declarative"
                    | "ending.aoeo"
                    | "ending.formal-interrogative"
                    | "ending.connective-ni"
                    | "ending.final-ne"
                    | "ending.polite-yo"
                    | "structural.ending-path"
            )
        })
        && let Some(evidence) =
            modifier::dependent_noun_phrase(haystack, &candidate.consumed, resolver)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::FiniteVerbInDependentNounPhrase,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    if core.start == candidate.consumed.start
        && !ends_token
        && let Some(evidence) = junction::truncated(haystack, candidate, branch, resolver)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::DerivationalSuffixBoundary,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    if core.start == candidate.consumed.start
        && ends_token
        && !is_boundary_before(haystack, core.start)
        && let Some(evidence) = junction::attached_particle(haystack, candidate, branch, resolver)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::BoundCaseParticleBoundary,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    if ends_token
        && has_separate_ending
        && core.start == candidate.consumed.start
        && haystack
            .get(core.end..end)
            .is_some_and(|tail| tail.ends_with("람".as_bytes()) || tail.ends_with("ᆷ".as_bytes()))
        && candidate.uses_ending(branch, |rule| {
            matches!(
                rule.as_str(),
                "ending.directive-ram" | "structural.ending-path"
            )
        })
        && is_boundary_before(haystack, core.start)
        && let Some(ending) = context::normalized_token(haystack, core.end..end)
        && matches!(ending.as_ref(), "람" | "으람" | "시람" | "으시람")
        && let Some(word) = context::normalized_token(haystack, candidate.consumed.clone())
        && resolver.has_exact_nominal_surface(&word)
        && let Some((start, modifier)) = context::previous_word_on_line(haystack, core.start)
        && (resolver.ends_in_predicate_adnominal(&modifier)
            || resolver.has_derived_predicate_adnominal_surface(&modifier))
        && !modifier.strip_suffix(['은', '는']).is_some_and(|host| {
            resolver.has_exact_pronoun_surface(host) && resolver.has_topic_marked_nominal(&modifier)
        })
        && let Some(argument) =
            modifier::directive_modifier_start(haystack, start, &modifier, resolver)
        && std::str::from_utf8(&haystack[argument..core.start])
            .is_ok_and(|phrase| !phrase.contains(kfind_morph::is_syntax_line_break))
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::DirectiveInNominalPhrase,
            analysis: candidate.consumed.clone(),
            evidence: argument..core.start,
        });
    }
    if !ends_token
        && core.start == candidate.consumed.start
        && !is_boundary_before(haystack, core.start)
        && let Some(violation) =
            internal_connective_derivation_violation(haystack, candidate, branch, resolver)
    {
        return CompetitionAssessment::Violated(violation);
    }
    if !ends_token
        && candidate.consumed.start == candidate.verified.core.start
        && is_boundary_before(haystack, candidate.consumed.start)
        && let CandidateConsumption::PredicateContinuation {
            source_positions, ..
        } = branch.consumption
    {
        let requires_word_boundary = |rule: &kfind_morph::RuleId| {
            matches!(
                rule.as_str(),
                "ending.connective-ji"
                    | "ending.connective-go"
                    | "ending.conditional"
                    | "ending.nominalizer-gi"
                    | "ending.future-adnominal"
            )
        };
        if candidate.uses_ending(branch, requires_word_boundary)
            && let Ok(token) = bounded_surrounding_token_span(
                haystack,
                candidate.consumed.clone(),
                MAX_CONSUMPTION_BYTES,
            )
            && let [Some(core), Some(inflection), Some(word)] = [
                candidate.verified.core.clone(),
                candidate.consumed.clone(),
                token.clone(),
            ]
            .map(|span| context::normalized_token(haystack, span))
            && resolver.has_nominal_attachment_after_connective(
                &word,
                core.len(),
                inflection.len(),
                source_positions,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::DerivationalSuffixBoundary,
                analysis: candidate.consumed.clone(),
                evidence: end..token.end,
            });
        }
    }
    if let CandidateConsumption::PredicateContinuation {
        source_positions, ..
    }
    | CandidateConsumption::StructuralPredicateEnding {
        source_positions, ..
    } = branch.consumption
        && candidate.consumed.start == candidate.verified.core.start
        && !is_boundary_before(haystack, candidate.verified.core.start)
        && (has_separate_ending
            || candidate.uses_ending(branch, |r| {
                matches!(
                    r.as_str(),
                    "ending.future-adnominal" | "ending.past-adnominal"
                )
            })
            || has_lemma(branch, atom, "치다")
            || has_lemma(branch, atom, "추다")
            || has_lemma(branch, atom, "켜다")
            || has_lemma(branch, atom, "푸다")
            || has_lemma(branch, atom, "되다")
            || has_lemma(branch, atom, "내다")
            || has_lemma(branch, atom, "기다")
            || has_lemma(branch, atom, "드리다"))
        && let Ok(token) = bounded_surrounding_token_span(
            haystack,
            candidate.consumed.clone(),
            MAX_CONSUMPTION_BYTES,
        )
        && let Some(prefix) =
            context::normalized_token(haystack, token.start..candidate.verified.core.start)
        && let Some(stem) =
            context::normalized_token(haystack, token.start..candidate.verified.core.end)
        && let Some(word) = context::normalized_token(haystack, token.clone())
    {
        let core = prefix.len()..stem.len();
        // 체언의 끝음절과 지정사의 이-가 동사의 어간처럼 겹쳐도
        // 그 앞에는 별도 동사를 이을 연결형이 필요하다.
        let nominal = stem.strip_suffix(['이', '입']);
        if ends_token
            && ((nominal.is_some_and(|noun| {
                noun.len() > core.start
                    && matches!(&word[noun.len()..], "입니다" | "이라는")
                    && (resolver.has_exact_common_noun_surface(noun)
                        || resolver.has_compound_noun_surface(noun))
                    && !resolver.has_exact_action_predicate_surface(&format!("{noun}이"))
            }) && candidate.uses_ending(branch, |r| {
                matches!(
                    r.as_str(),
                    "ending.polite-declarative" | "ending.directive-quotative"
                )
            })) || (&word[core.start..] == "들이나"
                && resolver.has_source_nominal_suffix("들")
                && (resolver.has_compound_noun_surface(&prefix)
                    || resolver.has_exact_common_noun_surface(&prefix))
                && particles.verify_exact("들", "이나").is_some()))
            && !resolver.has_vowel_connective_host(&prefix)
            && !resolver.has_declared_compound_predicate_component(
                &word,
                core.clone(),
                source_positions,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::CopulaAttachment,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if word[core.start..].starts_with("아옵")
            && (candidate
                .suffix_rules
                .iter()
                .any(|r| r.as_str() == "ending.archaic-humble")
                || (!branch.origins.is_empty()
                    && branch.origins.iter().all(|o| {
                        o.rule_path
                            .iter()
                            .any(|r| r.as_str() == "ending.archaic-humble")
                    })))
            && prefix
                .ends_with(|c| kfind_morph::decompose_syllable(c).is_some_and(|s| s.jongseong != 0))
            && resolver.has_exact_action_predicate_surface(&prefix)
            && resolver.has_complete_connective_path(&stem)
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BareStemJunction,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if word.get(core.start..) == Some("짜리")
            && candidate.uses_ending(branch, |r| r.as_str() == "ending.prospective-final")
            && (resolver.has_complete_attached_counted_unit(&prefix)
                || context::previous_word_on_line(haystack, token.start)
                    .is_some_and(|(_, count)| resolver.has_counted_unit_frame(&count, &prefix)))
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::NominalSuffixRole,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if !branch.origins.is_empty()
            && branch.origins.iter().all(|origin| {
                let lemma = &atom.analyses[usize::from(origin.analysis_index)].lemma;
                resolver.splits_internal_stem(
                    &word,
                    core.clone(),
                    lemma,
                    source_positions,
                    DEFAULT_LATTICE_NODE_LIMIT,
                )
            })
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BareStemJunction,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        let nominalizer = |r: &kfind_morph::RuleId| {
            matches!(r.as_str(), "ending.nominalizer" | "ending.nominalizer-gi")
        };
        if (candidate.suffix_rules.iter().any(nominalizer)
            || (!branch.origins.is_empty()
                && branch
                    .origins
                    .iter()
                    .all(|o| o.rule_path.iter().any(nominalizer))))
            && resolver.overlaps_nominal_derivation(&word, core.clone())
            && !resolver.has_declared_compound_predicate_component(
                &word,
                core.clone(),
                source_positions,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::NominalSuffixRole,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        // 표준국어대사전 433514·61405. 보-아 → 봐. 보- 자체에는
        // 모음 연결형에 붙는 완료 보조 동사를 이을 수 없다.
        if (has_lemma(branch, atom, "내다") || has_lemma(branch, atom, "내걸다"))
            && let Some((i, last)) = prefix.char_indices().next_back()
            && kfind_morph::decompose_syllable(last).is_some_and(|s| {
                s.jungseong == kfind_morph::hangul::JUNG_O
                    && s.jongseong == kfind_morph::hangul::JONG_NONE
            })
            && resolver.has_exact_action_predicate_surface(&format!("{prefix}내"))
            && resolver.has_exact_action_predicate_surface(&prefix[i..])
            && !resolver.has_declared_compound_predicate_component(
                &word,
                core.clone(),
                source_positions,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BareStemJunction,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if !branch.origins.is_empty()
            && branch.origins.iter().all(|origin| {
                let lemma = &atom.analyses[usize::from(origin.analysis_index)].lemma;
                resolver.overlaps_attached_vowel_auxiliary(&prefix, &word[prefix.len()..], lemma)
            })
            && !resolver.has_declared_compound_predicate_component(
                &word,
                core.clone(),
                source_positions,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::UnlicensedFusedConnective,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        const COLLECTIVES: &[&str] = include!("../../../../../data/rules/stdict-collective-jin.rs");
        if ends_token
            && ((word.get(core.clone()) == Some("진")
                && candidate.uses_ending(branch, |r| r.as_str() == "ending.past-adnominal")
                && COLLECTIVES.contains(&word.as_ref())
                && resolver.has_exact_common_noun_surface(&prefix))
                || (has_separate_ending
                    && matches!(word.get(core.end..), Some("어" | "아"))
                    && resolver.has_exact_adverb_surface(&word)
                    && prefix.ends_with(|c| {
                        kfind_morph::decompose_syllable(c).is_some_and(|s| s.jongseong != 0)
                    })
                    && resolver.has_exact_non_copula_predicate_surface(&prefix)
                    && !resolver.has_exact_non_copula_predicate_surface(&stem)))
            && !resolver.has_vowel_connective_host(&prefix)
            && !resolver.has_declared_compound_predicate_component(
                &word,
                core.clone(),
                source_positions,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BareStemJunction,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if has_separate_ending
            && ends_token
            && candidate.uses_ending(branch, |rule| rule.as_str() == "ending.present-adnominal")
            && let Some((start, count)) = context::previous_word_on_line(haystack, token.start)
            && std::str::from_utf8(&haystack[start..token.start])
                .is_ok_and(|part| !part.contains(kfind_morph::is_syntax_line_break))
            && resolver.splits_counted_suffix(
                &count,
                &word,
                core.clone(),
                source_positions,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::NominalSuffixRole,
                analysis: candidate.consumed.clone(),
                evidence: start..end,
            });
        }
        if !has_separate_ending
            && ends_token
            && candidate.uses_ending(branch, |rule| rule.as_str() == "ending.past-adnominal")
            && resolver.splits_prefixed_noun(
                &word,
                core.clone(),
                source_positions,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::NominalPrefixRole,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if ends_token
            && candidate.uses_ending(branch, |rule| {
                matches!(rule.as_str(), "ending.aoeo" | "structural.ending-path")
            })
            && matches!(word.get(core.end..), Some("어" | "아"))
            && resolver.splits_nominal_base_before_suffix(
                &word,
                core.clone(),
                source_positions,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::DerivationalSuffixBoundary,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if source_positions.iter().any(|pos| pos == PredicatePos::Verb)
            && ((has_separate_ending
                && resolver.crosses_bound_stem(
                    &word,
                    core.clone(),
                    source_positions,
                    DEFAULT_LATTICE_NODE_LIMIT,
                ))
                || (has_lemma(branch, atom, "기다")
                    && resolver.crosses_inflected_voice_suffix(
                        &word,
                        core.clone(),
                        "기",
                        source_positions,
                        DEFAULT_LATTICE_NODE_LIMIT,
                    )))
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BareStemJunction,
                analysis: candidate.consumed.clone(),
                evidence: token.start..candidate.verified.core.end,
            });
        }
        if has_separate_ending
            && ends_token
            && resolver.predicate_follows_present_declarative(&word, core.clone(), source_positions)
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::AfterClosedPredicate,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if ends_token
            && resolver.predicate_starts_inside_case_particle(
                &word,
                core.clone(),
                source_positions,
                particles,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BoundCaseParticleBoundary,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if has_lemma(branch, atom, "드리다")
            && resolver.conflicts_with_attached_deurida(&word, core.clone(), source_positions)
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BoundPredicateSuffix,
                analysis: candidate.verified.core.clone(),
                evidence: token,
            });
        }
        if has_lemma(branch, atom, "되다")
            && resolver.has_conflicting_doeda_suffix(&word, core.clone())
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::BoundPredicateSuffix,
                analysis: candidate.verified.core.clone(),
                evidence: token,
            });
        }
        if has_separate_ending
            && ends_token
            && source_positions == kfind_morph::PredicatePosSet::one(PredicatePos::Adjective)
            && !branch.origins.is_empty()
            && branch.origins.iter().all(|origin| {
                atom.analyses[usize::from(origin.analysis_index)]
                    .lemma
                    .as_ref()
                    == "있다"
            })
            && resolver.attached_result_state_conflicts_with_adjective(&word, core.clone())
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::AttachedResultStatePartOfSpeech,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if has_separate_ending
            && ends_token
            && resolver.conflicts_with_declared_nominal_predicate_tail(
                &word,
                core.clone(),
                source_positions,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::DeclaredCompoundPredicatePos,
                analysis: candidate.consumed.clone(),
                evidence: token.start..candidate.verified.core.end,
            });
        }
        if has_separate_ending
            && ends_token
            && resolver.predicate_crosses_unfusible_connective(
                &word,
                core,
                source_positions,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        {
            return CompetitionAssessment::Violated(CompetitionViolation {
                constraint: LocalConstraint::UnlicensedFusedConnective,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
    }
    if ends_token
        && is_boundary_before(haystack, candidate.consumed.start)
        && candidate.uses_ending(branch, |rule| {
            ADNOMINAL_RULE_IDS.contains(&rule.as_str())
                || rule.as_str() == "ending.archaic-honorific-sa"
        })
        && let Some(evidence) =
            modifier::nominal_coordination(haystack, &candidate.consumed, resolver, particles)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::PredicateInNominalCoordination,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    nominal::assess_nominal_annotation(haystack, candidate, branch, resolver)
        .or_else(|| {
            nominal::assess_negative_connective(haystack, candidate, branch, resolver, particles)
        })
        .or_else(|| nominal::assess_nominal_boundary(haystack, candidate, branch, resolver))
        .or_else(|| {
            modifier::directive_after_stranded_adnominal(haystack, candidate, branch, resolver)
                .map(CompetitionAssessment::Violated)
        })
        .unwrap_or_else(|| modifier::observe_nominal_head(haystack, candidate, branch, resolver))
}

fn internal_connective_derivation_violation(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    resolver: &ConstraintResolver,
) -> Option<CompetitionViolation> {
    let (CandidateConsumption::PredicateContinuation {
        source_positions, ..
    }
    | CandidateConsumption::StructuralPredicateEnding {
        source_positions, ..
    }) = branch.consumption
    else {
        return None;
    };
    let core = &candidate.verified.core;
    let doe = candidate.uses_ending(branch, |rule| rule.as_str() == "ending.connective-doe");
    if !doe
        && !candidate.uses_ending(branch, |rule| {
            matches!(
                rule.as_str(),
                "ending.connective-go" | "ending.connective-ji"
            )
        })
    {
        return None;
    }
    let token =
        bounded_surrounding_token_span(haystack, candidate.consumed.clone(), MAX_CONSUMPTION_BYTES)
            .ok()?;
    let [prefix, stem, consumed, word] = [
        token.start..core.start,
        token.start..core.end,
        token.start..candidate.consumed.end,
        token.clone(),
    ]
    .map(|span| context::normalized_token(haystack, span));
    let core = prefix?.len()..stem?.len();
    let end = consumed?.len();
    let word = word?;
    let splits = if doe {
        resolver.connective_splits_doeda_suffix(&word, core, end, source_positions)
    } else {
        let host = word.get(..core.start)?;
        resolver.has_exact_common_noun_surface(host)
            && resolver.has_nominal_attachment_after_connective(
                word.get(core.start..)?,
                core.len(),
                end.checked_sub(core.start)?,
                source_positions,
            )
            && !resolver.has_vowel_connective_host(host)
            && !resolver.has_declared_compound_predicate_component(&word, core, source_positions)
    };
    splits.then(|| CompetitionViolation {
        constraint: LocalConstraint::DerivationalSuffixBoundary,
        analysis: candidate.consumed.clone(),
        evidence: token,
    })
}

fn opens_group(character: char) -> bool {
    matches!(
        get_general_category(character),
        GeneralCategory::OpenPunctuation | GeneralCategory::InitialPunctuation
    )
}

fn copula_attachment_boundary(haystack: &[u8], start: usize, end: usize) -> Option<Range<usize>> {
    if start == 0 {
        return Some(0..0);
    }
    let previous = previous_character(haystack, start)?;
    let previous_start = start - previous.len_utf8();
    (previous.is_whitespace()
        || opens_group(previous)
        || (matches!(previous, '\'' | '"')
            && (previous_start == 0
                || (previous_start <= crate::DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes
                    && previous_character(haystack, previous_start)
                        .is_some_and(char::is_whitespace)
                    && next_character_with_end(haystack, end)
                        .is_some_and(|(_, next)| next == previous)
                    && !haystack[..previous_start]
                        .iter()
                        .any(|&byte| char::from(byte) == previous)))))
    .then_some(previous_start..start)
}

fn has_lemma(branch: &CandidateProgram, atom: &AtomPlan, lemma: &str) -> bool {
    !branch.origins.is_empty()
        && branch.origins.iter().all(|origin| {
            atom.analyses[usize::from(origin.analysis_index)]
                .lemma
                .as_ref()
                == lemma
        })
}

#[cfg(test)]
mod tests {
    use kfind_morph::{ParticleVerifier, RuleId};
    use kfind_query::{BoundaryProof, CandidateDecision, CoreMapping, Origin, VerifiedSpan};

    use super::{
        CandidateConsumption, CandidateProgram, CompetitionViolation, ExecutedCandidate,
        LocalConstraint, copula_attachment_boundary, ending_boundary_violation,
    };

    #[test]
    fn terminal_boundary_checks_only_the_consumed_analysis() {
        let particles = ParticleVerifier::default();
        let mut branch = CandidateProgram {
            anchor: Box::from("하".as_bytes()),
            core_mapping: CoreMapping::WholeAnchor,
            consumption: CandidateConsumption::Anchor,
            origins: vec![Origin {
                analysis_index: 0,
                rule_path: vec![RuleId::from("ending.connective-na")],
            }],
            decision: CandidateDecision::Boundary(BoundaryProof {
                require_left: true,
                require_right: false,
                one_scalar_anchor: true,
            }),
        };
        let mut candidate = ExecutedCandidate {
            anchor: 0..3,
            consumed: 0..6,
            suffix_rules: vec![RuleId::from("ending.interrogative-na")],
            verified: VerifiedSpan {
                core: 0..3,
                token: 0..6,
                origins: Vec::new(),
            },
        };
        let expected = Some(CompetitionViolation {
            constraint: LocalConstraint::TerminalEndingBoundary,
            analysis: 0..6,
            evidence: 6..9,
        });
        assert_eq!(
            ending_boundary_violation("하나요?".as_bytes(), &mut candidate, &branch, &particles),
            expected
        );
        assert!(
            ending_boundary_violation("하나?".as_bytes(), &mut candidate, &branch, &particles)
                .is_none()
        );

        candidate.consumed.end = 9;
        assert!(
            ending_boundary_violation("하나요?".as_bytes(), &mut candidate, &branch, &particles)
                .is_none()
        );

        candidate.consumed.end = 6;
        candidate.suffix_rules.clear();
        assert_eq!(
            ending_boundary_violation("하나만".as_bytes(), &mut candidate, &branch, &particles),
            expected
        );
        branch.origins.push(Origin {
            analysis_index: 1,
            rule_path: Vec::new(),
        });
        candidate.verified.origins.clone_from(&branch.origins);
        assert!(
            ending_boundary_violation("하나만".as_bytes(), &mut candidate, &branch, &particles)
                .is_none()
        );
        assert_eq!(candidate.verified.origins, branch.origins[1..]);

        branch.origins[1]
            .rule_path
            .push(RuleId::from("ending.future-adnominal"));
        let check =
            ending_boundary_violation("하나만".as_bytes(), &mut candidate, &branch, &particles);
        assert_eq!(check, expected);
    }

    #[test]
    fn prospective_final_checks_executed_and_generated_endings() {
        let particles = ParticleVerifier::default();
        for (token, stem, ending) in [
            ("오리구이", "오", "오리"),
            ("살리라고", "살", "살리라"),
            ("먹으리라면", "먹", "먹으리라"),
        ] {
            let rule = RuleId::from("ending.prospective-final");
            let mut branch = CandidateProgram {
                anchor: Box::from(ending.as_bytes()),
                core_mapping: CoreMapping::WholeAnchor,
                consumption: CandidateConsumption::Anchor,
                origins: vec![Origin {
                    analysis_index: 0,
                    rule_path: vec![rule.clone()],
                }],
                decision: CandidateDecision::Boundary(BoundaryProof {
                    require_left: true,
                    require_right: false,
                    one_scalar_anchor: false,
                }),
            };
            let mut candidate = ExecutedCandidate {
                anchor: 0..ending.len(),
                consumed: 0..ending.len(),
                suffix_rules: vec![rule],
                verified: VerifiedSpan {
                    core: 0..stem.len(),
                    token: 0..ending.len(),
                    origins: Vec::new(),
                },
            };
            let expected = Some(CompetitionViolation {
                constraint: LocalConstraint::TerminalEndingBoundary,
                analysis: 0..ending.len(),
                evidence: ending.len()
                    ..ending.len() + token[ending.len()..].chars().next().unwrap().len_utf8(),
            });
            assert_eq!(
                ending_boundary_violation(token.as_bytes(), &mut candidate, &branch, &particles),
                expected
            );

            candidate.suffix_rules.clear();
            assert_eq!(
                ending_boundary_violation(token.as_bytes(), &mut candidate, &branch, &particles),
                expected
            );
            assert!(
                ending_boundary_violation(ending.as_bytes(), &mut candidate, &branch, &particles)
                    .is_none()
            );

            branch.origins.push(Origin {
                analysis_index: 1,
                rule_path: vec![RuleId::from("ending.prospective-quotative")],
            });
            candidate.verified.origins.clone_from(&branch.origins);
            assert!(
                ending_boundary_violation(token.as_bytes(), &mut candidate, &branch, &particles)
                    .is_none()
            );
            assert_eq!(candidate.verified.origins, branch.origins[1..]);
        }
    }

    #[test]
    fn copula_attachment_requires_a_validated_left_boundary() {
        for (prefix, evidence) in [
            ("", Some(0..0)),
            ("학생 ", Some(6..7)),
            ("그는 ‘", Some(7..10)),
            ("\"", Some(0..1)),
            ("그는 \"", Some(7..8)),
            ("학생", None),
            ("‘학생’", None),
            ("\"학생\"", None),
            ("\"학생 \"", None),
        ] {
            let text = format!("{prefix}이건\"");
            assert_eq!(
                copula_attachment_boundary(
                    text.as_bytes(),
                    prefix.len(),
                    prefix.len() + "이건".len()
                ),
                evidence,
                "{text}"
            );
        }
        assert_eq!(copula_attachment_boundary(&[0xff, b'a'], 1, 2), None);
    }
}
