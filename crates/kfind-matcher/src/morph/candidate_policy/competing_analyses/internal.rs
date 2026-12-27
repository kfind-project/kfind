use super::*;

pub(super) fn stem_violation(
    haystack: &[u8],
    candidate: &ExecutedCandidate,
    branch: &CandidateProgram,
    atom: &AtomPlan,
    resolver: &ConstraintResolver,
    particles: &ParticleVerifier,
    ends_token: bool,
) -> Option<CompetitionViolation> {
    let end = candidate.consumed.end;
    let has_separate_ending = candidate.verified.core.end < end;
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
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
                constraint: LocalConstraint::NominalSuffixRole,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if all_surface_lemmas(branch, atom, |lemma| {
            resolver.splits_internal_stem(
                &word,
                core.clone(),
                lemma,
                source_positions,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        }) {
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
                constraint: LocalConstraint::BareStemJunction,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if all_surface_lemmas(branch, atom, |lemma| {
            resolver.overlaps_attached_vowel_auxiliary(&prefix, &word[prefix.len()..], lemma)
        }) && !resolver.has_declared_compound_predicate_component(
            &word,
            core.clone(),
            source_positions,
        ) {
            return Some(CompetitionViolation {
                constraint: LocalConstraint::UnlicensedFusedConnective,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        const COLLECTIVES: &[&str] =
            include!("../../../../../../data/rules/stdict-collective-jin.rs");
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
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
                constraint: LocalConstraint::BareStemJunction,
                analysis: candidate.consumed.clone(),
                evidence: token.start..candidate.verified.core.end,
            });
        }
        if has_separate_ending
            && ends_token
            && resolver.predicate_follows_present_declarative(&word, core.clone(), source_positions)
        {
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
                constraint: LocalConstraint::BoundCaseParticleBoundary,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        if has_lemma(branch, atom, "드리다")
            && resolver.conflicts_with_attached_deurida(&word, core.clone(), source_positions)
        {
            return Some(CompetitionViolation {
                constraint: LocalConstraint::BoundPredicateSuffix,
                analysis: candidate.verified.core.clone(),
                evidence: token,
            });
        }
        if has_lemma(branch, atom, "되다")
            && resolver.has_conflicting_doeda_suffix(&word, core.clone())
        {
            return Some(CompetitionViolation {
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
            return Some(CompetitionViolation {
                constraint: LocalConstraint::AttachedResultStatePartOfSpeech,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
        // 품사 제약은 후보의 소비 길이와 무관하다. 판정기가 원래 어절의
        // 끝까지 어미 경로를 확인하므로 짧은 관형형도 같은 검사를 받는다.
        if has_separate_ending
            && resolver.conflicts_with_declared_nominal_predicate_tail(
                &word,
                core.clone(),
                source_positions,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        {
            return Some(CompetitionViolation {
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
            // 한 음절의 모음만으로는 사전에 명시된 준말(꿰어 → 꿰)을 배제할 수 없다.
            && !branch.structural_patterns().iter().any(|pattern| {
                pattern.fine_pos == kfind_data::DataFinePos::Vx
                    && resolver.has_attested_resultative(&prefix, &word[prefix.len()..], &pattern.lexical_form)
            })
            // 되-살다의 되-처럼 사전이 명시한 앞 성분에는 연결 어미가 필요 없다.
            && !branch.structural_patterns().iter().any(|pattern| {
                pattern.fine_pos == kfind_data::DataFinePos::Vv
                    && pattern.component_capability.allows_runtime()
                    && resolver.has_compound_head(&prefix, &word, &pattern.lexical_form)
                    && !crate::morph::has_voice_origin(&candidate.verified)
            })
        {
            return Some(CompetitionViolation {
                constraint: LocalConstraint::UnlicensedFusedConnective,
                analysis: candidate.consumed.clone(),
                evidence: token,
            });
        }
    }
    None
}
