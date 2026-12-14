use std::ops::Range;
use std::sync::Arc;

use kfind_data::{ComponentPos, ComponentResource};
use kfind_morph::verify_copula_surface_after_nominal;
use unicode_normalization::char::{compose, decompose_canonical};

use super::RecoveryRule;
use super::dubeolsik::Keys;
use super::plan::is_hangul_syllable;

const NFC_HANGUL_SYLLABLE_BYTES: usize = '가'.len_utf8();

pub(super) fn has_uninflected_competitor(resource: &ComponentResource, text: &str) -> bool {
    let mut found = false;
    resource.common_prefix_positions(text.as_bytes(), |length, positions| {
        if length == text.len() {
            found = positions.iter().any(|position| {
                matches!(
                    *position,
                    ComponentPos::MM | ComponentPos::MAG | ComponentPos::MAJ | ComponentPos::IC
                )
            });
        }
    });
    found
}

pub(super) fn trailing_compatibility_jamo(text: &str) -> Option<Range<usize>> {
    let mut tail = text.char_indices().rev();
    let (start, last) = tail.next()?;
    if !matches!(last, 'ㄱ'..='ㅣ') {
        return None;
    }
    let (end, preceding) = tail.find(|&(_, c)| c != last)?;
    let boundary = end + preceding.len_utf8();
    (is_hangul_syllable(preceding) && (boundary < start || last <= 'ㅎ'))
        .then_some(boundary..text.len())
}

pub(super) fn internal_jamo_run(text: &str) -> Option<Range<usize>> {
    let start = text.find(|c| matches!(c, 'ㄱ'..='ㅣ'))?;
    let mut tail = text[start..].char_indices();
    let (_, first) = tail.next()?;
    let (end, next) = tail.find(|&(_, c)| c != first)?;
    (end > first.len_utf8() && is_hangul_syllable(next)).then_some(start..start + end)
}

