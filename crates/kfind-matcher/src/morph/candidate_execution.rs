use std::borrow::Cow;
use std::ops::Range;

use kfind_data::DataFinePos;
use kfind_morph::predicate::rejects_unfused_report_connective;
use kfind_morph::{
    ConstraintResolver, ContinuationState, DEFAULT_LATTICE_NODE_LIMIT, ParticleMatch,
    ParticleVerifier, PredicatePos, PredicateStemClass, RuleId, is_syntax_line_break,
    matches_negative_auxiliary_inflection, verify_copula_surface_after_nominal,
    verify_predicate_continuation, verify_predicate_continuation_with_prefinal_context,
};
use kfind_query::{
    BoundaryPolicy, CandidateConsumption, CandidateLeftContext, CandidateProgram, CoreMapping,
    NormalizationMode, Origin, VerifiedSpan,
};
use unicode_normalization::{UnicodeNormalization, is_nfc};

use crate::AnchorHit;
use crate::boundary::{
    bounded_surrounding_token_span, is_boundary_after, is_boundary_before, is_sentence_end_after,
    next_character_with_end, surrounding_token_span,
};

use super::{
    ExecutedCandidate, MAX_CONSUMPTION_BYTES, MatchMetadata, MorphMatcher, ProgramRef,
    StructuralCache, context, has_nominal_component_before_copula, is_numeric_unit_prefix,
    source_aligned_compound_predicate_position, valid_utf8_prefix, valid_utf8_suffix,
};

