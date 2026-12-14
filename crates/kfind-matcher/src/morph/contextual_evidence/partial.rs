use std::ops::Range;

use unicode_normalization::UnicodeNormalization;

use crate::window::AnalysisWindowRef;
use crate::{AnalysisWindowError, AnalysisWindowLimits, is_token_character};

// A complete prefix contains every possible preceding object and determiner.
// Appending tokens cannot remove a possible adnominal head or an unresolved
// token already seen to the right. Reuse the full precision demand test.
pub(super) fn prefix_decides_retention(
    text: &str,
    target: Range<usize>,
    limits: AnalysisWindowLimits,
    resolver: &kfind_morph::ConstraintResolver,
    demand: kfind_morph::LocalPrecisionDemand,
) -> bool {
    let Ok(prefix) = window(text, target.clone(), limits) else {
        return false;
    };
    let span = prefix.raw_span();
    let Ok(full) = super::sentence_span(&text[..span.end], target.clone(), limits) else {
        return false;
    };
    // The token window omits leading whitespace and punctuation.
    if full.start > span.start || text[full.start..span.start].chars().any(is_token_character) {
        return false;
    }
    let Some(core) = prefix.normalized_span(target) else {
        return false;
    };
    matches!(
        resolver.local_syntax_for_precision(
            prefix.normalized(),
            core,
            demand,
            kfind_morph::DEFAULT_LATTICE_NODE_LIMIT,
            is_token_character
        ),
        Ok(None)
    )
}

pub(super) fn terminal_object_clause(
    text: &str,
    token: Range<usize>,
    limits: AnalysisWindowLimits,
) -> Option<AnalysisWindowRef<'_>> {
    let raw_limit = raw_search_limit(limits);
    let right = &text[token.end..];
    let end = right
        .char_indices()
        .find(|&(at, ch)| at >= raw_limit || super::hard_sentence_break(ch) || !ch.is_whitespace())
        .map_or(right.len(), |(at, _)| at);
    if end >= raw_limit
        || right[end..]
            .chars()
            .next()
            .is_some_and(|ch| !super::hard_sentence_break(ch))
    {
        return None;
    }
    let end = token.end + end;
    // Local case relations cannot span this punctuation. The terminal
    // predicate and its arguments still need to be verified in the suffix.
    let start = text[..token.start]
        .char_indices()
        .rev()
        .take_while(|&(at, ch)| end - at <= raw_limit && !super::hard_sentence_break(ch))
        .find_map(|(at, ch)| {
            let after = at + ch.len_utf8();
            (matches!(ch, ',' | '，' | '、') && text[after..].starts_with(char::is_whitespace))
                .then_some(after)
        })?;
    super::normalize_window(text, start..end, limits).ok()
}

pub(super) fn window(
    text: &str,
    target: Range<usize>,
    limits: AnalysisWindowLimits,
) -> Result<AnalysisWindowRef<'_>, AnalysisWindowError> {
    let raw_limit = raw_search_limit(limits);
    let mut span = AnalysisWindowRef::extract_raw_span(text.as_bytes(), target, raw_limit)?;
    let mut size = normalized_size(&text[span.clone()]);
    let mut extend_left = true;
    let mut extend_right = true;
    while extend_left || extend_right {
        for (left, enabled) in [(true, &mut extend_left), (false, &mut extend_right)] {
            if !*enabled {
                continue;
            }
            let remaining = raw_limit - span.len();
            let (from, to) = if left {
                let at = span.start;
                let length = adjacent_token_extent(text[..at].chars().rev(), remaining);
                (at - length, at)
            } else {
                let at = span.end;
                let length = adjacent_token_extent(text[at..].chars(), remaining);
                (at, at + length)
            };
            if from == to {
                *enabled = false;
                continue;
            }
            let (bytes, scalars) = normalized_size(&text[from..to]);
            if size.0 + bytes > limits.max_raw_bytes
                || size.1 + scalars > limits.max_normalized_scalars
            {
                *enabled = false;
                continue;
            }
            size.0 += bytes;
            size.1 += scalars;
            if left {
                span.start = from;
            } else {
                span.end = to;
            }
        }
    }
    super::normalize_window(text, span, limits)
}

pub(super) fn can_reach_right_boundary(
    text: &str,
    target: &Range<usize>,
    limits: AnalysisWindowLimits,
) -> bool {
    let raw_limit = raw_search_limit(limits);
    let right = &text[target.end..];
    let mut extent = target.end;
    for ch in right
        .chars()
        .take_while(|&ch| !super::hard_sentence_break(ch))
    {
        extent += ch.len_utf8();
        if extent - target.start > raw_limit {
            return false;
        }
    }
    let (bytes, scalars) = normalized_size(&text[target.start..extent]);
    bytes <= limits.max_raw_bytes && scalars <= limits.max_normalized_scalars
}

fn raw_search_limit(limits: AnalysisWindowLimits) -> usize {
    let jamo_bytes = '\u{1100}'.len_utf8() * 3;
    limits
        .max_raw_bytes
        .max(limits.max_normalized_scalars.saturating_mul(jamo_bytes))
}

fn normalized_size(text: &str) -> (usize, usize) {
    text.nfc().fold((0, 0), |(bytes, scalars), ch| {
        (bytes + ch.len_utf8(), scalars + 1)
    })
}

fn adjacent_token_extent(characters: impl Iterator<Item = char>, allowance: usize) -> usize {
    let mut bytes = 0;
    let mut token = false;
    for ch in characters {
        if super::hard_sentence_break(ch) || (token && !is_token_character(ch)) {
            break;
        }
        bytes += ch.len_utf8();
        if bytes > allowance {
            return 0;
        }
        token |= is_token_character(ch);
    }
    if token { bytes } else { 0 }
}
