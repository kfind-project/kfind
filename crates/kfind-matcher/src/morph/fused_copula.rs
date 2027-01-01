use std::borrow::Cow;
use std::iter::Peekable;

use kfind_data::{COPULA_RA_SUFFIXES, COPULA_RAN, COPULA_REPORTING_AND_RO_ENDINGS};
use kfind_morph::hangul::{JONG_BIEUP, JONG_NIEUN, JONG_RIEUL};
use kfind_morph::{
    ConstraintResolver, decompose_syllable, drop_final, is_omitted_copula_ending,
    replace_last_final, starts_omitted_copula_ending,
};
use kfind_query::{NormalizationMode, is_coda_initial_ending};
use unicode_normalization::{UnicodeNormalization, is_nfc};

use super::mixed::CanonicalHits;
use crate::AnchorHit;
use crate::boundary::{is_boundary_before, is_token_character, next_character_with_end};

use super::{MAX_CONSUMPTION_BYTES, MorphMatcher};

pub(super) struct MorphAnchorHits<'matcher, 'text> {
    literal: Peekable<CanonicalHits<'matcher, 'text>>,
    fused: Option<FusedCopulaHits<'text>>,
}

struct FusedCopulaHits<'text> {
    haystack: &'text [u8],
    cursor: usize,
    anchor_index: usize,
    normalization: NormalizationMode,
    pending: Option<AnchorHit>,
}

impl MorphMatcher {
    pub(super) fn anchor_hits<'matcher, 'text>(
        &'matcher self,
        haystack: &'text [u8],
        at: usize,
    ) -> MorphAnchorHits<'matcher, 'text> {
        MorphAnchorHits {
            literal: CanonicalHits::new(self, haystack, at).peekable(),
            fused: self
                .fused_copula_anchor
                .map(|anchor_index| FusedCopulaHits {
                    haystack,
                    cursor: at,
                    anchor_index,
                    normalization: self.plan.normalization,
                    pending: None,
                }),
        }
    }
}

impl Iterator for MorphAnchorHits<'_, '_> {
    type Item = AnchorHit;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(fused) = &mut self.fused {
            let before = self
                .literal
                .peek()
                .map_or(fused.haystack.len(), |hit| hit.span.end);
            if let Some(hit) = fused.next_through(before) {
                return Some(hit);
            }
        }
        self.literal.next()
    }
}

impl FusedCopulaHits<'_> {
    fn next_through(&mut self, limit: usize) -> Option<AnchorHit> {
        while self.pending.is_none() && self.cursor < limit {
            let start = self.cursor;
            let Some((next, character)) = next_character_with_end(self.haystack, start) else {
                self.cursor += 1;
                continue;
            };
            self.cursor = next;
            if !is_token_character(character) {
                continue;
            }
            while let Some((next, character)) = next_character_with_end(self.haystack, self.cursor)
                && is_token_character(character)
            {
                self.cursor = next;
            }
            if self.cursor - start <= MAX_CONSUMPTION_BYTES
                && is_boundary_before(self.haystack, start)
                && std::str::from_utf8(&self.haystack[start..self.cursor]).is_ok_and(|token| {
                    has_fused_ending(token, self.normalization, || {
                        super::candidate_policy::preceding_quote(self.haystack, start).is_some()
                    })
                })
            {
                self.pending = Some(AnchorHit {
                    anchor_index: self.anchor_index,
                    span: start..self.cursor,
                });
            }
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|hit| hit.span.end <= limit)
        {
            return self.pending.take();
        }
        None
    }
}

