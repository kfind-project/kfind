use std::ops::Range;

use kfind_morph::{
    ConstraintResolver, DEFAULT_LATTICE_NODE_LIMIT, ParticleVerifier, PredicatePos, has_final,
    has_rieul_final, is_syntax_line_break,
};
use kfind_query::{CandidateConsumption, CandidateProgram};

use crate::boundary::{is_boundary_after, is_boundary_before, next_character_with_end};

use super::super::punctuated_particle::enclosing_direct_quote;
use super::{
    ADNOMINAL_RULE_IDS, CompetitionAssessment, CompetitionViolation, ExecutedCandidate,
    LocalConstraint, context,
};

pub(super) fn counted_phrase(
    haystack: &[u8],
    span: &Range<usize>,
    resolver: &ConstraintResolver,
) -> Option<Range<usize>> {
    let unit = context::normalized_token(haystack, span.clone())?;
    let (start, count) = context::previous_word_on_line(haystack, span.start)?;
    if !resolver.has_standalone_counted_unit(&count, &unit)
        || !resolver.has_whole_determiner(&count)
    {
        return None;
    }
    let end = if !is_boundary_after(haystack, span.end) {
        let whole = super::bounded_surrounding_token_span(
            haystack,
            span.clone(),
            super::MAX_CONSUMPTION_BYTES,
        )
        .ok()?;
        let tail = context::normalized_token(haystack, span.end..whole.end)?;
        if !tail.starts_with(['이', '였', '여'])
            || !kfind_morph::verify_copula_surface_after_nominal(unit.chars().next_back()?, &tail)
        {
            return None;
        }
        whole.end
    } else {
        let (end, word) = context::next_word_on_line(haystack, span.end)?;
        if super::super::super::candidate_execution::has_negative_auxiliary(
            &word,
            PredicatePos::Verb,
            Some(resolver),
        ) {
            return None;
        }
        if !resolver.has_exact_non_copula_predicate_surface(&word)
            && resolver.has_nominal_with_optional_particles(&word)
        {
            end
        } else if resolver.has_adjective_adnominal_surface(&word)
            || resolver.has_derived_predicate_adnominal_surface(&word)
        {
            let (last, head) = context::next_word_on_line(haystack, end)?;
            if !resolver.has_nominal_with_optional_particles(&head)
                || resolver.has_exact_non_copula_predicate_surface(&head)
            {
                return None;
            }
            last
        } else {
            return None;
        }
    };
    if std::str::from_utf8(&haystack[start..end])
        .ok()?
        .contains(is_syntax_line_break)
    {
        return None;
    }
    Some(start..end)
}

pub(super) fn directive_modifier_start(
    haystack: &[u8],
    start: usize,
    modifier: &str,
    resolver: &ConstraintResolver,
) -> Option<usize> {
    if resolver.requires_adnominal_head(modifier) {
        return Some(start);
    }
    let (argument, host) = context::previous_word_on_line(haystack, start)?;
    (resolver.has_object_marked_nominal(&host)
        || (resolver.has_subject_marked_nominal(&host)
            && !resolver.has_nominal_with_optional_particles(modifier))
        || resolver.has_adnominal_auxiliary_pair(&host, modifier))
    .then_some(argument)
}

pub(super) fn dependent_noun_phrase(
    haystack: &[u8],
    span: &Range<usize>,
    resolver: &ConstraintResolver,
) -> Option<Range<usize>> {
    let word = context::normalized_token(haystack, span.clone())?;
    let omitted = word.char_indices().skip(1).any(|(i, _)| {
        let (head, tail) = word.split_at(i);
        let ending = tail.strip_suffix('요').unwrap_or(tail);
        matches!(ending, "니까" | "네")
            && resolver.has_exact_dependent_noun_surface(head)
            && head
                .chars()
                .next_back()
                .is_some_and(|last| kfind_morph::verify_copula_surface_after_nominal(last, ending))
    });
    // 채(321463)는 관형절을 받는 의존 명사이며 지정사가 없어도 된다.
    if word != "채" && !omitted && !resolver.has_exact_dependent_copula_ending_path(&word) {
        return None;
    }
    let (start, modifier) = context::previous_word_on_line(haystack, span.start)?;
    let quoted = modifier.ends_with("다는") && resolver.ends_in_predicate_adnominal(&modifier);
    // 인용·접속의 -고는 보조 용언 뒤에도 다음 서술어로 이어진다.
    if modifier.ends_with('고') && resolver.has_complete_connective_path(&modifier) {
        return None;
    }
    let retrospective =
        modifier.ends_with('던') && resolver.has_derived_predicate_adnominal_surface(&modifier);
    if (resolver.requires_adnominal_head(&modifier)
        || (omitted
            && (quoted || retrospective)
            && !resolver.has_nominal_with_optional_particles(&modifier)))
        && !std::str::from_utf8(&haystack[start..span.start])
            .ok()?
            .contains(is_syntax_line_break)
    {
        return Some(start..span.end);
    }
    let (argument, host) = context::previous_word_on_line(haystack, start)?;
    let phrase = std::str::from_utf8(&haystack[argument..span.start]).ok()?;
    if phrase.contains(is_syntax_line_break) {
        return None;
    }
    let action = omitted && modifier == "한" && resolver.has_object_marked_nominal(&host);
    let argument_clause = (resolver.has_object_marked_nominal(&host)
        || resolver.has_subject_marked_nominal(&host))
        && !resolver.has_nominal_with_optional_particles(&modifier)
        && !resolver.has_complete_connective_path(&modifier)
        && (resolver.ends_in_predicate_adnominal(&modifier)
            || resolver.has_derived_predicate_adnominal_surface(&modifier));
    let negative = word == "채"
        && modifier == "못한"
        && host
            .strip_suffix('도')
            .is_some_and(|noun| resolver.has_exact_common_noun_surface(noun));
    (negative
        || action
        || argument_clause
        || resolver.has_adnominal_auxiliary_pair(&host, &modifier))
    .then_some(argument..span.end)
}