impl MorphMatcher {
    pub(super) fn execute_program_with_metadata<'a>(
        &self,
        haystack: &'a [u8],
        hit: &AnchorHit,
        program: &ProgramRef,
        metadata: MatchMetadata,
        structural_cache: &mut StructuralCache<'a>,
    ) -> Option<VerifiedSpan> {
        let atom = &self.plan.atoms[program.atom_index];
        let branch = &atom.programs[program.program_index];
        let mut candidate = self.execute_program_without_decision(
            haystack,
            hit,
            program,
            metadata,
            structural_cache,
        )?;
        if !self.accepts_program(
            haystack,
            &mut candidate,
            branch,
            atom,
            program.policy,
            structural_cache,
        ) {
            return None;
        }
        let mut verified = candidate.verified;
        if matches!(branch.consumption, CandidateConsumption::FusedCopulaEnding)
            && haystack[hit.span.start].is_ascii_digit()
        {
            let original = std::str::from_utf8(&haystack[hit.span.clone()]).ok()?;
            let normalized = context::normalize_token(original);
            let mixed = self.constraint_resolver.as_ref().and_then(|resolver| {
                super::fused_copula::omitted_copula_hosts(&normalized)
                    .find_map(|(host, _)| resolver.mixed_cardinal_unit_start(host))
            });
            let count = match mixed {
                Some(end) => map_normalized_prefix(original, &normalized, end)?,
                None => original.bytes().take_while(u8::is_ascii_digit).count(),
            };
            verified.core.start += count;
            verified.token.start += count;
        }
        Some(verified)
    }

    pub(super) fn execute_program_without_decision<'a>(
        &self,
        haystack: &'a [u8],
        hit: &AnchorHit,
        program: &ProgramRef,
        metadata: MatchMetadata,
        structural_cache: &mut StructuralCache<'a>,
    ) -> Option<ExecutedCandidate> {
        crate::structured_profile::record(
            crate::structured_profile::Stage::CandidateVerification,
            hit.span.len(),
        );
        let atom = &self.plan.atoms[program.atom_index];
        let branch = &atom.programs[program.program_index];
        let boundary = atom.boundary;
        let anchor = std::str::from_utf8(haystack.get(hit.span.clone())?).ok()?;
        let core = mapped_core(&hit.span, branch, anchor)?;
        let (consumed_bytes, suffix_rules) = match &branch.consumption {
            CandidateConsumption::Anchor
            | CandidateConsumption::CopulaHostEndingCompose
            | CandidateConsumption::FusedCopulaEnding => {
                // Modern medial and trailing Hangul jamo start with this UTF-8 byte.
                if self.plan.normalization == NormalizationMode::Canonical
                    && haystack.get(hit.span.end) == Some(&0xe1)
                    && let Some((_, next)) = next_character_with_end(haystack, hit.span.end)
                    && matches!(next, '\u{1161}'..='\u{1175}' | '\u{11a8}'..='\u{11c2}')
                    && anchor.nfc().last().is_some_and(|last| {
                        unicode_normalization::char::compose(last, next).is_some()
                    })
                {
                    return None;
                }
                (0, Vec::new())
            }
            CandidateConsumption::PredicateContinuation {
                continuation,
                pos,
                source_positions,
                nominal_particle_transition,
                left_context,
                ..
            } => {
                if !accepts_left_context(left_context, haystack, hit.span.start) {
                    return None;
                }
                if *pos == kfind_morph::PredicatePos::Copula
                    && *continuation == kfind_morph::ContinuationState::Terminal
                    && is_boundary_before(haystack, hit.span.start)
                    && branch.origins.iter().any(|origin| {
                        matches!(origin.rule_path.as_slice(), [.., honorific, adnominal]
                            if honorific.as_str() == "ending.honorific"
                                && adnominal.as_str() == "ending.past-adnominal")
                    })
                {
                    return None;
                }
                let consumption_anchor = context::normalize_token(anchor);
                let (following, consumption_following) = structural_cache.consumption.text(
                    &haystack[hit.span.end..],
                    self.canonical(),
                    matches!(consumption_anchor, Cow::Borrowed(_)),
                );
                let original_offset = |offset| match consumption_following {
                    Cow::Borrowed(_) => Some(offset),
                    Cow::Owned(normalized) => map_normalized_prefix(following, normalized, offset),
                };
                if (self.canonical() || matches!(consumption_anchor, Cow::Owned(_)))
                    && following.as_bytes().first() == Some(&0xe1)
                    && ends_inside_normalized_syllable(&consumption_anchor, following)
                {
                    return None;
                }
                let verification_tail = kfind_morph::predicate::without_unfinished_wrapped_context(
                    consumption_following,
                    || is_boundary_after(haystack, hit.span.end + following.len()),
                );
                let matched = verify_predicate_continuation_with_prefinal_context(
                    *continuation,
                    *pos,
                    &consumption_anchor,
                    verification_tail,
                    || {
                        !branch.decision.is_structural()
                            || is_boundary_before(haystack, core.start)
                            || self.constraint_resolver.as_ref().is_some_and(|resolver| {
                                let whole = surrounding_token_span(haystack, core.clone());
                                if *pos == kfind_morph::PredicatePos::Copula {
                                    return context::normalized_token(
                                        haystack,
                                        whole.start..core.start,
                                    )
                                    .is_some_and(|host| {
                                        resolver.has_complete_nominal_surface(&host)
                                    });
                                }
                                source_aligned_compound_predicate_position(
                                    haystack,
                                    &core,
                                    &whole,
                                    *source_positions,
                                    resolver,
                                )
                            })
                    },
                )?;
                // A preceding connective alone does not license an independent honorific host.
                if *continuation == ContinuationState::Eu
                    && boundary == BoundaryPolicy::Smart
                    && matched
                        .rule_path
                        .first()
                        .is_some_and(|r| r.as_str() == "ending.honorific")
                    && matched.rule_path.last().is_some_and(|r| {
                        matches!(r.as_str(), "ending.aoeo" | "ending.connective-ya")
                    })
                    && !is_boundary_before(haystack, core.start)
                {
                    return None;
                }
                if matched.rule_path.first().is_some_and(|rule| {
                    matches!(
                        rule.as_str(),
                        "ending.auxiliary-naeda" | "ending.auxiliary-stative-hada"
                    )
                }) && !is_boundary_before(haystack, core.start)
                {
                    return None;
                }
                if *pos == kfind_morph::PredicatePos::Copula
                    && *continuation == kfind_morph::ContinuationState::StemEnding
                    && matched.rule_path.iter().any(|rule| {
                        rule.as_str().starts_with("ending.copula-")
                            || rule.as_str().starts_with("ending.hao-")
                    })
                    && is_boundary_before(haystack, hit.span.start)
                {
                    return None;
                }
                let mut normalized_consumed = matched.consumed_bytes;
                let mut rule_path = matched.rule_path;
                if *continuation == ContinuationState::AOrEo
                    && normalized_consumed == 0
                    && boundary == BoundaryPolicy::Smart
                    && let Some(tail) = consumption_following.strip_prefix('는')
                    && tail.starts_with(char::is_whitespace)
                    && !tail
                        .chars()
                        .take_while(|ch| ch.is_whitespace())
                        .any(is_syntax_line_break)
                    && let Some(consumed) = original_offset('는'.len_utf8())
                    && let Some(particle) = self.vowel_connective_topic(
                        haystack,
                        hit,
                        *pos,
                        &consumption_anchor,
                        hit.span.end + consumed,
                        &mut structural_cache.vowel_topic,
                    )
                {
                    normalized_consumed += particle.consumed_bytes;
                    rule_path.extend_from_slice(&particle.rule_path);
                }
                if consumption_following[normalized_consumed..]
                    .strip_prefix('도')
                    .is_some_and(|tail| !tail.starts_with(crate::is_token_character))
                    && rule_path.last().map_or_else(
                        || {
                            !branch.origins.is_empty()
                                && branch.origins.iter().all(|origin| {
                                    origin.rule_path.last().is_some_and(|rule| {
                                        rule.as_str() == "ending.simultaneous-myeonseo"
                                    })
                                })
                        },
                        |rule| rule.as_str() == "ending.simultaneous-myeonseo",
                    )
                {
                    normalized_consumed += '도'.len_utf8();
                    rule_path.push(RuleId::from("particle.additive"));
                }
                if !branch.consumption.allows_rule_path(&rule_path) {
                    return None;
                }
                let remaining = &consumption_following[normalized_consumed..];
                if branch.decision.is_structural()
                    && let Some(resolver) = self.constraint_resolver.as_ref()
                    && matches!(
                        rule_path.as_slice(),
                        [.., connective, particle]
                            if connective.as_str() == "ending.connective-go"
                                && matches!(particle.as_str(), "particle.topic" | "particle.additive")
                    )
                {
                    let suffix = &consumption_following[..normalized_consumed];
                    if let Some((particle_start, _)) = suffix.char_indices().next_back()
                        && suffix[..particle_start].ends_with('고')
                    {
                        let token = format!("{consumption_anchor}{suffix}");
                        let ending_len = consumption_anchor.len() + particle_start;
                        let core_len = if is_nfc(anchor) {
                            core.len()
                        } else {
                            anchor.get(..core.len())?.nfc().map(char::len_utf8).sum()
                        };
                        if !source_positions.iter().any(|source_pos| {
                            resolver.supports_predicate_ending_particle_path(
                                &token,
                                core_len,
                                ending_len,
                                source_pos,
                                DEFAULT_LATTICE_NODE_LIMIT,
                            )
                        }) {
                            return None;
                        }
                    }
                }
                if let Some(tail) = remaining.strip_prefix("부터")
                    && rule_path.last().map_or_else(
                        || {
                            !branch.origins.is_empty()
                                && branch.origins.iter().all(|origin| {
                                    origin.rule_path.last().is_some_and(|rule| {
                                        rule.as_str() == "ending.simultaneous-myeonseo"
                                    })
                                })
                        },
                        |rule| rule.as_str() == "ending.simultaneous-myeonseo",
                    )
                {
                    let end = tail
                        .find(|character| !crate::is_token_character(character))
                        .unwrap_or(tail.len());
                    let ending = &tail[..end];
                    if matches!(ending, "" | "다" | "이다") {
                        normalized_consumed += "부터".len() + end;
                        rule_path.push(RuleId::from("particle.from"));
                        if !ending.is_empty() {
                            rule_path.push(RuleId::from("ending.final-da"));
                        }
                    }
                }
                if let Some(host) = continuation_nominal_host(
                    &rule_path,
                    &consumption_following[..normalized_consumed],
                )
                .or_else(|| nominal_particle_transition.then_some(consumption_anchor.as_ref()))
                {
                    let particle = self
                        .particle_verifier
                        .verify_prefix(host, &consumption_following[normalized_consumed..]);
                    if accepts_inanimate_host_particle(&particle.rule_path) {
                        normalized_consumed =
                            normalized_consumed.checked_add(particle.consumed_bytes)?;
                        rule_path.extend(particle.rule_path);
                    }
                } else if consumption_following[normalized_consumed..]
                    .starts_with(crate::is_token_character)
                    && let Some((base_end, ending_rules)) = interrogative_particle_base(
                        *continuation,
                        &rule_path,
                        &consumption_following[..normalized_consumed],
                    )
                {
                    let base = &consumption_following[..base_end];
                    let host = if base.is_empty() {
                        consumption_anchor.as_ref()
                    } else {
                        base
                    };
                    let remaining = &consumption_following[base_end..];
                    let tail_end = remaining
                        .find(|character| !crate::is_token_character(character))
                        .unwrap_or(remaining.len());
                    if let Some(particle) = self
                        .particle_verifier
                        .verify_exact(host, &remaining[..tail_end])
                        && base_end + particle.consumed_bytes > normalized_consumed
                        && accepts_inanimate_host_particle(&particle.rule_path)
                        && particle
                            .rule_path
                            .first()
                            .is_some_and(|rule| rule.as_str() != "particle.plural")
                        && !(branch.decision.is_structural()
                            && base.ends_with('지')
                            && original_offset(base_end + particle.consumed_bytes).is_some_and(
                                |consumed| {
                                    self.has_adjacent_negative_connective(
                                        haystack,
                                        hit.span.end + consumed,
                                        *pos,
                                    )
                                },
                            ))
                    {
                        normalized_consumed = base_end + particle.consumed_bytes;
                        rule_path.truncate(ending_rules);
                        rule_path.extend(particle.rule_path);
                    }
                }
                let consumed_bytes = original_offset(normalized_consumed)?;
                let negative_with_particle = |rules: &[RuleId]| {
                    matches!(
                        rules,
                        [.., connective, particle]
                            if connective.as_str() == "ending.connective-ji"
                                && matches!(particle.as_str(), "particle.topic" | "particle.object" | "particle.additive")
                    )
                };
                if negative_with_particle(&rule_path)
                    || (rule_path.is_empty()
                        && !branch.origins.is_empty()
                        && branch
                            .origins
                            .iter()
                            .all(|origin| negative_with_particle(&origin.rule_path)))
                {
                    let end = hit.span.end + consumed_bytes;
                    if !context::next_word(haystack, end).is_some_and(|next| {
                        let resolver = self
                            .constraint_resolver
                            .as_ref()
                            .filter(|_| branch.decision.is_structural());
                        has_negative_auxiliary(&next, *pos, resolver)
                    }) {
                        return None;
                    }
                }
                (consumed_bytes, rule_path)
            }
            CandidateConsumption::StructuralPredicateEnding {
                pos,
                source_positions,
                flags,
                base_state,
                validate_anchor,
                stem_class,
                ..
            } => {
                let resolver = self.constraint_resolver.as_ref()?;
                let whole = surrounding_token_span(haystack, hit.span.clone());
                if whole.start != hit.span.start
                    || whole.end <= hit.span.end
                    || whole.len() > MAX_CONSUMPTION_BYTES
                {
                    return None;
                }
                let token = std::str::from_utf8(haystack.get(whole.clone())?).ok()?;
                let verify = || {
                    let normalized_token = context::normalize_token(token);
                    if *pos == kfind_morph::PredicatePos::Copula
                        && resolver.has_exact_pronoun_case_surface(&normalized_token)
                        && !resolver.has_exact_predicate_ending_path(&normalized_token, *pos)
                    {
                        return None;
                    }
                    let normalized_anchor = context::normalize_token(anchor);
                    let suffix = normalized_token.strip_prefix(normalized_anchor.as_ref())?;
                    // This fallback starts at the token boundary. A causal copula needs a host.
                    if *pos == kfind_morph::PredicatePos::Copula && suffix.ends_with("므로") {
                        return None;
                    }
                    let ending_path = || {
                        // 표준국어대사전 406228. -고 뒤에는 -기를 바로 이을 수 없다.
                        if suffix.starts_with('기')
                            && !branch.origins.is_empty()
                            && branch.origins.iter().all(|o| {
                                o.rule_path
                                    .last()
                                    .is_some_and(|r| r.as_str() == "ending.connective-go")
                            })
                            && resolver
                                .has_attested_nominal_with_verified_particles(&normalized_token)
                        {
                            return false;
                        }
                        branch.consumption.allows_structural_suffix(suffix)
                            && (*base_state != kfind_morph::ContinuationState::AOrEo
                                || verify_predicate_continuation(
                                    *base_state,
                                    *pos,
                                    &normalized_anchor,
                                    suffix,
                                )
                                .is_some_and(|matched| matched.token_end == normalized_token.len()))
                            && stem_accepts_ending(
                                *pos,
                                *flags,
                                *base_state,
                                *stem_class,
                                &normalized_anchor,
                                suffix,
                            )
                            && if *validate_anchor {
                                source_positions.iter().any(|source_pos| {
                                    resolver.supports_predicate_ending_path(
                                        &normalized_token,
                                        normalized_anchor.len(),
                                        source_pos,
                                        DEFAULT_LATTICE_NODE_LIMIT,
                                    )
                                })
                            } else {
                                resolver.supports_ending_suffix_path(
                                    &normalized_token,
                                    normalized_anchor.len(),
                                    DEFAULT_LATTICE_NODE_LIMIT,
                                )
                            }
                    };
                    let verb_connective = *base_state == ContinuationState::AOrEo
                        && source_positions.contains(PredicatePos::Verb);
                    let auxiliary_path = normalized_anchor.ends_with(['아', '어', '여'])
                        && (resolver.auxiliary_splits(suffix).into_iter().any(|split| {
                            split == suffix.len()
                                || suffix.get(split..).is_some_and(|ending| {
                                    branch.consumption.allows_split_auxiliary_ending(ending)
                                })
                        }) || source_positions
                            .iter()
                            .any(|host| resolver.has_vowel_auxiliary_inflection(suffix, host)))
                        || (verb_connective
                            && branch.origins.iter().any(|origin| {
                                ConstraintResolver::has_restricted_vowel_auxiliary(
                                    suffix,
                                    &atom.analyses[usize::from(origin.analysis_index)].lemma,
                                )
                            }));
                    // A source auxiliary already consumes this exact span.
                    let compound = !auxiliary_path
                        && verb_connective
                        && branch.origins.iter().any(|origin| {
                            crate::structured_profile::record(
                                crate::structured_profile::Stage::CompoundLookup,
                                normalized_token.len(),
                            );
                            resolver.has_compound_inflection(
                                &atom.analyses[usize::from(origin.analysis_index)].lemma,
                                &normalized_anchor,
                                &normalized_token,
                            )
                        });
                    if !compound && !auxiliary_path {
                        if !ending_path() {
                            return None;
                        }
                        let normalized_core_len =
                            context::normalized_token(haystack, core.clone())?.len();
                        if source_positions.iter().any(|source_pos| {
                            resolver.whole_predicate_conflicts(
                                &normalized_token,
                                normalized_core_len,
                                source_pos,
                            )
                        }) {
                            return None;
                        }
                    }
                    Some(if compound {
                        "structural.compound-verb"
                    } else {
                        "structural.ending-path"
                    })
                };
                let rule = if *base_state == ContinuationState::AOrEo {
                    structural_cache.connective_ending(program, token, anchor.len(), verify)
                } else {
                    verify()
                }?;
                (
                    whole.end.checked_sub(hit.span.end)?,
                    vec![RuleId::from(rule)],
                )
            }
            CandidateConsumption::NominalParticleChain {
                allowed_rule_ids, ..
            }
            | CandidateConsumption::NominalCopulaEndingChain {
                allowed_rule_ids, ..
            } => 'nominal: {
                let consumption_anchor = context::normalize_token(anchor);
                let (following, consumption_following) = structural_cache.consumption.text(
                    &haystack[hit.span.end..],
                    self.canonical(),
                    matches!(consumption_anchor, Cow::Borrowed(_)),
                );
                if (self.canonical() || matches!(consumption_anchor, Cow::Owned(_)))
                    && following.as_bytes().first() == Some(&0xe1)
                    && ends_inside_normalized_syllable(&consumption_anchor, following)
                {
                    return None;
                }
                let adverb_host = *allowed_rule_ids == self.plan.auxiliary_particle_rules;
                if adverb_host
                    && branch.origins.iter().any(|origin| {
                        origin
                            .rule_path
                            .iter()
                            .any(|rule| rule.as_str() == "structural.adverb-copula-nieun")
                    })
                {
                    if !is_boundary_before(haystack, hit.span.start) {
                        return None;
                    }
                    let tail = consumption_following
                        .split(|character: char| !crate::is_token_character(character))
                        .next()
                        .filter(|tail| !tail.is_empty())?;
                    let host = kfind_morph::drop_final(consumption_anchor.chars().next_back()?)?;
                    if !verify_copula_surface_after_nominal(host, &format!("인{tail}")) {
                        return None;
                    }
                    let consumed_bytes = match consumption_following {
                        Cow::Borrowed(_) => tail.len(),
                        Cow::Owned(normalized) => {
                            map_normalized_prefix(following, normalized, tail.len())?
                        }
                    };
                    break 'nominal (
                        consumed_bytes,
                        vec![RuleId::from("structural.adverb-copula")],
                    );
                }
                if adverb_host
                    && consumption_following.starts_with(['이', '인', '일', '임', '입', '였'])
                    && is_boundary_before(haystack, hit.span.start)
                    && let Some(suffix) = consumption_following
                        .split(|character: char| !crate::is_token_character(character))
                        .next()
                    && consumption_anchor
                        .chars()
                        .next_back()
                        .is_some_and(|host| verify_copula_surface_after_nominal(host, suffix))
                {
                    let consumed_bytes = match consumption_following {
                        Cow::Borrowed(_) => suffix.len(),
                        Cow::Owned(normalized) => {
                            map_normalized_prefix(following, normalized, suffix.len())?
                        }
                    };
                    let token_end = hit.span.end.checked_add(consumed_bytes)?;
                    if !self.constraint_resolver.as_ref().is_some_and(|resolver| {
                        context::normalized_token(haystack, hit.span.start..token_end)
                            .is_some_and(|word| resolver.has_whole_modifier(&word))
                    }) {
                        break 'nominal (
                            consumed_bytes,
                            vec![RuleId::from("structural.adverb-copula")],
                        );
                    }
                }
                let has_competing_source_lexeme = |resolver: &ConstraintResolver| {
                    let whole = surrounding_token_span(haystack, core.clone());
                    let token = context::normalized_token(haystack, whole);
                    // The source case alone may fill the entire token. A contracted
                    // topic or another particle requires a separate verb probe.
                    let is_verb = |text: &str| {
                        resolver.has_exact_predicate_ending_path(text, PredicatePos::Verb)
                    };
                    if token.as_deref().and_then(|word| word.strip_suffix('서'))
                        != Some(consumption_anchor.as_ref())
                        && is_verb(&format!("{consumption_anchor}서"))
                    {
                        return true;
                    }
                    token.is_some_and(|token| {
                        if is_verb(&token) {
                            return true;
                        }
                        let aligned_pronoun = branch.structural_patterns().iter().any(|pattern| {
                            pattern.fine_pos == DataFinePos::Np
                                && resolver.has_complete_nominal_surface(&consumption_anchor)
                        });
                        let competing = if aligned_pronoun {
                            resolver.has_exact_nominal_surface(&token)
                        } else {
                            resolver.has_whole_modifier_or_exact_nominal(&token)
                        };
                        competing
                            || token
                                .strip_suffix('의')
                                .is_some_and(|host| resolver.has_exact_nominal_surface(host))
                    })
                };
                let verifies_short_source_host = || {
                    self.constraint_resolver.as_ref().is_some_and(|resolver| {
                        (resolver.has_exact_nominal_surface(&consumption_anchor)
                            || (resolver.has_complete_nominal_surface(&consumption_anchor)
                                && !resolver.has_nominal_oblique(&consumption_anchor)))
                            && !has_competing_source_lexeme(resolver)
                    })
                };
                let mut matched = if adverb_host {
                    self.particle_verifier
                        .verify_non_nominal_prefix(&consumption_anchor, consumption_following)
                } else if branch.decision.is_structural()
                    && matches!(
                        branch.consumption,
                        CandidateConsumption::NominalParticleChain { .. }
                    )
                {
                    self.particle_verifier.verify_structural_nominal_prefix(
                        &consumption_anchor,
                        consumption_following,
                        verifies_short_source_host,
                    )
                } else {
                    self.particle_verifier
                        .verify_prefix(&consumption_anchor, consumption_following)
                };
                let mut consumed_name_suffix = false;
                if !adverb_host
                    && matches!(
                        branch.consumption,
                        CandidateConsumption::NominalParticleChain { .. }
                    )
                    && let Some(tail) = consumption_following.strip_prefix('이')
                    && tail.starts_with(crate::is_token_character)
                    && consumption_anchor
                        .chars()
                        .next_back()
                        .is_some_and(|last| kfind_morph::drop_final(last).is_some())
                    && is_boundary_before(haystack, core.start)
                    && let Some(resolver) = self.constraint_resolver.as_ref()
                    && resolver.has_exact_proper_name_surface(&consumption_anchor)
                {
                    let name = format!("{consumption_anchor}이");
                    if !resolver.has_exact_nominal_surface(&name) {
                        let with_suffix = self.particle_verifier.verify_prefix(&name, tail);
                        let consumed = '이'.len_utf8() + with_suffix.consumed_bytes;
                        if consumed > matched.consumed_bytes
                            && with_suffix.consumed_bytes > 0
                            && !tail[with_suffix.consumed_bytes..]
                                .starts_with(crate::is_token_character)
                            && branch.consumption.allows_rule_path(&with_suffix.rule_path)
                        {
                            matched = with_suffix;
                            matched.consumed_bytes = consumed;
                            consumed_name_suffix = true;
                        }
                    }
                }
                if let Some((prefix, trailing)) =
                    consumption_following.split_at_checked(matched.consumed_bytes)
                    && trailing
                        .chars()
                        .next()
                        .is_some_and(crate::is_token_character)
                    && let Some(uncontracted_prefix) =
                        ParticleVerifier::before_contracted_case_topic(prefix, &matched.rule_path)
                {
                    matched = self
                        .particle_verifier
                        .verify_prefix(&consumption_anchor, uncontracted_prefix);
                }
                if !adverb_host
                    && matches!(
                        branch.consumption,
                        CandidateConsumption::NominalParticleChain { .. }
                    )
                    && consumption_following.starts_with(['니', '이'])
                    && let Some(suffix) = context::connector_ni(&consumption_anchor)
                    && consumption_following
                        .strip_prefix(suffix)
                        .is_some_and(|tail| !tail.starts_with(crate::is_token_character))
                    && context::has_parallel_nominal(
                        haystack,
                        surrounding_token_span(haystack, core.clone()),
                        self.constraint_resolver.as_ref(),
                    )
                {
                    matched.consumed_bytes = suffix.len();
                    matched.rule_path.clear();
                    matched
                        .rule_path
                        .push(RuleId::from("particle.connector-ni"));
                }
                // 보조사 (이)란이 완결된 지정사 인용형의 앞부분만 소비한 경우다.
                if !adverb_host
                    && matches!(
                        branch.consumption,
                        CandidateConsumption::NominalParticleChain { .. }
                    )
                    && let [rule] = matched.rule_path.as_slice()
                    && rule.as_str() == "particle.topic.iran-ran"
                    && consumption_following[matched.consumed_bytes..]
                        .starts_with(crate::is_token_character)
                    && let Some(last) = consumption_anchor.chars().next_back()
                    && consumption_following
                        .split(|c| !crate::is_token_character(c))
                        .next()
                        .is_some_and(|tail| verify_copula_surface_after_nominal(last, tail))
                {
                    matched.consumed_bytes = 0;
                    matched.rule_path.clear();
                }
                if let [rule] = matched.rule_path.as_slice()
                    && rule.as_str() == "particle.vocative"
                    && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                        resolver.has_exact_pronoun_copula_ending_path(&format!(
                            "{consumption_anchor}{}",
                            &consumption_following[..matched.consumed_bytes]
                        ))
                    })
                {
                    matched = self
                        .particle_verifier
                        .verify_prefix(&consumption_anchor, "");
                }
                if matches!(
                    branch.consumption,
                    CandidateConsumption::NominalParticleChain { .. }
                ) && consumption_following.starts_with('서')
                    && matched
                        .rule_path
                        .first()
                        .is_some_and(|rule| rule.as_str() == "particle.source")
                {
                    let tail = &consumption_following[matched.consumed_bytes..];
                    let competing_lexeme = branch.decision.is_structural()
                        && self.constraint_resolver.is_some()
                        && !verifies_short_source_host();
                    if competing_lexeme || tail.starts_with(crate::is_token_character) {
                        // An incomplete shortened case chain can also start a compound component.
                        matched = self
                            .particle_verifier
                            .verify_prefix(&consumption_anchor, "");
                    }
                }
                if !branch.consumption.allows_rule_path(&matched.rule_path) {
                    // 동반 조사와 겹치는 하+고 등은 부사 성분의 파생 분석에서 검증한다.
                    if adverb_host
                        && branch.decision.is_structural()
                        && self.constraint_resolver.is_some()
                        && is_boundary_before(haystack, hit.span.start)
                        // 주격 조사와 겹치는 동사 접미사 이-는 어미 없이 어절을 완성할 수 없다.
                        && !(consumption_following.starts_with('이')
                            && is_boundary_after(consumption_following.as_bytes(), '이'.len_utf8()))
                        && ConstraintResolver::has_attested_adverb_predicate_component(
                            &consumption_anchor,
                            || {
                                consumption_following
                                    .split(|ch| !crate::is_token_character(ch))
                                    .next()
                            },
                        )
                    {
                        break 'nominal (0, Vec::new());
                    }
                    return None;
                }

                if let [direction, genitive, ..] = matched.rule_path.as_slice()
                    && direction.as_str() == "particle.direction"
                    && genitive.as_str() == "particle.genitive"
                    && let Some(direction_surface) = ["으로", "로"]
                        .into_iter()
                        .find(|form| consumption_following.starts_with(form))
                {
                    let accepts = branch.decision.is_structural()
                        && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                            let host = format!("{consumption_anchor}{direction_surface}");
                            !resolver.has_whole_modifier_or_exact_nominal(&host)
                        });
                    if !accepts {
                        let prefix = if branch.decision.is_structural() {
                            ""
                        } else {
                            direction_surface
                        };
                        matched = self
                            .particle_verifier
                            .verify_prefix(&consumption_anchor, prefix);
                    }
                }

                if (branch.decision.is_structural()
                    || !branch.boundary().require_right)
                    && matches!(
                        branch.consumption,
                        CandidateConsumption::NominalParticleChain { .. }
                    )
                    && let Some((subject, previous)) = matched.rule_path.split_last()
                    && subject.as_str() == "particle.subject"
                    && let Some(subject_offset) =
                        matched.consumed_bytes.checked_sub('이'.len_utf8())
                    && consumption_following.get(subject_offset..matched.consumed_bytes) == Some("이")
                    && consumption_following[matched.consumed_bytes..]
                        .chars()
                        .next()
                        .is_some_and(crate::is_token_character)
                    && core == hit.span
                    && consumption_following[..subject_offset]
                        .chars()
                        .next_back()
                        .or_else(|| consumption_anchor.chars().next_back())
                        .is_some_and(|preceding| {
                            let whole = surrounding_token_span(haystack, core.clone());
                            if whole.start != core.start && !branch.decision.is_structural() {
                                return false;
                            }
                            let Some(after_core) =
                                context::normalized_token(haystack, core.end..whole.end)
                            else {
                                return false;
                            };
                            let Some(ending) = after_core.get(subject_offset..) else {
                                return false;
                            };
                            let compound = || {
                                whole.start < core.start
                                    && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                                        super::has_compound_final_noun(
                                            haystack, &whole, &core, branch.structural_patterns(), resolver,
                                        )
                                    })
                            };
                            if !previous.is_empty()
                                && !matches!(previous, [plural] if plural.as_str() == "particle.plural")
                            {
                                return (whole.start == core.start || compound())
                                    && super::copula::nominal_tail_at(preceding, ending, haystack, whole.end);
                            }
                            (whole.start == core.start
                                || (!previous.is_empty() && compound())
                                || ((haystack[whole.start].is_ascii_digit()
                                    || is_numeric_unit_prefix(&haystack[whole.start..core.start]))
                                    && self.constraint_resolver.as_ref().is_some_and(|resolver| {
                                        context::normalized_token(haystack, whole.start..core.end)
                                            .is_some_and(|host| {
                                                resolver.has_numeric_unit_surface(&host)
                                            })
                                    }))
                                || self.constraint_resolver.as_ref().is_some_and(|resolver| {
                                    has_nominal_component_before_copula(
                                        haystack,
                                        &whole,
                                        &core,
                                        ending,
                                        branch.structural_patterns(),
                                        resolver,
                                    )
                                }))
                                && super::copula::nominal_tail_at(preceding, ending, haystack, whole.end)
                        })
                {
                    matched.consumed_bytes = subject_offset;
                    matched.rule_path.pop();
                }
                let consumed_bytes = match consumption_following {
                    Cow::Borrowed(_) => matched.consumed_bytes,
                    Cow::Owned(normalized) => {
                        map_normalized_prefix(following, normalized, matched.consumed_bytes)?
                    }
                };
                if consumed_name_suffix {
                    matched
                        .rule_path
                        .insert(0, RuleId::from("suffix.proper-name-i"));
                }
                (consumed_bytes, matched.rule_path)
            }
            CandidateConsumption::DirectParticleHost { rule_id } => {
                if requires_direct_particle_host(branch)
                    && !self.accepts_direct_particle(haystack, &hit.span, anchor, rule_id)
                {
                    return None;
                }
                (0, Vec::new())
            }
        };
        let token_end = hit.span.end.checked_add(consumed_bytes)?;
        if token_end > haystack.len() || !is_utf8_boundary(haystack, token_end) {
            return None;
        }
        let lacks_contracted_negative_auxiliary = match branch.consumption {
            CandidateConsumption::PredicateContinuation {
                continuation: kfind_morph::ContinuationState::Terminal,
                pos,
                ..
            } if boundary == BoundaryPolicy::Smart => {
                branch.origins.iter().any(is_bare_contracted_negative)
                    && !allows_following_negative_auxiliary(
                        &haystack[token_end..],
                        pos,
                        self.constraint_resolver.as_ref(),
                    )
            }
            _ => false,
        };
        if lacks_contracted_negative_auxiliary
            && branch.origins.iter().all(is_bare_contracted_negative)
        {
            return None;
        }
        if suffix_rules.last().is_some_and(|rule| match rule.as_str() {
            "ending.copula-ya"
            | "ending.copula-ge"
            | "ending.final-ge"
            | "ending.rhetorical-ryeogo" => !is_sentence_end_after(haystack, token_end),
            "ending.interrogative-ni" => {
                branch.boundary().require_right && !is_boundary_after(haystack, token_end)
            }
            _ => false,
        }) {
            return None;
        }
        let token = hit.span.start..token_end;
        let mut origins = match metadata {
            MatchMetadata::SpanOnly => Vec::new(),
            MatchMetadata::Provenance => extend_origins(
                &branch.origins,
                &suffix_rules,
                lacks_contracted_negative_auxiliary,
            ),
        };
        if super::ProofScope::active()
            && suffix_rules.last().is_some_and(|r| {
                matches!(
                    r.as_str(),
                    "structural.compound-verb" | "structural.ending-path"
                )
            })
            && let Some(resolver) = &self.constraint_resolver
            && let Ok(raw) = std::str::from_utf8(&haystack[token.clone()])
        {
            let link = context::normalize_token(anchor);
            let surface = context::normalize_token(raw);
            for origin in &mut origins {
                if !origin
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "ending.aoeo")
                    && !origin
                        .rule_path
                        .last()
                        .is_some_and(|rule| rule.as_str() == "structural.compound-verb")
                {
                    continue;
                }
                if let Some(rule) = origin.rule_path.last_mut() {
                    resolver.witness_compound(
                        rule,
                        &atom.analyses[usize::from(origin.analysis_index)].lemma,
                        &link,
                        &surface,
                    );
                }
            }
        }
        Some(ExecutedCandidate {
            anchor: hit.span.clone(),
            consumed: token.clone(),
            suffix_rules,
            verified: VerifiedSpan {
                core,
                token,
                origins,
            },
        })
    }

    fn vowel_connective_topic<'cache>(
        &self,
        haystack: &[u8],
        hit: &AnchorHit,
        pos: PredicatePos,
        connective: &str,
        topic_end: usize,
        cached: &'cache mut Option<context::VowelTopic>,
    ) -> Option<&'cache ParticleMatch> {
        if !is_boundary_before(haystack, hit.span.start) {
            return None;
        }
        let resolver = self.constraint_resolver.as_ref()?;
        let auxiliary = context::next_word(haystack, topic_end)?;
        if !resolver.has_vowel_auxiliary_inflection(&auxiliary, pos) {
            return None;
        }
        let topic =
            StructuralCache::vowel_topic(cached, resolver, &self.particle_verifier, connective)?;
        if topic.independent_nominal_head
            && context::previous_word_with_start(haystack, hit.span.start).is_some_and(
                |(start, previous)| {
                    std::str::from_utf8(&haystack[start..hit.span.start])
                        .is_ok_and(|left| !left.chars().any(is_syntax_line_break))
                        && (resolver.has_predicate_adnominal_analysis(&previous)
                            || resolver.has_whole_determiner(&previous))
                },
            )
        {
            return None;
        }
        Some(&topic.particle)
    }
}