fn has_fused_ending(
    token: &str,
    normalization: NormalizationMode,
    follows_quote: impl Fn() -> bool,
) -> bool {
    let normalized = if normalization == NormalizationMode::Canonical && !is_nfc(token) {
        Cow::Owned(token.nfc().collect::<String>())
    } else {
        Cow::Borrowed(token)
    };
    normalized.char_indices().rev().any(|(start, character)| {
        if ((starts_omitted_copula_ending(character)
            && is_omitted_copula_ending(&normalized[start..]))
            || (matches!(character, '야' | '려') && matches!(&normalized[start..], "야" | "려니")))
            && (vowel_final(&normalized[..start])
                || (start == 0 && is_quoted_copula_ending(&normalized) && follows_quote()))
        {
            return true;
        }
        let coda = match character {
            'ᆫ' => 'ㄴ',
            'ᆯ' => 'ㄹ',
            'ᆸ' => 'ㅂ',
            _ => match decompose_syllable(character).map(|syllable| syllable.jongseong) {
                Some(JONG_NIEUN) => 'ㄴ',
                Some(JONG_RIEUL) => 'ㄹ',
                Some(JONG_BIEUP) => 'ㅂ',
                _ => return false,
            },
        };
        let suffix = &normalized[start + character.len_utf8()..];
        !suffix.is_empty() && is_coda_initial_ending(coda, suffix)
    })
}

pub(super) fn omitted_copula_hosts(token: &str) -> impl Iterator<Item = (&str, &str)> {
    token
        .rmatch_indices(starts_omitted_copula_ending)
        .filter(move |(start, _)| is_omitted_copula_ending(&token[*start..]))
        .flat_map(move |(start, _)| {
            let (host, suffix) = token.split_at(start);
            [Some(host), host.strip_suffix('시')]
                .into_iter()
                .flatten()
                .filter(|host| vowel_final(host))
                .map(move |host| (host, suffix))
        })
}

fn vowel_final(host: &str) -> bool {
    host.chars()
        .next_back()
        .and_then(decompose_syllable)
        .is_some_and(|syllable| syllable.jongseong == 0)
}

pub(super) fn is_quoted_copula_ending(suffix: &str) -> bool {
    // 표준국어대사전 100103·417460의 -라. 인용 조사 라(100102)와 겹친다.
    matches!(suffix, "라" | "시라") || is_quotative_copula_ending(suffix)
}

pub(super) fn is_quotative_copula_ending(suffix: &str) -> bool {
    let suffix = suffix.strip_prefix('시').unwrap_or(suffix);
    if let Some(tail) = suffix.strip_prefix('라') {
        return matches!(
            tail,
            "거나"
                | "기보다"
                | "기보다는"
                | "나"
                | "네"
                | "며"
                | "면서"
                | "느니"
                | "오"
                | "지"
        ) || COPULA_RA_SUFFIXES.iter().any(|entry| {
            entry.surface == tail
                && entry.rules.iter().any(|rule| {
                    matches!(
                        *rule,
                        "ending.copula-quotative-go" | "ending.copula-quotative-adnominal"
                    )
                })
        });
    }
    suffix == COPULA_RAN.surface
        || (suffix.starts_with(['란', '람', '랍', '래'])
            && COPULA_REPORTING_AND_RO_ENDINGS
                .iter()
                .any(|entry| entry.surface == suffix))
}

pub(super) struct OmittedCopulaFollowing<SentenceEnd, Enumeration> {
    pub is_sentence_end: SentenceEnd,
    pub continues_enumeration: Enumeration,
}