#[inline(never)]
pub(super) fn directive_after_stranded_adnominal(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    resolver: &ConstraintResolver,
) -> Option<CompetitionViolation> {
    let span = &candidate.consumed;
    if candidate.verified.token != *span {
        return None;
    }
    match branch.consumption {
        CandidateConsumption::PredicateContinuation { pos, .. }
        | CandidateConsumption::StructuralPredicateEnding { pos, .. }
            if pos != PredicatePos::Copula => {}
        _ => return None,
    }
    let quote_rule = |rule: &kfind_morph::RuleId| rule.as_str() == "ending.directive-quotative";
    let suffix = context::normalized_token(haystack, candidate.verified.core.end..span.end)?;
    let overt_eu = suffix == "으라고";
    if !(overt_eu || suffix == "라고") {
        return None;
    }
    if !candidate.uses_ending(branch, quote_rule) {
        if !matches!(
            branch.consumption,
            CandidateConsumption::StructuralPredicateEnding { .. }
        ) {
            return None;
        }
        // A dictionary ending path records a generic EC. Check the directive allomorph
        // against the verified stem, using the same attachment as the generated ending.
        let stem = context::normalized_token(haystack, candidate.verified.core.clone())?;
        let last = stem.chars().next_back()?;
        if overt_eu != (has_final(last) && !has_rieul_final(last)) {
            return None;
        }
    }
    let (start, previous) = context::previous_word_on_line(haystack, span.start)?;
    if !previous.ends_with('을')
        || std::str::from_utf8(&haystack[start..span.start])
            .ok()?
            .contains(is_syntax_line_break)
    {
        return None;
    }
    if !resolver.has_required_separate_adnominal_ending(&previous, DEFAULT_LATTICE_NODE_LIMIT) {
        return None;
    }
    let evidence = report_clause_extent(haystack, start, span.end, resolver)?;
    Some(CompetitionViolation {
        constraint: LocalConstraint::AdnominalClauseAttachment,
        analysis: span.clone(),
        evidence,
    })
}

fn report_clause_extent(
    haystack: &[u8],
    start: usize,
    mut previous_end: usize,
    resolver: &ConstraintResolver,
) -> Option<Range<usize>> {
    loop {
        let (end, word) = context::next_word_on_line(haystack, previous_end)?;
        if end - start > crate::DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes
            || std::str::from_utf8(&haystack[previous_end..end])
                .ok()?
                .contains(is_syntax_line_break)
        {
            return None;
        }
        let clause = start..end;
        let closed = match next_character_with_end(haystack, end) {
            None if end == haystack.len() => Some(clause),
            Some((_, '.' | '?' | '!' | '。' | '？' | '！')) => Some(clause),
            Some((close_end, close)) => enclosing_direct_quote(haystack, clause, close_end, close),
            None => None,
        };
        if let Some(closed) = closed {
            return resolver
                .has_final_predicate_without_nominal_head(&word)
                .then_some(closed);
        }
        if !resolver.is_adverb_without_nominal_or_clause_path(&word) {
            return None;
        }
        previous_end = end;
    }
}