fn stem_accepts_ending(
    pos: kfind_morph::PredicatePos,
    flags: kfind_morph::PredicateFlags,
    base_state: kfind_morph::ContinuationState,
    class: PredicateStemClass,
    anchor: &str,
    suffix: &str,
) -> bool {
    if suffix.is_empty() {
        return false;
    }
    // The dictionary suffix path must retain the past prefinal required by this ending.
    if suffix == "던들" && base_state != kfind_morph::ContinuationState::Past {
        return false;
    }
    // 표준국어대사전 104657. 높임을 포함하는 시로되는 별도 연쇄다.
    if suffix == "로되" && pos != kfind_morph::PredicatePos::Copula && anchor != "아니" {
        return false;
    }
    if matches!(
        base_state,
        kfind_morph::ContinuationState::Past | kfind_morph::ContinuationState::Future
    ) && suffix.starts_with("는다")
    {
        return false;
    }
    let Some(first) = suffix.chars().next() else {
        return false;
    };
    if kfind_morph::decompose_syllable(first).is_some_and(|syllable| syllable.choseong == 11) {
        return false;
    }
    if matches!(suffix.chars().next(), Some('이' | '인' | '일' | '임')) {
        return false;
    }
    if flags.contains(kfind_morph::PredicateFlags::NO_PLAIN_PRESENT_NEUN)
        && is_plain_present_neun_suffix(suffix)
    {
        return false;
    }
    if !pos.is_action()
        && ["거라", "고자", "느냐", "너라", "는다", "려", "자"]
            .iter()
            .any(|prefix| suffix.starts_with(prefix))
    {
        return false;
    }
    if rejects_unfused_report_connective(pos, base_state, suffix) {
        return false;
    }
    // 표준국어대사전 402166·405401·38175·72305. 사전 어간 뒤 현재
    // 동작의 감탄·평서 인용에는 -는- 또는 -ㄴ-이 필요하다.
    if pos.is_action()
        && matches!(
            base_state,
            kfind_morph::ContinuationState::Terminal | kfind_morph::ContinuationState::Eu
        )
        && matches!(suffix, "구나" | "군" | "군요" | "구먼" | "다고" | "다고요")
        // 상태 용언의 평서 인용과 진행 보조 용언의 감탄형(표준 72322).
        && !matches!(anchor, "있" | "없" | "계시")
    {
        return false;
    }
    let declarative_continuation = ["다면", "다며", "다면서", "다니", "다는데", "다지"]
        .iter()
        .any(|prefix| suffix.starts_with(prefix));
    if ((pos.is_action()
        && !matches!(
            base_state,
            kfind_morph::ContinuationState::Past | kfind_morph::ContinuationState::Future
        ))
        || flags.contains(kfind_morph::PredicateFlags::NO_DECLARATIVE_CONTINUATION))
        && declarative_continuation
    {
        return false;
    }
    if suffix.starts_with("너라") && !anchor.ends_with('오') {
        return false;
    }
    if class != PredicateStemClass::Consonant
        && matches!(suffix, "습니다" | "습니까" | "습디까" | "습디다")
    {
        return false;
    }
    if class == PredicateStemClass::Consonant
        && [
            "니", "니까", "니깐", "라", "며", "면서", "면", "려", "리", "세", "셔", "시", "십",
        ]
        .iter()
        .any(|prefix| suffix.starts_with(prefix))
    {
        return false;
    }
    if class == PredicateStemClass::Rieul
        && ["느", "는", "니", "세", "셔", "시", "십"]
            .iter()
            .any(|prefix| suffix.starts_with(prefix))
    {
        return false;
    }
    true
}