pub(super) fn accepts_omitted_copula<'a>(
    token: &str,
    resolver: &ConstraintResolver,
    following: OmittedCopulaFollowing<impl Fn() -> bool, impl Fn(&str) -> bool>,
    follows_adnominal: impl Fn() -> bool,
    previous_word: impl FnOnce() -> Option<Cow<'a, str>>,
) -> bool {
    let OmittedCopulaFollowing {
        is_sentence_end,
        continues_enumeration,
    } = following;
    let previous = std::cell::LazyCell::new(previous_word);
    let supports_counted_unit = |unit: &str| {
        previous
            .as_deref()
            .is_some_and(|word| resolver.has_counted_unit_frame(word, unit))
    };
    if let Some(host) = token.strip_suffix("면")
        && vowel_final(host)
        && supports_counted_unit(host)
        && !resolver.has_whole_modifier(token)
    {
        return true;
    }
    let modifier_or_nominal =
        std::cell::LazyCell::new(|| resolver.has_whole_modifier_or_exact_nominal(token));
    let predicate =
        std::cell::LazyCell::new(|| resolver.has_exact_non_copula_predicate_surface(token));
    // 짧은 어미의 분절이 탈락해도 더 긴 인용형의 체언 근거를 검사한다.
    omitted_copula_hosts(token).any(|(host, suffix)| {
        if suffix == "요" && !continues_enumeration(host) {
            return false;
        }
        // 표준국어대사전 72301. 생략형 -니라는 문장을 마치는 평서형이다.
        let nira = matches!(suffix, "니라" | "시니라");
        if (nira || matches!(suffix, "시던고" | "게" | "네" | "네요")) && !is_sentence_end()
        {
            return false;
        }
        if (matches!(suffix, "죠" | "지요" | "냐") && supports_counted_unit(host))
            || (resolver.has_numeric_unit_surface(host)
                && (!matches!(suffix, "게" | "네" | "네요") || is_sentence_end()))
        {
            return !*modifier_or_nominal;
        }
        if matches!(suffix, "라면" | "라도" | "랴" | "렷다") {
            return (resolver.has_exact_nominal_surface(host)
                || (suffix.starts_with('라') && resolver.has_causal_copula_host(host))
                || (suffix == "라면" && resolver.has_copula_conditional_adverbial_host(host)))
                && !*modifier_or_nominal
                && !*predicate;
        }
        let quotative = is_quotative_copula_ending(suffix);
        // 표준국어대사전 39985의 ‘묻는 거니라’. 종결형 앞의 체언은
        // 동사 어간과 표기가 겹쳐도 독립된 지정사 결합을 이룬다.
        if quotative && resolver.has_causal_copula_host(host) {
            return true;
        }
        if ((host.ends_with('이')
            || quotative
            || nira
            || matches!(suffix, "고" | "시고")
            || (suffix == "면"
                && previous.as_deref().is_some_and(|word| {
                    // 관형형 어미의 끝소리가 맞을 때만 일반·파생 용언 경로를 검사한다.
                    word.chars()
                        .next_back()
                        .and_then(decompose_syllable)
                        .is_some_and(|last| matches!(last.jongseong, JONG_NIEUN | JONG_RIEUL))
                        && resolver.has_predicate_adnominal_analysis(word)
                })))
            && resolver.has_exact_independent_nominal_surface(host))
            || ((quotative || nira)
                && (supports_counted_unit(host)
                    || previous
                        .as_deref()
                        .is_some_and(|word| resolver.has_adnominal_dependent_noun(word, host))))
        {
            return true;
        }
        if matches!(suffix, "예요" | "여요") {
            return !resolver.has_exact_non_copula_predicate_surface(host)
                && (resolver.has_exact_nominal_surface(host)
                    || host.strip_suffix('이').is_some_and(|name| {
                        name.chars().next_back().is_some_and(kfind_morph::has_final)
                            && resolver.has_exact_proper_name_surface(name)
                    }))
                && !*modifier_or_nominal
                && !*predicate;
        }
        if suffix == "게" && *modifier_or_nominal {
            return false;
        }
        if resolver.has_exact_action_predicate_surface(host)
            && !(matches!(suffix, "지만" | "지마는") && follows_adnominal())
        {
            return false;
        }
        // 표준국어대사전 425077. 독립 체언 뒤의 조건형은 어절 전체가 지명이거나
        // 체언 내부에서 다른 어미 분절이 시작돼도 성립한다.
        if suffix == "면"
            && resolver.has_exact_independent_nominal_surface(host)
            && !resolver.has_exact_non_copula_predicate_surface(host)
            && !resolver.has_whole_modifier(token)
        {
            return !*predicate;
        }
        !(matches!(suffix, "라고" | "라고요" | "라는") && resolver.has_whole_modifier(host))
            && (resolver.has_exact_nominal_surface(host)
                || (suffix == "라손" && resolver.has_complete_nominal_surface(host))
                || (matches!(suffix, "라고" | "라고요" | "라는")
                    && resolver.has_compound_noun_surface(host)
                    && !resolver.has_independent_final_predicate(host)
                    && !resolver.has_final_copula_after_nominal(host)))
            && !(matches!(
                suffix,
                "니" | "니까"
                    | "니까는"
                    | "니깐"
                    | "면"
                    | "면서"
                    | "네"
                    | "네요"
                    | "지요"
                    | "죠"
                    | "구나"
                    | "구려"
                    | "구먼"
                    | "군"
            ) && host
                .strip_suffix('시')
                .is_some_and(|stem| resolver.has_exact_non_copula_predicate_surface(stem)))
            && !(suffix == "래요"
                && token
                    .strip_suffix('요')
                    .is_some_and(|nominal| resolver.has_exact_nominal_surface(nominal)))
            && !(matches!(
                suffix,
                "라" | "니" | "니까" | "니까는" | "니깐" | "면" | "면서" | "네" | "네요"
            ) && host.char_indices().skip(1).any(|(split, _)| {
                resolver.has_exact_non_copula_predicate_surface(&token[..split])
                    && resolver.has_exact_ending_surface(&token[split..])
            }))
            && !*modifier_or_nominal
            && !*predicate
    })
}

