use crate::structure::{BoundedTokenContext, ConstraintResolver};
use crate::{ParticleVerifier, PredicatePos};
use kfind_data::{ComponentPos as StructuralPos, ComponentResource, DataFinePos};
use std::ops::Range;
use std::sync::LazyLock;

pub(super) static PARTICLE_VERIFIER: LazyLock<ParticleVerifier> =
    LazyLock::new(ParticleVerifier::default);

pub(super) fn ends_in_vowel_connective_surface(text: &str) -> bool {
    use crate::hangul::{
        JONG_NONE, JUNG_A, JUNG_AE, JUNG_E, JUNG_EO, JUNG_WA, JUNG_WAE, JUNG_WEO, JUNG_YE,
        JUNG_YEO, decompose_syllable,
    };
    text.chars()
        .next_back()
        .and_then(decompose_syllable)
        .is_some_and(|syllable| {
            syllable.jongseong == JONG_NONE
                && matches!(
                    syllable.jungseong,
                    JUNG_A
                        | JUNG_AE
                        | JUNG_E
                        | JUNG_EO
                        | JUNG_WA
                        | JUNG_WAE
                        | JUNG_WEO
                        | JUNG_YE
                        | JUNG_YEO
                )
        })
}

/// 별도 EC 노드의 품사만으로는 붙여 쓴 -아/-어 결합을 증명할 수 없다.
pub(super) fn splits_prefixed_noun(resource: &ComponentResource, word: &str, prefix: &str) -> bool {
    let Some((split, _)) = prefix.char_indices().next_back() else {
        return false;
    };
    let (head, ending) = prefix.split_at(split);
    !head.is_empty()
        && !matches!(ending, "아" | "어" | "여" | "고")
        && word.ends_with(|last| {
            crate::decompose_syllable(last)
                .is_some_and(|s| s.jongseong == crate::hangul::JONG_NIEUN)
        })
        && has_exact_sequence(resource, head, &[StructuralPos::XPN])
        && has_exact_sequence(resource, &word[split..], &[StructuralPos::NNG])
        && has_exact_sequence(resource, prefix, &[StructuralPos::NNG])
        && has_exact_sequence(resource, head, &[StructuralPos::VV])
        && has_exact_sequence(resource, ending, &[StructuralPos::EC])
        && !has_exact_sequence(resource, prefix, &[StructuralPos::VV, StructuralPos::EC])
        && !ConstraintResolver::has_vowel_connective_compound_head(prefix)
        && !(ends_in_vowel_connective_surface(prefix)
            && has_exact_sequence(
                resource,
                &word[prefix.len()..],
                &[StructuralPos::VX, StructuralPos::ETM],
            ))
}

pub(super) fn is_unfusible_connective_syllable(surface: &str) -> bool {
    surface.chars().next().is_some_and(|character| {
        surface.len() == character.len_utf8() && crate::decompose_syllable(character).is_some()
    }) && !ends_in_vowel_connective_surface(surface)
}

pub(super) fn has_grammatical_particle_chain(host: &str, particle: &str) -> bool {
    PARTICLE_VERIFIER.verify_exact(host, particle).is_some()
}

pub(super) fn has_auxiliary_particle_chain(host: &str, particle: &str) -> bool {
    PARTICLE_VERIFIER
        .verify_auxiliary_exact(host, particle)
        .is_some()
}

#[cfg(any(test, feature = "syntax-diagnostics"))]
pub(super) fn has_verified_genitive(host: &str, tail: &str) -> bool {
    PARTICLE_VERIFIER.verify_exact(host, tail).is_some_and(|matched| {
        matches!(matched.rule_path.as_slice(), [rule] if rule.as_str() == "particle.genitive")
    })
}

pub(super) fn predicate_pos_matches(actual: &str, expected: PredicatePos) -> bool {
    match expected {
        PredicatePos::Verb => actual == "VV",
        PredicatePos::Adjective => matches!(actual, "VA" | "VCN"),
        PredicatePos::AuxiliaryVerb | PredicatePos::AuxiliaryAdjective => actual == "VX",
        PredicatePos::Copula => actual == "VCP",
    }
}