fn is_plain_present_neun_suffix(suffix: &str) -> bool {
    suffix == "는"
        || ["는데", "는지", "는걸", "는군", "는구나", "는구려", "는구먼"]
            .iter()
            .any(|prefix| suffix.starts_with(prefix))
}

fn ends_inside_normalized_syllable(anchor: &str, following: &str) -> bool {
    // A trailing jamo can still belong to the last syllable of the anchor.
    anchor
        .chars()
        .next_back()
        .zip(following.chars().next())
        .is_some_and(|(last, next)| unicode_normalization::char::compose(last, next).is_some())
}

fn requires_direct_particle_host(branch: &CandidateProgram) -> bool {
    let boundary = branch.boundary();
    !boundary.require_left && boundary.require_right
}

fn is_bare_contracted_negative(origin: &Origin) -> bool {
    matches!(origin.rule_path.as_slice(), [.., contraction, ending]
        if matches!(contraction.as_str(), "contraction.ha-ji" | "contraction.ha-ji-deletion")
            && ending.as_str() == "ending.connective-ji")
}

fn allows_following_negative_auxiliary(
    following: &[u8],
    pos: PredicatePos,
    resolver: Option<&ConstraintResolver>,
) -> bool {
    let prefix = valid_utf8_prefix(following);
    let ends_context = |character: char| {
        context::ends_adjacent_token_context(character)
            || matches!(character, '…' | '"' | '\'' | '“' | '”' | '‘' | '’')
    };
    let (clause, is_complete) = match prefix.find(ends_context) {
        Some(end) => (&prefix[..end], true),
        None => (prefix, prefix.len() == following.len()),
    };
    !is_complete
        || (clause.starts_with(|character| !crate::is_token_character(character))
            && clause
                .split(|character| !crate::is_token_character(character))
                .any(|word| {
                    if is_nfc(word) {
                        has_negative_auxiliary(word, pos, resolver)
                    } else {
                        let normalized: String = word.nfc().collect();
                        has_negative_auxiliary(&normalized, pos, resolver)
                    }
                }))
}