// 표준국어대사전 129953. 오른쪽 체언에 붙은 조사를 공유하는 병렬 명사구.
pub(super) fn nominal_coordination(
    haystack: &[u8],
    span: &Range<usize>,
    resolver: &ConstraintResolver,
    particles: &kfind_morph::ParticleVerifier,
) -> Option<Range<usize>> {
    let (middle, conjunction) = context::next_word_on_line(haystack, span.end)?;
    if conjunction != "및" {
        return None;
    }
    let (end, right) = context::next_word_on_line(haystack, middle)?;
    let left = context::normalized_token(haystack, span.clone())?;
    let phrase = std::str::from_utf8(&haystack[span.end..end]).ok()?;
    (!phrase.contains(is_syntax_line_break)
        && resolver.has_exact_common_noun_surface(&left)
        && right.char_indices().skip(1).any(|(at, _)| {
            let (noun, case) = right.split_at(at);
            matches!(case, "을" | "를" | "에" | "에서" | "이" | "가")
                && resolver.has_exact_common_noun_surface(noun)
                && particles.verify_exact(noun, case).is_some()
        })
        && !resolver.ends_in_predicate_adnominal(&right)
        && !resolver.has_complete_connective_path(&right))
    .then_some(span.start..end)
}

pub(super) fn observe_nominal_head(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    resolver: &ConstraintResolver,
) -> CompetitionAssessment {
    let span = &candidate.consumed;
    let genitive = matches!(candidate.suffix_rules.as_slice(), [rule]
        if rule.as_str() == "particle.genitive");
    let adnominal = candidate.verified.core == *span
        && candidate.verified.token == *span
        && !branch.origins.is_empty()
        && branch.origins.iter().all(|origin| {
            candidate
                .suffix_rules
                .last()
                .or_else(|| origin.rule_path.last())
                .is_some_and(|rule| ADNOMINAL_RULE_IDS.contains(&rule.as_str()))
        });
    let present = candidate.verified.token == *span
        && candidate.verified.core.start == span.start
        && candidate.verified.core.end < span.end
        && candidate.uses_ending(branch, |rule| {
            matches!(
                rule.as_str(),
                "ending.present-adnominal" | "structural.ending-path"
            )
        })
        && context::normalized_token(haystack, candidate.verified.core.end..span.end)
            .is_some_and(|ending| ending == "는");
    if !(genitive || adnominal || present)
        || !is_boundary_before(haystack, span.start)
        || !is_boundary_after(haystack, span.end)
        || !context::normalized_token(haystack, span.clone()).is_some_and(|word| {
            if present {
                resolver.has_topic_marked_nominal(&word)
            } else {
                resolver.has_exact_adverb_surface(&word)
            }
        })
    {
        return CompetitionAssessment::Unresolved;
    }
    let Some((end, word)) = context::next_word_on_line(haystack, span.end) else {
        return CompetitionAssessment::Unresolved;
    };
    if (present
        || adnominal
            && candidate.uses_ending(branch, |rule| rule.as_str() == "ending.past-adnominal"))
        && matches!(
            next_character_with_end(haystack, end),
            Some((_, '.' | '?' | '!' | '。' | '？' | '！'))
        )
        && std::str::from_utf8(&haystack[span.end..end])
            .is_ok_and(|part| !part.contains(is_syntax_line_break))
        && resolver.closes_clause_after_modifier(&word)
    {
        return CompetitionAssessment::Violated(CompetitionViolation {
            constraint: LocalConstraint::AdnominalClauseAttachment,
            analysis: span.clone(),
            evidence: span.start..end,
        });
    }
    let nominal_head = resolver.has_attested_nominal_with_verified_particles(&word)
        || resolver.has_explicit_copula_after_nominal(&word);
    let auxiliary_head = adnominal && resolver.has_adnominal_auxiliary_tail(&word, true, true);
    if !nominal_head && !auxiliary_head {
        return CompetitionAssessment::Unresolved;
    }
    let head = crate::boundary::surrounding_token_span(haystack, end..end);
    if nominal_head
        && let Some((end, following)) = context::next_word_on_line(haystack, end)
        && resolver.has_independent_final_predicate(&following)
    {
        CompetitionAssessment::Ambiguous {
            head,
            rival: span.start..end,
        }
    } else {
        CompetitionAssessment::Supported { head }
    }
}

pub(super) fn ending_violation(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    resolver: &ConstraintResolver,
    particles: &ParticleVerifier,
    ends_token: bool,
) -> Option<CompetitionViolation> {
    use super::*;
    let end = candidate.consumed.end;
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
        return Some(CompetitionViolation {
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
        return Some(CompetitionViolation {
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
        return Some(CompetitionViolation {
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
        return Some(CompetitionViolation {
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
        return Some(CompetitionViolation {
            constraint: LocalConstraint::FiniteVerbInDependentNounPhrase,
            analysis: candidate.consumed.clone(),
            evidence,
        });
    }
    None
}