pub(super) fn structural_predicate_pos_matches(
    actual: StructuralPos,
    expected: PredicatePos,
) -> bool {
    match expected {
        PredicatePos::Verb => actual == StructuralPos::VV,
        PredicatePos::Adjective => matches!(actual, StructuralPos::VA | StructuralPos::VCN),
        PredicatePos::AuxiliaryVerb | PredicatePos::AuxiliaryAdjective => {
            actual == StructuralPos::VX
        }
        PredicatePos::Copula => actual == StructuralPos::VCP,
    }
}
#[derive(Clone, Debug)]
pub(super) struct NumericUnitPath {
    pub(super) unit: Range<usize>,
    pub(super) tail: Option<NumericTail>,
}

#[derive(Clone, Debug)]
pub(super) enum NumericTail {
    Dependent(Range<usize>),
    Suffix { end: usize },
}

impl NumericUnitPath {
    pub(super) fn nominal_end(&self) -> usize {
        match &self.tail {
            Some(NumericTail::Dependent(span)) => span.end,
            Some(NumericTail::Suffix { end }) => *end,
            None => self.unit.end,
        }
    }
}

const CALENDAR_UNIT_SUFFIXES: &[(&str, &[&str])] =
    include!("../../../../data/rules/nikl-calendar-unit-suffixes.rs");

pub(super) fn spaced_calendar_path(
    resource: &ComponentResource,
    context: BoundedTokenContext<'_>,
) -> Option<NumericUnitPath> {
    let previous = context.previous?;
    let text = context.current;
    if previous.is_empty()
        || !CALENDAR_UNIT_SUFFIXES.iter().any(|&(suffix, units)| {
            units.iter().any(|unit| {
                text.strip_prefix(unit)
                    .is_some_and(|tail| tail.starts_with(suffix))
            })
        })
        || !(previous.bytes().all(|b| b.is_ascii_digit())
            || has_exact_fine_pos(resource, previous, |pos| pos == DataFinePos::Nr)
            || ConstraintResolver::is_mixed_cardinal(previous))
    {
        return None;
    }
    let path = numeric_unit_path_at(resource, text, 0)?;
    // '일생'처럼 독립 명사로도 성립하는 구간은 그대로 검증한다.
    (matches!(path.tail, Some(NumericTail::Suffix { .. }))
        && !has_exact_fine_pos(
            resource,
            &text[..path.nominal_end()],
            DataFinePos::is_nominal,
        ))
    .then_some(path)
}

pub(super) fn numeric_unit_path(
    resource: &ComponentResource,
    text: &str,
) -> Option<NumericUnitPath> {
    let numeric_end = text.bytes().take_while(u8::is_ascii_digit).count();
    if numeric_end == 0 || numeric_end == text.len() {
        return None;
    }
    numeric_unit_path_at(resource, text, numeric_end)
}

pub(super) fn numeric_unit_path_at(
    resource: &ComponentResource,
    text: &str,
    numeric_end: usize,
) -> Option<NumericUnitPath> {
    let mut selected = None;
    resource.common_prefix_positions(&text.as_bytes()[numeric_end..], |unit_length, positions| {
        if !matches!(
            positions,
            [StructuralPos::NNB | StructuralPos::NNBC | StructuralPos::NR]
        ) {
            return;
        }
        let unit_end = numeric_end + unit_length;
        let numeral = positions == [StructuralPos::NR];
        let particle_tail =
            complete_suffix(resource, &text[unit_end..], StructuralPos::is_particle);
        if particle_tail {
            select_numeric_unit_path(
                &mut selected,
                NumericUnitPath {
                    unit: numeric_end..unit_end,
                    tail: None,
                },
            );
        }
        resource.common_prefix_positions(&text.as_bytes()[unit_end..], |tail_length, positions| {
            let tail_end = unit_end + tail_length;
            let calendar_suffix = positions == [StructuralPos::XSN];
            if calendar_suffix {
                if !CALENDAR_UNIT_SUFFIXES.iter().any(|&(suffix, units)| {
                    suffix == &text[unit_end..tail_end]
                        && units.contains(&&text[numeric_end..unit_end])
                        && closes_nominal_suffix(suffix, &text[tail_end..])
                }) {
                    return;
                }
            } else if !matches!(positions, [StructuralPos::NNB | StructuralPos::NNBC])
                || !complete_suffix(resource, &text[tail_end..], StructuralPos::is_particle)
            {
                return;
            }
            let (unit, tail) =
                if ConstraintResolver::is_dictionary_numeric_unit(&text[numeric_end..tail_end]) {
                    (numeric_end..tail_end, None)
                } else if calendar_suffix {
                    (
                        numeric_end..unit_end,
                        Some(NumericTail::Suffix { end: tail_end }),
                    )
                } else {
                    // 단위나 수사는 ‘데’ 앞의 관형형을 만들지 않는다.
                    // 주격과 겹치는 ‘이’에는 수사열 분석도 있으므로 따로 확인한다.
                    if particle_tail
                        && positions == [StructuralPos::NNB]
                        && PARTICLE_VERIFIER
                            .verify_exact(&text[numeric_end..unit_end], &text[unit_end..])
                            .is_some_and(|matched| match matched.rule_path.as_slice() {
                                [rule] if rule.as_str() == "particle.subject" => {
                                    !numeral && tail_end == text.len()
                                }
                                [rule, ..] if rule.as_str() == "particle.locative" => {
                                    tail_end == text.len()
                                        || PARTICLE_VERIFIER
                                            .verify_exact(
                                                &text[numeric_end..unit_end],
                                                &text[unit_end..tail_end],
                                            )
                                            .is_some_and(|prefix| {
                                                prefix.rule_path == matched.rule_path[..1]
                                            })
                                }
                                _ => false,
                            })
                    {
                        return;
                    }
                    (
                        numeric_end..unit_end,
                        Some(NumericTail::Dependent(unit_end..tail_end)),
                    )
                };
            select_numeric_unit_path(&mut selected, NumericUnitPath { unit, tail });
        });
    });
    selected
}