pub(super) fn accepts_fused_explanatory(token: &str, resolver: &ConstraintResolver) -> bool {
    let Some((stem, last)) = token.strip_suffix('걸').and_then(|stem| {
        let (last_start, last) = stem.char_indices().next_back()?;
        decompose_syllable(last)
            .filter(|syllable| syllable.jongseong == JONG_NIEUN)
            .map(|_| (&stem[..last_start], last))
    }) else {
        return false;
    };
    if resolver.has_exact_non_copula_predicate_surface(token)
        || resolver.has_whole_modifier_or_exact_nominal(token)
    {
        return false;
    }
    let Some(vowel) = drop_final(last) else {
        return false;
    };
    let mut host = String::with_capacity(stem.len() + vowel.len_utf8());
    host.push_str(stem);
    host.push(vowel);
    !host
        .strip_suffix('이')
        .is_some_and(|nominal| resolver.has_complete_nominal_surface(nominal))
        && resolver.has_exact_nominal_surface(&host)
}

pub(super) fn accepts_fused_retrospective(token: &str, resolver: &ConstraintResolver) -> bool {
    let Some(stem) = token
        .strip_suffix("디까")
        .or_else(|| token.strip_suffix("디다"))
    else {
        return false;
    };
    let Some(last) = stem.chars().next_back() else {
        return false;
    };
    if !decompose_syllable(last).is_some_and(|syllable| syllable.jongseong == JONG_BIEUP)
        || resolver.has_exact_non_copula_predicate_surface(token)
        || resolver.has_whole_modifier_or_exact_nominal(token)
    {
        return false;
    }
    let Some(vowel) = drop_final(last) else {
        return false;
    };
    let mut host = stem[..stem.len() - last.len_utf8()].to_owned();
    host.push(vowel);
    if host
        .strip_suffix('이')
        .is_some_and(|nominal| resolver.has_complete_nominal_surface(nominal))
    {
        return false;
    }
    let sibling = format!("{stem}니다");
    if resolver.has_exact_lost_span_copula_ending_path(&sibling)
        && !resolver.has_exact_non_copula_predicate_surface(&sibling)
    {
        return true;
    }
    [Some(host.as_str()), host.strip_suffix('시')]
        .into_iter()
        .flatten()
        .any(|nominal| {
            resolver.has_exact_nominal_surface(nominal)
                && !resolver.has_exact_non_copula_predicate_surface(nominal)
                && !replace_last_final(nominal, JONG_RIEUL)
                    .is_some_and(|rieul| resolver.has_exact_non_copula_predicate_surface(&rieul))
        })
}