pub(super) fn has_nominal_copula_boundary(
    resource: &ComponentResource,
    text: &str,
    boundary: usize,
) -> bool {
    let (nominal, suffix) = text.split_at(boundary);
    let Some(last) = nominal.chars().next_back() else {
        return false;
    };
    let mut attested = false;
    resource.common_prefix_positions(nominal.as_bytes(), |length, positions| {
        if length == nominal.len() {
            attested = matches!(positions, [position] if position.is_nominal_tag());
        }
    });
    attested && verify_copula_surface_after_nominal(last, suffix)
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum SurfaceEdit {
    Syllable,
    AdjacentSyllables,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct SurfaceBranch {
    canonical: Arc<str>,
    edit_offset: usize,
    edit_end: usize,
    edit: SurfaceEdit,
    keys: Keys,
}

impl SurfaceBranch {
    pub(super) fn canonical_len(&self) -> usize {
        self.canonical.len()
    }

    // Reuse the unchanged side of an existing one-syllable branch. In both
    // directions the remaining stem and the entire particle chain must agree.
    pub(super) fn repeated_nominal<'a>(
        &'a self,
        text: &str,
        anchor: &Range<usize>,
        matcher: &crate::MorphMatcher,
        resolver: &kfind_morph::ConstraintResolver,
    ) -> Option<(Range<usize>, &'a str, RecoveryRule)> {
        let unit = NFC_HANGUL_SYLLABLE_BYTES;
        let form = &self.canonical;
        if self.edit != SurfaceEdit::Syllable
            || form.len() < 3 * unit
            || self.edit_end == form.len()
        {
            return None;
        }
        let expected = &form[self.edit_offset..self.edit_end];
        let (edit, replacement, raw_end, rule) = if let Some(empty) = self
            .observed_range(text, anchor, 0)
            .filter(|s| s.start == self.edit_offset)
        {
            let first = hangul_components(expected.chars().next()?);
            let second = hangul_components(form[self.edit_end..].chars().next()?);
            if first[..2] != second[..2] {
                return None;
            }
            (
                empty,
                expected,
                form.len() - unit,
                RecoveryRule::RestoreRepeatedSyllable,
            )
        } else {
            let pair = self.observed_range(text, anchor, 2 * unit)?;
            if pair.start != self.edit_offset {
                return None;
            }
            let extra = text[pair].strip_prefix(expected)?;
            if extra == expected || !form.contains(extra) {
                return None;
            }
            (
                self.edit_end..self.edit_end + unit,
                "",
                form.len() + unit,
                RecoveryRule::RemoveEchoSyllable,
            )
        };
        let tail = text.get(raw_end..)?;
        if tail.is_empty()
            || !resolver.has_exact_common_noun_surface(form)
            || matcher
                .particle_verifier()
                .verify_exact(form, tail)
                .is_none()
        {
            return None;
        }
        Some((edit, replacement, rule))
    }

    pub(super) fn alternative(
        &self,
        matcher: &crate::MorphMatcher,
        resolver: &kfind_morph::ConstraintResolver,
        text: &str,
        edit: &Range<usize>,
        rule: RecoveryRule,
        allow_name_alternatives: bool,
    ) -> Option<super::EditTarget> {
        if self.edit != SurfaceEdit::Syllable
            || edit != &(self.edit_offset..self.edit_end)
            || !matches!(
                rule,
                RecoveryRule::InsertJamo | RecoveryRule::RemoveJamo | RecoveryRule::ReplaceJamo
            )
        {
            return None;
        }
        let form = &self.canonical;
        if text.len() > form.len() {
            if !allow_name_alternatives || rule != RecoveryRule::ReplaceJamo {
                return None;
            }
            let observed = &text[edit.clone()];
            let intended = &form[edit.clone()];
            let onset = |s: &str| s.chars().next().map(|c| hangul_components(c)[0]);
            let aspiration = matches!(
                (onset(observed)?, onset(intended)?),
                ('ᄀ', 'ᄏ')
                    | ('ᄏ', 'ᄀ')
                    | ('ᄃ', 'ᄐ')
                    | ('ᄐ', 'ᄃ')
                    | ('ᄇ', 'ᄑ')
                    | ('ᄑ', 'ᄇ')
                    | ('ᄌ', 'ᄎ')
                    | ('ᄎ', 'ᄌ')
            );
            if !aspiration
                && self.keys.edit_from(&Keys::from_surface(observed)?)
                    != Some(RecoveryRule::DubeolsikSubstituteKey)
            {
                return None;
            }
            return super::particles::marked_alternative(matcher, resolver, text, form).then_some(
                super::EditTarget::MarkedNoun {
                    stem_end: form.len(),
                },
            );
        }
        let vowel = |s: &str| {
            s[edit.clone()]
                .chars()
                .next()
                .map(|c| hangul_components(c)[1])
        };
        (rule == RecoveryRule::ReplaceJamo
            && text.len() == form.len()
            && matches!(
                (vowel(text), vowel(form)),
                (Some('ᅢ'), Some('ᅦ')) | (Some('ᅦ'), Some('ᅢ'))
            )
            && resolver.has_exact_conjunctive_adverb(text)
            && resolver.has_exact_conjunctive_adverb(form))
        .then_some(super::EditTarget::Conjunction)
    }

    pub(super) fn final_syllable_host(&self) -> Option<&str> {
        (self.edit == SurfaceEdit::Syllable && self.edit_end == self.canonical.len())
            .then_some(&self.canonical)
    }

    pub(super) fn new(canonical: Arc<str>, edit: SurfaceEdit, range: Range<usize>) -> Self {
        let keys = Keys::from_surface(&canonical[range.clone()])
            .expect("a local branch covers one or two modern syllables");
        Self {
            canonical,
            edit,
            edit_offset: range.start,
            edit_end: range.end,
            keys,
        }
    }

    pub(super) fn seed(&self) -> &str {
        let left = &self.canonical[..self.edit_offset];
        let right = &self.canonical[self.edit_end..];
        if right.len() > left.len() {
            right
        } else {
            left
        }
    }

    pub(super) fn repairs<'a>(
        &'a self,
        text: &str,
        anchor: &Range<usize>,
        mut emit: impl FnMut(Range<usize>, &'a str, RecoveryRule),
    ) {
        let replacement = &self.canonical[self.edit_offset..self.edit_end];
        let left_syllable = &replacement[..NFC_HANGUL_SYLLABLE_BYTES];
        let right_syllable = &replacement[replacement.len() - NFC_HANGUL_SYLLABLE_BYTES..];
        for count in 1..=3 {
            let keyboard = (self.edit == SurfaceEdit::AdjacentSyllables || count == 2)
                && self.keys.can_edit_from_syllables(count);
            if !keyboard && self.edit == SurfaceEdit::AdjacentSyllables && count != 2 {
                continue;
            }
            let Some(edit) = self.observed_range(text, anchor, NFC_HANGUL_SYLLABLE_BYTES * count)
            else {
                continue;
            };
            let raw = &text[edit.clone()];
            let existing = match (self.edit, count) {
                (SurfaceEdit::Syllable, 1) => raw
                    .chars()
                    .next()
                    .filter(|&c| is_hangul_syllable(c))
                    .zip(replacement.chars().next())
                    .and_then(|(observed, expected)| {
                        // The exact syllables outside the edit constrain a two-jamo repair.
                        let fixed_bytes = self.canonical.len() - replacement.len();
                        let allow_two = fixed_bytes >= 2 * NFC_HANGUL_SYLLABLE_BYTES;
                        jamo_difference(observed, expected, allow_two)
                    }),
                (SurfaceEdit::Syllable, 2)
                    if raw.strip_prefix(replacement) == Some(replacement) =>
                {
                    Some(RecoveryRule::CollapseRepeatedSyllable)
                }
                (SurfaceEdit::Syllable, _) => is_lengthened_vowel(raw, replacement)
                    .then_some(RecoveryRule::CollapseLengthenedVowel),
                (SurfaceEdit::AdjacentSyllables, 2) => (left_syllable != right_syllable
                    && raw.strip_prefix(right_syllable) == Some(left_syllable))
                .then_some(RecoveryRule::TransposeAdjacentSyllables),
                _ => None,
            };
            let rule = existing
                .or_else(|| {
                    // Unchanged edges already belong to a more precise local branch.
                    if keyboard && !raw.starts_with(left_syllable) && !raw.ends_with(right_syllable)
                    {
                        self.keys.edit_from(&Keys::from_surface(raw)?)
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    (self.edit == SurfaceEdit::AdjacentSyllables
                        && count == 2
                        && raw
                            .chars()
                            .zip(replacement.chars())
                            .all(|(observed, expected)| {
                                is_hangul_syllable(observed)
                                    && jamo_difference(observed, expected, false).is_some()
                            }))
                    .then_some(RecoveryRule::ChangeTwoJamo)
                });
            if let Some(rule) = rule {
                emit(edit, replacement, rule);
            }
        }
    }

    fn observed_range(
        &self,
        text: &str,
        anchor: &Range<usize>,
        observed_len: usize,
    ) -> Option<Range<usize>> {
        let left = &self.canonical[..self.edit_offset];
        let right = &self.canonical[self.edit_end..];
        let start = if right.len() > left.len() {
            anchor.start.checked_sub(observed_len + left.len())?
        } else {
            anchor.start
        };
        let edit_start = start + left.len();
        let edit_end = edit_start + observed_len;
        let observed = text.get(start..edit_end + right.len())?;
        text.get(edit_start..edit_end)?;
        (observed.starts_with(left) && observed.ends_with(right)).then_some(edit_start..edit_end)
    }
}

pub(super) fn jamo_difference(
    observed: char,
    canonical: char,
    allow_two: bool,
) -> Option<RecoveryRule> {
    let [onset, vowel, raw] = hangul_components(observed);
    let [expected_onset, expected_vowel, expected] = hangul_components(canonical);
    let leading = usize::from(onset != expected_onset) + usize::from(vowel != expected_vowel);
    if raw == expected {
        return match leading {
            1 => Some(RecoveryRule::ReplaceJamo),
            2 if allow_two => Some(RecoveryRule::ChangeTwoJamo),
            _ => None,
        };
    }
    if leading > usize::from(allow_two) {
        return None;
    }
    let final_edit = match (final_cluster(raw), final_cluster(expected)) {
        (Some([left, right]), Some([other_left, other_right]))
            if left == other_left || right == other_right =>
        {
            Some(RecoveryRule::ReplaceJamo)
        }
        (None, Some(cluster)) if cluster.contains(&raw) => Some(RecoveryRule::InsertJamo),
        (Some(cluster), None) if cluster.contains(&expected) => Some(RecoveryRule::RemoveJamo),
        (None, None) => Some(match (raw, expected) {
            ('\0', _) => RecoveryRule::InsertJamo,
            (_, '\0') => RecoveryRule::RemoveJamo,
            _ => RecoveryRule::ReplaceJamo,
        }),
        _ => None,
    };
    match (leading, final_edit) {
        (0, Some(rule)) => Some(rule),
        (0, None) | (1, Some(_)) if allow_two => Some(RecoveryRule::ChangeTwoJamo),
        _ => None,
    }
}

pub(super) fn single_jamo_neighbors(
    canonical: char,
    mut visit: impl FnMut(char, RecoveryRule) -> bool,
) -> bool {
    let [onset, vowel, coda] = hangul_components(canonical);
    for (position, replacements) in [
        (0, '\u{1100}'..='\u{1112}'),
        (1, '\u{1161}'..='\u{1175}'),
        (2, '\u{11a7}'..='\u{11c2}'),
    ] {
        for replacement in replacements {
            let mut parts = [onset, vowel, coda];
            parts[position] = if replacement == '\u{11a7}' {
                '\0'
            } else {
                replacement
            };
            let syllable = compose(parts[0], parts[1]).expect("modern Hangul onset and vowel");
            let observed = compose(syllable, parts[2]).unwrap_or(syllable);
            if let Some(rule) = jamo_difference(observed, canonical, false)
                && !visit(observed, rule)
            {
                return false;
            }
        }
    }
    true
}

pub(super) fn final_cluster(coda: char) -> Option<[char; 2]> {
    // The modern consonant clusters in the Unicode Hangul Jamo chart.
    Some(match coda {
        'ᆪ' => ['ᆨ', 'ᆺ'],
        'ᆬ' => ['ᆫ', 'ᆽ'],
        'ᆭ' => ['ᆫ', 'ᇂ'],
        'ᆰ' => ['ᆯ', 'ᆨ'],
        'ᆱ' => ['ᆯ', 'ᆷ'],
        'ᆲ' => ['ᆯ', 'ᆸ'],
        'ᆳ' => ['ᆯ', 'ᆺ'],
        'ᆴ' => ['ᆯ', 'ᇀ'],
        'ᆵ' => ['ᆯ', 'ᇁ'],
        'ᆶ' => ['ᆯ', 'ᇂ'],
        'ᆹ' => ['ᆸ', 'ᆺ'],
        _ => return None,
    })
}

pub(super) fn hangul_components(syllable: char) -> [char; 3] {
    let mut components = ['\0'; 3];
    let mut count = 0;
    decompose_canonical(syllable, |part| {
        components[count] = part;
        count += 1;
    });
    components
}

fn is_lengthened_vowel(raw: &str, expected: &str) -> bool {
    let Some(syllable) = expected.chars().next() else {
        return false;
    };
    let [onset, nucleus, coda] = hangul_components(syllable);
    if coda == '\0' || !raw.chars().all(is_hangul_syllable) {
        return false;
    }
    let mut syllables = raw.chars().map(hangul_components);
    syllables.next() == Some([onset, nucleus, '\0'])
        && syllables.next_back() == Some(['ᄋ', nucleus, coda])
        && syllables.all(|part| part == ['ᄋ', nucleus, '\0'])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use proptest::prelude::*;

    use super::{RecoveryRule, jamo_difference, single_jamo_neighbors};

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        #[test]
        fn generated_neighbors_cover_exactly_the_one_jamo_edits(
            canonical in proptest::char::range('가', '힣')
        ) {
            let mut generated = BTreeMap::new();
            let mut duplicates = 0;
            let finished = single_jamo_neighbors(canonical, |observed, rule| {
                duplicates += usize::from(generated.insert(observed, rule).is_some());
                true
            });
            prop_assert!(finished);
            prop_assert_eq!(duplicates, 0);
            let expected = ('가'..='힣')
                .filter_map(|observed| {
                    jamo_difference(observed, canonical, false).map(|rule| (observed, rule))
                })
                .collect::<BTreeMap<_, _>>();
            prop_assert_eq!(generated, expected);
        }
    }

    #[test]
    fn counts_edits_to_the_members_of_a_final_cluster() {
        for (observed, expected, rule) in [
            ('잇', '있', Some(RecoveryRule::ReplaceJamo)),
            ('일', '읽', Some(RecoveryRule::InsertJamo)),
            ('익', '읽', Some(RecoveryRule::InsertJamo)),
            ('밟', '밥', Some(RecoveryRule::RemoveJamo)),
            ('안', '앉', Some(RecoveryRule::InsertJamo)),
            ('앉', '않', Some(RecoveryRule::ReplaceJamo)),
            ('얽', '얼', Some(RecoveryRule::RemoveJamo)),
            ('앓', '핥', None),
            ('읽', '있', None),
            ('잇', '읽', None),
            ('이', '읽', None),
        ] {
            assert_eq!(jamo_difference(observed, expected, false), rule);
        }
    }
}