pub(super) fn has_negative_auxiliary(
    word: &str,
    host: kfind_morph::PredicatePos,
    resolver: Option<&ConstraintResolver>,
) -> bool {
    use kfind_morph::{ContinuationState, PredicatePos};
    let auxiliary_pos = if host.is_action() {
        PredicatePos::AuxiliaryVerb
    } else {
        PredicatePos::AuxiliaryAdjective
    };
    if matches_negative_auxiliary_inflection(word, auxiliary_pos) {
        return true;
    }
    let (anchor, state) = match word.chars().next() {
        Some('않') if word.starts_with("않았") => ("않았", ContinuationState::Past),
        Some('않') if word.starts_with("않아") => ("않아", ContinuationState::AOrEo),
        Some('않') => ("않", ContinuationState::StemEnding),
        Some('못') => match word.chars().nth(1) {
            Some('하') => ("못하", ContinuationState::StemEnding),
            Some('했') => ("못했", ContinuationState::Past),
            Some('해') => ("못해", ContinuationState::AOrEo),
            _ => return false,
        },
        Some('말') if host.is_action() => ("말", ContinuationState::StemEnding),
        _ => return false,
    };
    let suffix = &word[anchor.len()..];
    if auxiliary_pos == PredicatePos::AuxiliaryAdjective
        && state == ContinuationState::StemEnding
        && (suffix.starts_with("는다") || is_plain_present_neun_suffix(suffix))
    {
        return false;
    }
    let (anchor, suffix, state) = match (state, suffix.strip_prefix('는')) {
        (ContinuationState::StemEnding, Some(tail)) if tail.starts_with('데') => (
            &word[..anchor.len() + '는'.len_utf8()],
            tail,
            ContinuationState::NieunEnding,
        ),
        _ => (anchor, suffix, state),
    };
    (state == ContinuationState::AOrEo || !suffix.is_empty())
        && resolver.is_some_and(|resolver| {
            !resolver.has_subject_marked_nominal(word)
                && resolver.supports_ending_suffix_path(
                    word,
                    anchor.len(),
                    DEFAULT_LATTICE_NODE_LIMIT,
                )
        })
}

