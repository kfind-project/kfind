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

mod internal;
mod junction;
mod modifier;
mod nominal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LocalConstraint {
    CopulaAttachment,
    TerminalEndingBoundary,
    AdnominalParticleAttachment,
    AdnominalCopulaAttachment,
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
    NominalWithoutSipdaHost,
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
            adnominal_attachment_violation(haystack, &candidate.consumed, particles)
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
        _ if is_adnominal(rule) => adnominal_tail,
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

fn adnominal_attachment_violation(
    haystack: &[u8],
    consumed: &Range<usize>,
    particles: &ParticleVerifier,
) -> Option<(LocalConstraint, usize)> {
    let token =
        bounded_surrounding_token_span(haystack, consumed.clone(), MAX_CONSUMPTION_BYTES).ok()?;
    if consumed.end >= token.end {
        return None;
    }
    let host = context::normalized_token(haystack, consumed.clone())?;
    let suffix = context::normalized_token(haystack, consumed.end..token.end)?;
    // 표준 462343. 관형형은 지정사의 체언이 될 수 없고, 이가 의존 명사라면
    // 그 뒤에 선어말 어미 -었-을 직접 붙일 수도 없다.
    if suffix.starts_with("이었")
        && kfind_morph::verify_copula_surface_after_nominal(host.chars().next_back()?, &suffix)
    {
        return Some((LocalConstraint::AdnominalCopulaAttachment, token.end));
    }
    particles.verify_exact(&host, &suffix)?;
    Some((LocalConstraint::AdnominalParticleAttachment, token.end))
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
    let evidence = preceding_clause(haystack, start)?;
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

pub(super) fn preceding_clause(haystack: &[u8], start: usize) -> Option<Range<usize>> {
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
    if let Some(violation) =
        modifier::ending_violation(haystack, candidate, branch, resolver, particles, ends_token)
            .or_else(|| {
                junction::boundary_violation(haystack, candidate, branch, resolver, ends_token)
            })
            .or_else(|| {
                internal::stem_violation(
                    haystack, candidate, branch, atom, resolver, particles, ends_token,
                )
            })
    {
        return CompetitionAssessment::Violated(violation);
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
    all_surface_lemmas(branch, atom, |surface| surface == lemma)
}

fn all_surface_lemmas(
    branch: &CandidateProgram,
    atom: &AtomPlan,
    accepts: impl Fn(&str) -> bool,
) -> bool {
    !branch.origins.is_empty()
        && branch.origins.iter().all(|origin| {
            let analysis = &atom.analyses[usize::from(origin.analysis_index)];
            if let kfind_query::Morphology::Predicate(entry) = &analysis.morphology
                && !entry.derivations.is_empty()
                && origin
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == kfind_data::DICTIONARY_VOICE_DERIVATION_RULE_ID)
            {
                // 같은 출처에 결과가 여러 개면 그 모두에서 성립하는 제약만 적용한다.
                return entry.derivations.iter().all(|d| accepts(&d.target_lemma));
            }
            accepts(&analysis.lemma)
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
