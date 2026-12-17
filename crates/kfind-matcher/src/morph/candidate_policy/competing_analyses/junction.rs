use super::{
    CandidateConsumption, CandidateProgram, CompetitionViolation, ConstraintResolver,
    ExecutedCandidate, MAX_CONSUMPTION_BYTES, Range, bounded_surrounding_token_span, context,
};

// A noun tag alone cannot separate an intentional -려 followed by 하다
// from an independently attested derivative when a space is missing.
const RYEO_HADA: &[&str] = include!("../../../../../../data/rules/krdict-ryeo-hada.rs");

pub(super) fn attached_particle(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    resolver: &ConstraintResolver,
) -> Option<Range<usize>> {
    let (CandidateConsumption::PredicateContinuation {
        source_positions, ..
    }
    | CandidateConsumption::StructuralPredicateEnding {
        source_positions, ..
    }) = branch.consumption
    else {
        return None;
    };
    if !candidate.uses_ending(branch, |r| {
        matches!(
            r.as_str(),
            "ending.past-adnominal"
                | "ending.present-adnominal"
                | "ending.future-adnominal"
                | "ending.directive-ra"
                | "ending.connective-do"
                | "ending.polite-yo"
                | "ending.connective-ji"
                | "ending.final-da"
                | "ending.aoeo"
        )
    }) {
        return None;
    }
    let form = context::normalized_token(haystack, candidate.consumed.clone())?;
    let irregular = branch
        .origins
        .iter()
        .all(|o| o.rule_path.iter().any(|r| r.as_str() == "lexical.d-to-l"));
    if !irregular
        && !matches!(
            &*form,
            "만" | "질"
                | "기를"
                | "지라"
                | "서도"
                | "세요"
                | "가"
                | "가요"
                | "까지"
                | "보다"
                | "나"
                | "나요"
                | "든"
                | "차도"
        )
        && !form.ends_with('는')
    {
        return None;
    }
    let token =
        bounded_surrounding_token_span(haystack, candidate.consumed.clone(), MAX_CONSUMPTION_BYTES)
            .ok()?;
    let prefix = context::normalized_token(haystack, token.start..candidate.consumed.start)?;
    let word = context::normalized_token(haystack, token.clone())?;
    let blocked = match &*form {
        _ if irregular => {
            resolver.has_only_bound_predicate_stem(&prefix)
                && resolver.has_attested_predicate_ending_path(&word)
        }
        "까지" | "보다" | "만" | "든" | "차도"
            if resolver.has_bound_particle_tail(&prefix, &form)
                && !resolver.has_exact_non_copula_predicate_surface(&word) =>
        {
            true
        }
        "가" | "만" if prefix.ends_with('기') && resolver.has_verb_nominalized_subject(&prefix) => {
            !resolver.has_vowel_connective_host(&prefix)
                && !resolver.has_exact_non_copula_predicate_surface(&word)
        }
        // 표준국어대사전 403618. -시-에 붙은 -ㄴ가의 뒤 음절은 동사 어간이 아니다.
        "가" | "가요"
            if prefix.ends_with('신')
                && resolver.ends_in_predicate_adnominal(&prefix)
                && resolver.has_attested_predicate_ending_path(&word)
                && !resolver.has_vowel_connective_host(&prefix) =>
        {
            true
        }
        "가" => {
            (prefix.ends_with("까") && resolver.has_attested_predicate_ending_path(&prefix))
                || resolver.has_interrogative_ji_ending(&prefix)
                || (prefix
                    .strip_suffix('서')
                    .is_some_and(|host| host.ends_with(['아', '어', '여', '해']))
                    && resolver.has_complete_connective_path(&prefix)
                    && context::next_word_on_line(haystack, token.end)
                        .is_some_and(|(_, next)| resolver.has_negative_copula_after_focus(&next)))
        }
        "나" | "나요" => {
            prefix.ends_with(['시', '셨', '겠'])
                && resolver.has_attested_predicate_ending_path(&word)
                && !resolver.has_vowel_connective_host(&prefix)
                && !resolver.has_exact_non_copula_predicate_surface(&prefix)
        }
        "다는"
            if prefix.ends_with(|c| {
                kfind_morph::decompose_syllable(c)
                    .is_some_and(|s| s.jongseong == kfind_morph::hangul::JONG_NIEUN)
            }) =>
        {
            resolver.ends_in_predicate_adnominal(&prefix)
                && resolver.has_attested_predicate_ending_path(&word)
                && !resolver.has_vowel_connective_host(&prefix)
        }
        "까지" | "보다" => {
            // 조사 앞의 복합 체언이나 수량 표현은 뒤 용언이 요구하는 연결형을 만들지 못한다.
            (resolver.has_compound_noun_surface(&prefix)
                || resolver.has_complete_attached_counted_unit(&prefix)
                || (prefix.chars().count() >= 2 && resolver.has_exact_common_noun_surface(&prefix)))
                && !resolver.has_complete_connective_path(&prefix)
                && !resolver.has_vowel_connective_host(&prefix)
                && !resolver.has_exact_non_copula_predicate_surface(&prefix)
                && !resolver.has_attested_predicate_ending_path(&word)
        }
        "지라" => {
            prefix.ends_with(|c| {
                kfind_morph::decompose_syllable(c)
                    .is_some_and(|s| s.jongseong == kfind_morph::hangul::JONG_NIEUN)
            }) && (resolver.ends_in_predicate_adnominal(&prefix)
                || resolver.has_attested_predicate_ending_path(&word))
                && !resolver.has_vowel_connective_host(&prefix)
        }
        "서도" => prefix.strip_suffix(['아', '어']).is_some_and(|host| {
            resolver.has_exact_non_copula_predicate_surface(host)
                && resolver.has_complete_connective_path(&prefix)
                && !resolver.has_attested_predicate_ending_path(&word)
                && !resolver.has_exact_non_copula_predicate_surface(&prefix)
        }),
        "세요" => prefix.char_indices().next_back().is_some_and(|(index, _)| {
            let head = &prefix[index..];
            resolver.has_exact_non_copula_predicate_surface(head)
                && !resolver.has_vowel_connective_host(head)
                && (resolver.has_attested_predicate_ending_path(&word[index..])
                    || (index > 0
                        && prefix[..index].ends_with(['어', '아', '여', '해'])
                        && resolver.has_exact_ending_surface(&form)))
        }),
        "마는" => {
            prefix.ends_with("니다") && resolver.has_attested_predicate_ending_path(&prefix)
        }
        "만" => {
            (prefix.ends_with("니다") && resolver.has_attested_predicate_ending_path(&prefix))
                || (["아서", "어서", "여서", "해서"]
                    .iter()
                    .any(|s| prefix.ends_with(s))
                    && resolver.has_complete_connective_path(&prefix))
                || resolver.has_interrogative_ji_ending(&prefix)
                || (prefix.ends_with('고')
                    || prefix.ends_with("여야")
                    || prefix.ends_with("어야")
                    || prefix.ends_with("아야")
                    || prefix.ends_with("해야"))
                    && (resolver.has_complete_connective_path(&prefix)
                        || resolver.has_attested_predicate_ending_path(&prefix)
                        || prefix.strip_suffix('고').is_some_and(|host| {
                            resolver.has_exact_non_copula_predicate_surface(host)
                        }))
        }
        "는" => {
            (prefix.ends_with('지')
                && resolver.has_negative_connective_host(&prefix)
                && context::next_word_on_line(haystack, token.end).is_some_and(|(_, next)| {
                    super::super::super::candidate_execution::has_negative_auxiliary(
                        &next,
                        kfind_morph::PredicatePos::Verb,
                        Some(resolver),
                    )
                }))
                || prefix.ends_with("는지")
                    && (resolver.has_interrogative_ji_ending(&prefix)
                        || resolver.has_attested_predicate_ending_path(&prefix))
        }
        "기를" => word.strip_suffix('를').is_some_and(|host| {
            resolver.has_exact_pronoun_surface(host)
                || (!resolver.has_vowel_connective_host(&prefix)
                    && prefix.char_indices().next_back().is_some_and(|(i, _)| {
                        i > 0
                            && resolver.has_exact_nominal_surface(&host[i..])
                            && !resolver.has_exact_non_copula_predicate_surface(&prefix)
                            && !resolver.has_exact_ending_surface(&prefix)
                    }))
                || (resolver.has_exact_non_copula_predicate_surface(&prefix)
                    && !resolver.has_vowel_connective_host(&prefix)
                    && prefix.chars().count() >= 2
                    && !resolver.has_exact_ending_surface(&prefix))
                || (resolver.has_exact_non_copula_predicate_surface(&prefix)
                    && !resolver.has_complete_connective_path(&prefix)
                    && resolver.has_attested_predicate_ending_path(host))
        }),
        "지는" | "질" => {
            (form == "지는" && prefix.strip_suffix('할').is_some_and(|s| s.ends_with('야')))
                || context::next_word_on_line(haystack, token.end).is_some_and(|(_, next)| {
                    next.starts_with("않")
                        || next.starts_with("못하")
                        || next.starts_with("못했")
                        || (next.starts_with('못')
                            && super::super::super::candidate_execution::has_negative_auxiliary(
                                next.strip_suffix('만').unwrap_or(&next),
                                kfind_morph::PredicatePos::Verb,
                                Some(resolver),
                            ))
                }) && !prefix.ends_with(['아', '어', '여', '해'])
                    && !resolver.has_vowel_connective_host(&prefix)
                    && (resolver.has_exact_non_copula_predicate_surface(&prefix)
                        || word
                            .strip_suffix('는')
                            .is_some_and(|s| resolver.has_negative_connective_host(s)))
        }
        _ => {
            form.chars().count() == 2
                && word.strip_suffix('는').is_some_and(|noun| {
                    resolver.has_compound_noun_surface(noun)
                        && !resolver.has_attested_predicate_ending_path(&word)
                        && !resolver.has_vowel_connective_host(&prefix)
                        && !resolver.has_exact_ending_surface(&prefix)
                        && !resolver.has_complete_connective_path(&prefix)
                        && !resolver.has_exact_non_copula_predicate_surface(&prefix)
                })
        }
    };
    if !blocked {
        return None;
    }
    let core = context::normalized_token(haystack, candidate.verified.core.clone())?;
    let anchor = prefix.len()..prefix.len() + core.len();
    (!resolver.has_declared_compound_predicate_component(&word, anchor, source_positions))
        .then_some(token)
}