fn accepts_left_context(
    left_context: &CandidateLeftContext,
    haystack: &[u8],
    anchor_start: usize,
) -> bool {
    match left_context {
        CandidateLeftContext::Any => true,
        CandidateLeftContext::ContractedAfterVowel {
            uncontracted_prefix,
        } => {
            let Some(left_bytes) = haystack.get(..anchor_start) else {
                return false;
            };
            let left = valid_utf8_suffix(left_bytes);
            let normalized_left = left.nfc().collect::<String>();
            let normalized_prefix = uncontracted_prefix.nfc().collect::<String>();
            accepts_contracted_after_vowel(&normalized_left, &normalized_prefix)
        }
    }
}

fn accepts_contracted_after_vowel(left: &str, uncontracted_prefix: &str) -> bool {
    let Some(previous) = left.chars().next_back() else {
        return false;
    };
    if kfind_morph::has_final(previous) {
        return false;
    }

    left.strip_suffix(uncontracted_prefix)
        .and_then(|host| host.chars().next_back())
        .is_none_or(|host_final| !kfind_morph::has_final(host_final))
}

fn mapped_core(
    anchor_span: &Range<usize>,
    branch: &CandidateProgram,
    anchor: &str,
) -> Option<Range<usize>> {
    let length = match branch.core_mapping {
        CoreMapping::WholeAnchor => anchor.len(),
        CoreMapping::PrefixBytes(length) if branch.anchor.len() != anchor.len() => {
            map_normalized_prefix(anchor, std::str::from_utf8(&branch.anchor).ok()?, length)?
        }
        CoreMapping::PrefixBytes(length) => length,
    };
    if length == 0 || length > anchor.len() || !anchor.is_char_boundary(length) {
        return None;
    }
    Some(anchor_span.start..anchor_span.start + length)
}