fn select_numeric_unit_path(selected: &mut Option<NumericUnitPath>, candidate: NumericUnitPath) {
    let rank = |path: &NumericUnitPath| {
        (
            path.nominal_end(),
            path.unit.end,
            matches!(path.tail, Some(NumericTail::Dependent(_))),
        )
    };
    if selected
        .as_ref()
        .is_none_or(|current| rank(&candidate) > rank(current))
    {
        *selected = Some(candidate);
    }
}

pub(super) fn closes_nominal_suffix(suffix: &str, rest: &str) -> bool {
    rest.is_empty()
        || has_grammatical_particle_chain(suffix, rest)
        || suffix
            .chars()
            .next_back()
            .is_some_and(|last| crate::verify_copula_surface_after_nominal(last, rest))
}

pub(super) fn calendar_suffix(resource: &ComponentResource, unit: &str, following: &str) -> bool {
    CALENDAR_UNIT_SUFFIXES.iter().any(|&(suffix, units)| {
        units.contains(&unit)
            && following.strip_prefix(suffix).is_some_and(|rest| {
                has_exact_sequence(resource, suffix, &[StructuralPos::XSN])
                    && closes_nominal_suffix(suffix, rest)
            })
    })
}

pub(super) fn calendar_chain_last_unit(
    text: &str,
    target: Option<Range<usize>>,
) -> Option<Range<usize>> {
    const UNITS: [char; 6] = ['년', '월', '일', '시', '분', '초'];
    let mut end = 0;
    let mut next_rank = 0;
    let mut matched = target.is_none();
    let mut count = 0;
    let mut unit = 0..0;
    while text.as_bytes().get(end).is_some_and(u8::is_ascii_digit) {
        let number = text.as_bytes()[end..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let start = end + number;
        let character = text[start..].chars().next()?;
        let rank = UNITS[next_rank..]
            .iter()
            .position(|&item| item == character)?;
        next_rank += rank + 1;
        end = start + character.len_utf8();
        unit = start..end;
        matched |= target.as_ref() == Some(&unit);
        count += 1;
    }
    (count > 1 && matched).then_some(unit)
}

pub(super) fn adnominal_before_auxiliary(resource: &ComponentResource, host: &str) -> bool {
    use crate::hangul::{
        JONG_DIGEUT, JONG_NONE, JONG_RIEUL, JONG_SIOT, decompose_syllable, replace_last_final,
    };
    const IRREGULAR: &[&str] = include!(concat!(env!("OUT_DIR"), "/irregular_adnominals.rs"));
    if let Some(stem) = host.strip_suffix(['은', '을'])
        && let Some(last) = stem.chars().next_back().and_then(decompose_syllable)
        && matches!(last.jongseong, JONG_NONE | JONG_RIEUL)
        && let Some(base) = replace_last_final(
            stem,
            if last.jongseong == JONG_NONE {
                JONG_SIOT
            } else {
                JONG_DIGEUT
            },
        )
        && IRREGULAR.binary_search(&base.as_str()).is_ok()
    {
        return true;
    }
    let adnominal = |pos| pos == StructuralPos::ETM;
    let mut matched = false;
    resource.common_prefix_positions(host.as_bytes(), |len, tags| {
        let Some((&pos, endings)) = tags.split_first() else {
            return;
        };
        if matched {
            return;
        }
        let (stem, tail) = host.split_at(len);
        if matches!(tags, [StructuralPos::NNG | StructuralPos::XR]) {
            // 어미만 남은 경계는 명사·어근에 붙은 용언 접미사의 근거가 되지 않는다.
            matched = !matches!(tail, "는" | "은" | "을" | "던")
                && predicate_inflected_path(
                    resource,
                    tail,
                    |p| matches!(p, StructuralPos::XSV | StructuralPos::XSA),
                    adnominal,
                );
            return;
        }
        if !pos.is_predicate_tag() || pos == StructuralPos::VCP {
            return;
        }
        // 독립된 -은과 -을은 받침 또는 불규칙 어간이 필요하다.
        if matches!(tail, "은" | "을")
            && stem
                .chars()
                .next_back()
                .and_then(decompose_syllable)
                .is_some_and(|s| matches!(s.jongseong, JONG_NONE | JONG_RIEUL))
        {
            return;
        }
        if tail == "는"
            && pos == StructuralPos::VA
            && endings.is_empty()
            && !crate::predicate::allows_regular_adnominal_neun(
                &format!("{stem}다"),
                PredicatePos::Adjective,
                stem,
            )
        {
            return;
        }
        matched = complete_inflected_ending(resource, host, len, endings, adnominal);
    });
    matched
        || host.char_indices().skip(1).any(|(split, _)| {
            let (base, rest) = host.split_at(split);
            // '학생인 양하며'(한국어기초사전 67249). 성분 사전의 은·는에도
            // VCP+ETM 표지가 있으므로 실제 지정사 활용과 대조한다.
            has_exact_sequence(resource, rest, &[StructuralPos::VCP, StructuralPos::ETM])
                && base.chars().next_back().is_some_and(|last| {
                    crate::verify_copula_ending_after_nominal(last, rest, |rule| {
                        matches!(
                            rule.as_str(),
                            "ending.past-adnominal"
                                | "ending.future-adnominal"
                                | "ending.present-adnominal"
                        )
                    })
                })
                && complete_nominal_host(resource, base)
        })
}

pub(super) fn complete_predicate_adnominal_path(resource: &ComponentResource, text: &str) -> bool {
    predicate_inflected_path(resource, text, StructuralPos::is_predicate_tag, |pos| {
        pos == StructuralPos::ETM
    })
}

pub(super) fn complete_past_verbal_adnominal_path(
    resource: &ComponentResource,
    text: &str,
) -> bool {
    if text.ends_with('는')
        || !text
            .chars()
            .next_back()
            .and_then(crate::hangul::decompose_syllable)
            .is_some_and(|syllable| syllable.jongseong == crate::hangul::JONG_NIEUN)
    {
        return false;
    }
    let adnominal = |pos| pos == StructuralPos::ETM;
    predicate_inflected_path(
        resource,
        text,
        |pos| matches!(pos, StructuralPos::VV | StructuralPos::VX),
        adnominal,
    ) || derived_inflected_path(resource, text, |pos| pos == StructuralPos::XSV, adnominal)
}

pub(super) fn predicate_inflected_path(
    resource: &ComponentResource,
    text: &str,
    accepts_stem: impl Fn(StructuralPos) -> bool,
    accepts_ending: impl Fn(StructuralPos) -> bool,
) -> bool {
    let mut matched = false;
    resource.common_prefix_positions(text.as_bytes(), |length, positions| {
        let Some((&predicate, endings)) = positions.split_first() else {
            return;
        };
        if matched || !accepts_stem(predicate) {
            return;
        }
        matched = complete_inflected_ending(resource, text, length, endings, &accepts_ending);
    });
    matched
}

pub(super) fn complete_derived_adnominal_path(resource: &ComponentResource, text: &str) -> bool {
    derived_inflected_path(resource, text, |_| true, |pos| pos == StructuralPos::ETM)
}

pub(super) fn complete_connective_path(resource: &ComponentResource, text: &str) -> bool {
    let connective = |pos| pos == StructuralPos::EC;
    predicate_inflected_path(resource, text, StructuralPos::is_predicate_tag, connective)
        || derived_inflected_path(resource, text, |_| true, connective)
}

pub(super) fn complete_interrogative_ji_path(resource: &ComponentResource, text: &str) -> bool {
    let ending = |pos| matches!(pos, StructuralPos::EC | StructuralPos::EF);
    predicate_inflected_path(resource, text, StructuralPos::is_predicate_tag, ending)
        || derived_inflected_path(resource, text, |_| true, ending)
}

pub(super) fn derived_inflected_path(
    resource: &ComponentResource,
    text: &str,
    accepts_derivation: impl Fn(StructuralPos) -> bool,
    accepts_ending: impl Fn(StructuralPos) -> bool,
) -> bool {
    derived_predicate_path(resource, text, |derivation, endings, tail| {
        accepts_derivation(derivation)
            && complete_inflected_ending(
                resource,
                text,
                text.len() - tail.len(),
                endings,
                &accepts_ending,
            )
    })
}

pub(super) fn derived_predicate_path(
    resource: &ComponentResource,
    text: &str,
    accepts: impl Fn(StructuralPos, &[StructuralPos], &str) -> bool,
) -> bool {
    let mut matched = false;
    resource.common_prefix_positions(text.as_bytes(), |root_end, root| {
        if matched || !matches!(root, [StructuralPos::NNG | StructuralPos::XR]) {
            return;
        }
        let suffix = &text[root_end..];
        resource.common_prefix_positions(suffix.as_bytes(), |end, positions| {
            let [
                derivation @ (StructuralPos::XSV | StructuralPos::XSA),
                endings @ ..,
            ] = positions
            else {
                return;
            };
            matched |= accepts(*derivation, endings, &suffix[end..]);
        });
    });
    matched
}

pub(super) fn adjective_adnominal_path(resource: &ComponentResource, text: &str) -> bool {
    let adnominal = |pos| pos == StructuralPos::ETM;
    predicate_inflected_path(resource, text, |pos| pos == StructuralPos::VA, adnominal)
        || derived_inflected_path(resource, text, |pos| pos == StructuralPos::XSA, adnominal)
}

pub(super) fn complete_modifier_prefix(resource: &ComponentResource, text: &str) -> bool {
    let independent_stem = |pos: StructuralPos| pos.is_predicate_tag() && pos != StructuralPos::VCP;
    let connective = |pos| pos == StructuralPos::EC;
    let has_connective = |surface: &str| {
        predicate_inflected_path(resource, surface, independent_stem, connective)
            || derived_inflected_path(resource, surface, |_| true, connective)
    };
    let has_adnominal = |surface| {
        predicate_inflected_path(resource, surface, independent_stem, |pos| {
            pos == StructuralPos::ETM
        }) || complete_derived_adnominal_path(resource, surface)
    };
    has_adnominal(text)
        || has_connective(text)
        || text.char_indices().skip(1).any(|(boundary, _)| {
            has_connective(&text[..boundary]) && has_adnominal(&text[boundary..])
        })
}

pub(super) fn complete_inflected_ending(
    resource: &ComponentResource,
    text: &str,
    prefix_end: usize,
    endings: &[StructuralPos],
    accepts: impl Fn(StructuralPos) -> bool,
) -> bool {
    let suffix = &text[prefix_end..];
    let is_complete =
        |positions: &[StructuralPos]| terminal_ending_position(positions).is_some_and(&accepts);
    if suffix.is_empty() {
        return is_complete(endings);
    }
    endings.iter().all(|pos| *pos == StructuralPos::EP)
        && suffix.char_indices().any(|(split, _)| {
            let tail = &suffix[split..];
            let mut complete = false;
            resource.common_prefix_positions(tail.as_bytes(), |length, positions| {
                complete |= length == tail.len()
                    && is_complete(positions)
                    && separate_terminal_ending_allowed(
                        resource,
                        &text[..prefix_end + split],
                        tail,
                        positions,
                    );
            });
            complete
                && (split == 0
                    || complete_suffix(resource, &suffix[..split], |pos| pos == StructuralPos::EP))
        })
}

pub(super) fn terminal_ending_position(positions: &[StructuralPos]) -> Option<StructuralPos> {
    let (&last, prefinals) = positions.split_last()?;
    (last.is_ending()
        && last != StructuralPos::EP
        && prefinals.iter().all(|&pos| pos == StructuralPos::EP))
    .then_some(last)
}

pub(super) fn is_standalone_prefinal(tail: &str, positions: &[StructuralPos]) -> bool {
    // The source lists these standalone prefinals as clause endings too.
    matches!(positions, [StructuralPos::EF | StructuralPos::EC])
        && matches!(tail, "시" | "으시" | "았" | "었" | "였" | "겠")
}

pub(super) fn separate_terminal_ending_allowed(
    resource: &ComponentResource,
    host: &str,
    tail: &str,
    positions: &[StructuralPos],
) -> bool {
    match (tail, positions) {
        ("을", [StructuralPos::ETM]) => supports_separate_adnominal_eul(resource, host),
        _ => !is_standalone_prefinal(tail, positions),
    }
}

fn supports_separate_adnominal_eul(resource: &ComponentResource, stem: &str) -> bool {
    use crate::hangul::{
        JONG_DIGEUT, JONG_NONE, JONG_RIEUL, JONG_SIOT, decompose_syllable, replace_last_final,
    };

    let Some(tail) = stem.chars().next_back().and_then(decompose_syllable) else {
        return true;
    };
    let uninflected_final = match tail.jongseong {
        JONG_NONE => JONG_SIOT,
        JONG_RIEUL => JONG_DIGEUT,
        _ => return true,
    };
    // A separately indexed -을 after these surfaces needs a possible irregular stem.
    replace_last_final(stem, uninflected_final).is_some_and(|base| {
        exact_analysis_starts_with_pos(resource, &base, StructuralPos::is_predicate_tag)
    })
}

pub(super) fn exact_analysis_starts_with_pos(
    resource: &ComponentResource,
    text: &str,
    accepts: impl Fn(StructuralPos) -> bool,
) -> bool {
    let mut matched = false;
    resource.exact_positions(text.as_bytes(), |positions| {
        matched |= positions.first().copied().is_some_and(&accepts);
    });
    matched
}

pub(super) fn complete_ha_predicate_path(resource: &ComponentResource, text: &str) -> bool {
    ["하", "해", "했"].into_iter().any(|surface| {
        text.starts_with(surface)
            && exact_analysis_starts_with_pos(resource, surface, |pos| pos == StructuralPos::VV)
            && complete_suffix(resource, &text[surface.len()..], StructuralPos::is_ending)
    })
}

pub(super) fn has_copular_adnominal_split(resource: &ComponentResource, current: &str) -> bool {
    current
        .char_indices()
        .map(|(offset, _)| offset)
        .skip(1)
        .any(|split| {
            has_exact_sequence(
                resource,
                &current[split..],
                &[StructuralPos::VCP, StructuralPos::ETM],
            ) && complete_nominal_host(resource, &current[..split])
        })
}

pub(super) fn copular_frame(
    resource: &ComponentResource,
    context: BoundedTokenContext<'_>,
) -> Option<(Range<usize>, Range<usize>)> {
    let previous = context.previous?;
    let next = context.next?;
    if !complete_pos_sequence(resource, previous, &[StructuralPos::VCN, StructuralPos::EC])
        || !starts_with_pos(resource, next, |pos| {
            matches!(pos, StructuralPos::NNB | StructuralPos::NNBC)
        })
    {
        return None;
    }
    let split = unique_copular_split(resource, context.current)?;
    // A particle-marked nominal or a connective can precede an adnominal
    // clause even when the same token has a VCN + EC segmentation.
    let verb = |pos| matches!(pos, StructuralPos::VV | StructuralPos::VX);
    if !crate::verify_copula_surface_after_nominal(
        context.current[..split].chars().next_back()?,
        &context.current[split..],
    ) && predicate_inflected_path(resource, context.current, verb, |pos| {
        pos == StructuralPos::ETM
    }) && (previous
        .strip_suffix(['아', '어', '여'])
        .is_some_and(|stem| {
            has_exact_sequence(resource, stem, &[StructuralPos::VV])
                && has_exact_sequence(resource, &previous[stem.len()..], &[StructuralPos::EC])
        })
        || complete_nominal_particle_host_with(resource, previous, has_grammatical_particle_chain)
            .is_some())
    {
        return None;
    }
    Some((0..split, split..context.current.len()))
}

fn unique_copular_split(resource: &ComponentResource, current: &str) -> Option<usize> {
    let mut matches = current
        .char_indices()
        .map(|(offset, _)| offset)
        .skip(1)
        .filter(|&split| {
            has_exact_fine_pos(resource, &current[..split], DataFinePos::is_nominal)
                && (has_exact_sequence(resource, &current[split..], &[StructuralPos::VCP])
                    || has_exact_sequence(
                        resource,
                        &current[split..],
                        &[StructuralPos::VCP, StructuralPos::ETM],
                    ))
        });
    let split = matches.next()?;
    matches.next().is_none().then_some(split)
}

pub(super) fn nominal_particle_hosts(
    resource: &ComponentResource,
    current: &str,
) -> Vec<Range<usize>> {
    current
        .char_indices()
        .map(|(offset, _)| offset)
        .skip(1)
        .filter(|&split| {
            has_exact_fine_pos(resource, &current[..split], DataFinePos::is_nominal)
                && complete_suffix(resource, &current[split..], StructuralPos::is_particle)
        })
        .map(|end| 0..end)
        .collect()
}

pub(super) fn complete_nominal_particle_host(
    resource: &ComponentResource,
    current: &str,
) -> Option<Range<usize>> {
    complete_nominal_particle_host_with(resource, current, |_, _| true)
}

pub(super) fn complete_nominal_particle_host_with(
    resource: &ComponentResource,
    current: &str,
    accepts: impl Fn(&str, &str) -> bool,
) -> Option<Range<usize>> {
    current
        .char_indices()
        .map(|(offset, _)| offset)
        .skip(1)
        .filter(|&split| {
            let (host, particle) = current.split_at(split);
            complete_nominal_host(resource, host)
                && complete_suffix(resource, particle, StructuralPos::is_particle)
                && accepts(host, particle)
        })
        .max()
        .map(|end| 0..end)
}

pub(super) fn has_complete_object_phrase(resource: &ComponentResource, text: &str) -> bool {
    let Some(host) = text.strip_suffix(['을', '를']) else {
        return false;
    };
    let marker = &text[host.len()..];
    !host.is_empty()
        && !PARTICLE_VERIFIER.violates_single_allomorph(host, marker)
        && (has_exact_fine_pos(resource, host, DataFinePos::is_nominal)
            || complete_nominal_host(resource, host))
        && has_exact_sequence(resource, marker, &[StructuralPos::JKO])
}

pub(super) fn complete_nominal_host(resource: &ComponentResource, text: &str) -> bool {
    nominal_host_path(resource, text, false)
}

pub(super) fn case_particle_host(resource: &ComponentResource, text: &str) -> bool {
    nominal_host_path(resource, text, true)
}

fn nominal_host_path(resource: &ComponentResource, text: &str, allow_alphanumeric: bool) -> bool {
    let mut visited = vec![[false; 2]; text.len() + 1];
    let mut pending = vec![(0, false)];
    while let Some((start, has_nominal)) = pending.pop() {
        if start == text.len() {
            if has_nominal {
                return true;
            }
            continue;
        }
        if allow_alphanumeric && text.as_bytes()[start].is_ascii_alphanumeric() {
            let length = text[start..]
                .bytes()
                .take_while(u8::is_ascii_alphanumeric)
                .count();
            let end = start + length;
            if !visited[end][1] {
                visited[end][1] = true;
                pending.push((end, true));
            }
        }
        resource.common_prefix_positions(&text.as_bytes()[start..], |length, positions| {
            if length == 0 || start + length > text.len() {
                return;
            }
            let mut next_has_nominal = has_nominal;
            let valid = positions.iter().all(|&pos| {
                if pos.is_nominal()
                    || (allow_alphanumeric
                        && pos == StructuralPos::NNBC
                        && text[..start].ends_with(|ch: char| ch.is_ascii_digit()))
                {
                    next_has_nominal = true;
                    true
                } else {
                    matches!(
                        pos,
                        StructuralPos::XPN | StructuralPos::XSN | StructuralPos::XR
                    )
                }
            });
            let end = start + length;
            let state = usize::from(next_has_nominal);
            if valid && !visited[end][state] {
                visited[end][state] = true;
                pending.push((end, next_has_nominal));
            }
        });
    }
    false
}

pub(super) fn complete_suffix(
    resource: &ComponentResource,
    suffix: &str,
    accepts: impl Copy + Fn(StructuralPos) -> bool,
) -> bool {
    let mut reachable = vec![false; suffix.len() + 1];
    reachable[0] = true;
    for start in 0..suffix.len() {
        if !reachable[start] {
            continue;
        }
        resource.common_prefix_positions(&suffix.as_bytes()[start..], |length, positions| {
            let Some(end) = start
                .checked_add(length)
                .filter(|&end| length > 0 && end <= suffix.len())
            else {
                return;
            };
            if positions.iter().copied().all(accepts) {
                reachable[end] = true;
            }
        });
    }
    reachable[suffix.len()]
}

pub(super) fn complete_dependent_noun_particle_suffix(
    resource: &ComponentResource,
    suffix: &str,
    node_limit: usize,
) -> bool {
    let mut visited = vec![[false; 3]; suffix.len() + 1];
    let mut pending = vec![(0, 0_usize)];
    let mut nodes = 0;
    while let Some((start, state)) = pending.pop() {
        if nodes > node_limit {
            return false;
        }
        if start == suffix.len() {
            if state == 2 {
                return true;
            }
            continue;
        }
        resource.common_prefix_positions(&suffix.as_bytes()[start..], |length, positions| {
            if length == 0 || start + length > suffix.len() {
                return;
            }
            nodes += 1;
            let mut next_state = state;
            let valid = positions.iter().copied().all(|position| match next_state {
                0 if matches!(position, StructuralPos::NNB | StructuralPos::NNBC) => {
                    next_state = 1;
                    true
                }
                1 | 2 if position.is_particle() => {
                    next_state = 2;
                    true
                }
                _ => false,
            });
            let end = start + length;
            if valid && !visited[end][next_state] {
                visited[end][next_state] = true;
                pending.push((end, next_state));
            }
        });
    }
    false
}

pub(super) fn has_exact_fine_pos(
    resource: &ComponentResource,
    text: &str,
    accepts: impl Fn(DataFinePos) -> bool,
) -> bool {
    let mut matched = false;
    resource.exact_positions(text.as_bytes(), |positions| {
        matched |= match positions {
            [position] => position.fine_pos().is_some_and(&accepts),
            _ => false,
        };
    });
    matched
}

pub(super) fn has_exact_sequence(
    resource: &ComponentResource,
    text: &str,
    expected: &[StructuralPos],
) -> bool {
    let mut matched = false;
    resource.exact_positions(text.as_bytes(), |positions| {
        matched |= positions == expected;
    });
    matched
}

fn complete_pos_sequence(
    resource: &ComponentResource,
    text: &str,
    expected: &[StructuralPos],
) -> bool {
    if text.is_empty() || expected.is_empty() {
        return text.is_empty() && expected.is_empty();
    }
    let mut next = Vec::new();
    resource.common_prefix_positions(text.as_bytes(), |length, positions| {
        if length > 0 && expected.starts_with(positions) {
            next.push((length, positions.len()));
        }
    });
    next.into_iter().any(|(length, consumed)| {
        complete_pos_sequence(resource, &text[length..], &expected[consumed..])
    })
}

fn starts_with_pos(
    resource: &ComponentResource,
    text: &str,
    accepts: impl Fn(StructuralPos) -> bool,
) -> bool {
    let mut matched = false;
    resource.common_prefix_positions(text.as_bytes(), |_, positions| {
        matched |= positions.first().copied().is_some_and(&accepts);
    });
    matched
}

pub(super) fn complete_dependent_phrase(resource: &ComponentResource, text: &str) -> bool {
    let mut matched = false;
    resource.common_prefix_positions(text.as_bytes(), |length, positions| {
        if let [StructuralPos::NNB | StructuralPos::NNBC, particles @ ..] = positions {
            let (host, tail) = text.split_at(length);
            // A resource may encode the dependent noun and particles in one edge.
            matched |= particles.iter().all(|pos| pos.is_particle())
                && (tail.is_empty()
                    || if particles.is_empty() {
                        has_grammatical_particle_chain(host, tail)
                    } else {
                        has_auxiliary_particle_chain(host, tail)
                    });
        }
    });
    matched
}