pub(super) fn truncated(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    resolver: &ConstraintResolver,
) -> Option<Range<usize>> {
    if !candidate.uses_ending(branch, |r| {
        matches!(
            r.as_str(),
            "ending.future-adnominal"
                | "ending.intentive-ryeo"
                | "ending.connective-go"
                | "ending.adverbial-ge"
                | "ending.nominalizer-gi"
                | "ending.connective-ji"
                | "ending.nominalizer"
                | "ending.aoeo"
                | "ending.past-adnominal"
        )
    }) {
        return None;
    }
    let span = &candidate.consumed;
    let token =
        bounded_surrounding_token_span(haystack, span.clone(), MAX_CONSUMPTION_BYTES).ok()?;
    let form = context::normalized_token(haystack, span.clone())?;
    let tail = context::normalized_token(haystack, span.end..token.end)?;
    let word = context::normalized_token(haystack, token.clone())?;
    if candidate.uses_ending(branch, |r| r.as_str() == "ending.aoeo")
        && tail.strip_prefix('우').is_some_and(|remaining| {
            !remaining.is_empty()
                && (resolver.has_exact_ending_surface(remaining)
                    || remaining.strip_prefix('었').is_some_and(|tail| {
                        !tail.is_empty() && resolver.has_exact_ending_surface(tail)
                    }))
        })
        && form.chars().count() == 1
    {
        return Some(token);
    }
    if token.start == span.start {
        if candidate.uses_ending(branch, |r| r.as_str() == "ending.nominalizer")
            && (resolver.has_source_nominal_prefix(&form) || resolver.has_whole_modifier(&form))
            && resolver.has_exact_common_noun_surface(&form)
            && resolver.has_attested_nominal_with_verified_particles(&tail)
            && resolver.has_attested_nominal_with_verified_particles(&word)
            && !resolver.has_exact_ending_surface(&tail)
        {
            return Some(token);
        }
        // Nominalized clauses can take the copula directly (죽음입니다).
        if !candidate.uses_ending(branch, |r| {
            matches!(
                r.as_str(),
                "ending.future-adnominal" | "ending.intentive-ryeo"
            )
        }) || form.chars().count() < 2
            || !resolver.has_exact_common_noun_surface(&form)
        {
            return None;
        }
        let copula = tail.starts_with(['이', '입', '인'])
            && (resolver.has_explicit_copula_after_nominal(&word)
                || tail
                    .strip_prefix('인')
                    .is_some_and(|noun| resolver.has_exact_dependent_noun_surface(noun)));
        let derived = tail.starts_with(['하', '한'])
            && resolver.has_attested_predicate_ending_path(&word)
            && (!form.ends_with('려') || RYEO_HADA.binary_search(&form.as_ref()).is_ok());
        return (copula || derived).then_some(token);
    }
    let prefix = context::normalized_token(haystack, token.start..span.start)?;
    if candidate.uses_ending(branch, |r| r.as_str() == "ending.past-adnominal")
        && ((tail == "가"
            && resolver.has_attested_predicate_ending_path(&word)
            && resolver.has_exact_adverb_surface(&prefix))
            || (tail == "데"
                && prefix.ends_with('나')
                && resolver.has_attested_predicate_ending_path(&prefix)
                && resolver.has_attested_predicate_ending_path(&word[prefix.len()..])))
    {
        return Some(token);
    }
    if let CandidateConsumption::PredicateContinuation {
        source_positions, ..
    }
    | CandidateConsumption::StructuralPredicateEnding {
        source_positions, ..
    } = branch.consumption
        && form.starts_with(['하', '할', '한'])
        && let Some(core) = context::normalized_token(haystack, candidate.verified.core.clone())
        && resolver.has_conflicting_derived_ha_suffix(
            &word,
            prefix.len()..prefix.len() + core.len(),
            source_positions,
        )
    {
        return Some(token);
    }
    if form.chars().count() == 1
        && candidate.uses_ending(branch, |r| r.as_str() == "ending.aoeo")
        && tail.chars().count() == 1
        && !prefix.ends_with(['아', '어', '여', '해'])
        && resolver.has_exact_common_noun_surface(&prefix)
        && resolver.has_exact_common_noun_surface(&word[prefix.len()..])
        && (!resolver.has_exact_non_copula_predicate_surface(&prefix) || prefix.chars().count() > 1)
        && !resolver.has_vowel_connective_host(&prefix)
    {
        return Some(token);
    }
    if tail == "고"
        && form.ends_with('려')
        && word
            .strip_suffix("려고")
            .is_some_and(|stem| resolver.has_exact_non_copula_predicate_surface(stem))
        && resolver.has_attested_predicate_ending_path(&word)
        && !resolver.has_vowel_connective_host(&prefix)
    {
        return Some(token);
    }
    if form.chars().count() == 2
        && candidate.uses_ending(branch, |rule| {
            matches!(
                rule.as_str(),
                "ending.connective-go" | "ending.nominalizer-gi" | "ending.connective-ji"
            )
        })
        && !resolver.has_vowel_connective_host(&prefix)
        && !resolver.has_exact_non_copula_predicate_surface(&prefix)
        && !resolver.has_exact_ending_surface(&tail)
        && !resolver.has_attested_predicate_ending_path(&word)
    {
        let split = prefix.len() + form.chars().next()?.len_utf8();
        let (left, right) = word.split_at_checked(split)?;
        if resolver.has_exact_common_noun_surface(left)
            && (resolver.has_attested_nominal_with_verified_particles(right)
                || resolver.has_compound_noun_surface(right)
                // 우리말샘 1387633·1017828, 표준국어대사전 476396.
                || right.strip_suffix('장').is_some_and(|office| {
                    resolver.has_exact_common_noun_surface(office)
                        && resolver.has_compound_noun_surface(&word[..split + office.len()])
                }))
            && !resolver.has_attested_predicate_ending_path(&tail)
            && !tail.starts_with(['않', '못', '말', '마'])
        {
            return Some(token);
        }
    }
    if form.chars().count() != 2
        || resolver.has_vowel_connective_host(&prefix)
        || !candidate.uses_ending(branch, |r| {
            matches!(
                r.as_str(),
                "ending.adverbial-ge"
                    | "ending.nominalizer-gi"
                    | "ending.connective-ji"
                    | "ending.future-adnominal"
            )
        })
    {
        return None;
    }
    let split = prefix.len() + form.chars().next()?.len_utf8();
    let (left, right) = word.split_at_checked(split)?;
    // If the two spans share an identical stem, the second one needs
    // independent verification before the first analysis can be displaced.
    if right.starts_with(&word[prefix.len()..split]) {
        return None;
    }
    if candidate.uses_ending(branch, |r| r.as_str() == "ending.connective-ji")
        && resolver.has_exact_common_noun_surface(left)
        && resolver.has_attested_predicate_ending_path(right)
        && !tail.starts_with(['않', '못', '말', '마'])
    {
        return Some(token);
    }
    if resolver.has_exact_common_noun_surface(left)
        && candidate.uses_ending(branch, |r| r.as_str() == "ending.future-adnominal")
        && right.char_indices().any(|(i, _)| {
            i > 0
                && resolver.has_compound_noun_surface(&right[..i])
                && resolver.has_exact_ending_surface(&right[i..])
        })
    {
        return Some(token);
    }
    if resolver.has_exact_ending_surface(&tail)
        || tail.starts_with(['않', '못', '말', '마'])
        || (candidate.uses_ending(branch, |r| r.as_str() == "ending.adverbial-ge")
            && (prefix.chars().count() == 1 || tail.starts_with(['하', '한', '해'])))
    {
        return None;
    }
    (resolver.has_attested_nominal_with_verified_particles(right)
        && (resolver.has_exact_common_noun_surface(left)
            || resolver.has_compound_noun_surface(left))
        && !resolver.has_attested_predicate_ending_path(&word))
    .then_some(token)
}

pub(super) fn boundary_violation(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    resolver: &ConstraintResolver,
    ends_token: bool,
) -> Option<CompetitionViolation> {
    use super::*;
    let end = candidate.consumed.end;
    let has_separate_ending = candidate.verified.core.end < end;
    let core = &candidate.verified.core;
    if core.start == candidate.consumed.start
        && !ends_token
        && let Some(evidence) = junction::truncated(haystack, candidate, branch, resolver)
    {
        return Some(CompetitionViolation {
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
        return Some(CompetitionViolation {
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
        return Some(CompetitionViolation {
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
        return Some(violation);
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
            return Some(CompetitionViolation {
                constraint: LocalConstraint::DerivationalSuffixBoundary,
                analysis: candidate.consumed.clone(),
                evidence: end..token.end,
            });
        }
    }
    None
}