fn map_normalized_prefix(
    original: &str,
    normalized: &str,
    normalized_bytes: usize,
) -> Option<usize> {
    if normalized_bytes == 0 {
        return Some(0);
    }
    let expected = normalized.get(..normalized_bytes)?;
    // Modern Hangul composes one syllable at a time. Locate the original
    // boundary in one pass; other scripts can reorder combining marks.
    let mut end = 0;
    for wanted in expected.chars() {
        let (next, composed, _) = super::mixed::syllable(original.as_bytes(), end)?;
        if !matches!(wanted, '가'..='힣' | '0'..='9') || composed != wanted {
            return original
                .char_indices()
                .map(|(start, character)| start + character.len_utf8())
                .find(|&end| original[..end].nfc().eq(expected.chars()));
        }
        end = next;
    }
    Some(end)
}

fn is_utf8_boundary(bytes: &[u8], at: usize) -> bool {
    at <= bytes.len() && (at == 0 || at == bytes.len() || bytes[at] & 0b1100_0000 != 0b1000_0000)
}

fn extend_origins(
    origins: &[Origin],
    suffix_rules: &[RuleId],
    lacks_contracted_negative_auxiliary: bool,
) -> Vec<Origin> {
    let mut extended = Vec::with_capacity(origins.len());
    for origin in origins {
        if lacks_contracted_negative_auxiliary && is_bare_contracted_negative(origin) {
            continue;
        }
        let mut rule_path = Vec::with_capacity(origin.rule_path.len() + suffix_rules.len());
        rule_path.extend_from_slice(&origin.rule_path);
        rule_path.extend_from_slice(suffix_rules);
        extended.push(Origin {
            analysis_index: origin.analysis_index,
            rule_path,
        });
    }
    extended.sort();
    extended.dedup();
    extended
}

fn continuation_nominal_host<'a>(rule_path: &[RuleId], consumed: &'a str) -> Option<&'a str> {
    let nominalized = matches!(
        rule_path.last().map(RuleId::as_str),
        Some("ending.nominalizer" | "ending.nominalizer-gi")
    );
    nominalized
        .then(|| {
            consumed
                .char_indices()
                .next_back()
                .map(|(start, _)| &consumed[start..])
        })
        .flatten()
}

pub(super) fn accepts_inanimate_host_particle(rules: &[RuleId]) -> bool {
    !rules.first().is_some_and(|rule| {
        matches!(
            rule.as_str(),
            "particle.dative"
                | "particle.dative.deoreo"
                | "particle.dative.bogo"
                | "particle.source.egeseo"
                | "particle.source.hanteseo"
                | "particle.subject.honorific"
                | "particle.vocative"
        )
    })
}

fn interrogative_particle_base(
    state: ContinuationState,
    rules: &[RuleId],
    consumed: &str,
) -> Option<(usize, usize)> {
    let ending_rules = rules
        .iter()
        .rposition(|rule| !rule.as_str().starts_with("particle."))
        .map_or(0, |index| index + 1);
    if ending_rules == 0 {
        return (state == ContinuationState::Interrogative).then_some((0, 0));
    }
    let ending_last = match rules[ending_rules - 1].as_str() {
        "ending.interrogative-nga" => '가',
        "ending.interrogative-nji" | "ending.doubt-rieulji" | "ending.doubt-rieulneunji" => '지',
        "ending.interrogative-nya" | "ending.interrogative-neunya" => '냐',
        _ => return None,
    };
    // Prefinals precede this syllable. Any consumed particles follow it.
    let base_end = if ending_rules == rules.len() {
        consumed.ends_with(ending_last).then_some(consumed.len())?
    } else {
        consumed.find(ending_last)? + ending_last.len_utf8()
    };
    Some((base_end, ending_rules))
}

impl MorphMatcher {
    fn has_adjacent_negative_connective(
        &self,
        haystack: &[u8],
        end: usize,
        pos: PredicatePos,
    ) -> bool {
        let Some(resolver) = self.constraint_resolver.as_ref() else {
            return false;
        };
        context::next_word_with_end(haystack, end).is_some_and(|(next_end, next)| {
            std::str::from_utf8(&haystack[end..next_end])
                .is_ok_and(|tail| !tail.chars().any(kfind_morph::is_syntax_line_break))
                && has_negative_auxiliary(&next, pos, Some(resolver))
                && bounded_surrounding_token_span(haystack, end..end, MAX_CONSUMPTION_BYTES)
                    .ok()
                    .and_then(|span| context::normalized_token(haystack, span))
                    .is_some_and(|host| {
                        resolver.has_negative_connective_host_with_particles(
                            &host,
                            &self.particle_verifier,
                        )
                    })
        })
    }
}
