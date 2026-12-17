use super::MorphMatcher;
use crate::{AnchorHit, AnchorHits, boundary::next_character_with_end};
use kfind_query::NormalizationMode;
use memchr::memchr;
use std::iter::Peekable;
use unicode_normalization::char::compose;

pub(super) fn compose_tail(text: &str) -> std::borrow::Cow<'_, str> {
    let mut result = String::new();
    let mut last = 0;
    let mut start = 0;
    while start < text.len() {
        let (end, ch, part) = syllable(text.as_bytes(), start).expect("valid UTF-8");
        if part.is_some() {
            result.push_str(&text[last..start]);
            result.push(ch);
            last = end;
        }
        start = end;
    }
    if last == 0 {
        return std::borrow::Cow::Borrowed(text);
    }
    result.push_str(&text[last..]);
    std::borrow::Cow::Owned(result)
}

pub(super) fn syllable(bytes: &[u8], start: usize) -> Option<(usize, char, Option<usize>)> {
    let (mut next, mut ch) = next_character_with_end(bytes, start)?;
    let mut last = None;
    if matches!(ch, '가'..='힣' | '\u{1100}'..='\u{1112}') {
        while bytes.get(next) == Some(&0xe1)
            && let Some((after, part)) = next_character_with_end(bytes, next)
            && matches!(part, '\u{1161}'..='\u{1175}' | '\u{11a8}'..='\u{11c2}')
            && let Some(composed) = compose(ch, part)
        {
            last = Some(next);
            ch = composed;
            next = after;
        }
    }
    Some((next, ch, last))
}

/// Merge additional mixed anchors in end order with the native NFC/NFD scan.
pub(super) struct CanonicalHits<'m, 't> {
    raw: Peekable<AnchorHits<'m, 't>>,
    matcher: &'m MorphMatcher,
    bytes: &'t [u8],
    at: usize,
    cursor: usize,
    pending: std::vec::IntoIter<AnchorHit>,
}

impl MorphMatcher {
    pub(super) fn canonical(&self) -> bool {
        self.plan.normalization == NormalizationMode::Canonical && !self.plan.explicit_literal
    }
}

impl<'m, 't> CanonicalHits<'m, 't> {
    pub(super) fn new(matcher: &'m MorphMatcher, bytes: &'t [u8], at: usize) -> Self {
        Self {
            raw: matcher.anchor_engine.hits(bytes, at).peekable(),
            matcher,
            bytes,
            at,
            cursor: if matcher.canonical() { at } else { bytes.len() },
            pending: Default::default(),
        }
    }

    #[cold]
    fn scan(&mut self, jamo: usize) {
        // Every mixed anchor contains a jamo. Own hits by their last jamo,
        // keeping one maximum anchor of overlap on either side of the block.
        let width = self.matcher.max_anchor_end_from_token_start;
        let end = self.bytes.len().min(jamo.saturating_add(width.max(128)));
        self.cursor = end;
        let base = self.at.max(jamo.saturating_sub(width));
        let mut pos = base;
        let limit = self.bytes.len().min(end.saturating_add(width));
        // A mixed Hangul anchor must also contain a precomposed syllable.
        if !self.bytes[base..limit]
            .iter()
            .any(|b| (0xea..=0xed).contains(b))
        {
            return;
        }
        let mut text = Vec::with_capacity(limit - base);
        let mut changes = Vec::new();
        while pos < limit {
            let Some((next, ch, last)) = syllable(self.bytes, pos) else {
                text.push(self.bytes[pos]);
                pos += 1;
                continue;
            };
            if let Some(last) = last {
                text.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                changes.push((text.len(), next - text.len(), last));
            } else {
                text.extend_from_slice(&self.bytes[pos..next]);
            }
            pos = next;
        }
        if changes.is_empty() {
            return;
        }
        let map = |offset| {
            changes[..changes.partition_point(|c| c.0 <= offset)]
                .last()
                .map_or(base + offset, |c| c.1 + offset)
        };
        let mut hits = Vec::new();
        for mut hit in self.matcher.anchor_engine.hits(&text, 0) {
            let Some(&(cut, _, last)) =
                changes[..changes.partition_point(|c| c.0 <= hit.span.end)].last()
            else {
                continue;
            };
            if cut <= hit.span.start || !(jamo..end).contains(&last) {
                continue;
            }
            hit.span = map(hit.span.start)..map(hit.span.end);
            // The NFD program already dispatches fully decomposed anchors.
            if std::str::from_utf8(&self.bytes[hit.span.clone()])
                .is_ok_and(|s| s.chars().any(|ch| ('가'..='힣').contains(&ch)))
            {
                hits.push(hit);
            }
        }
        self.pending = hits.into_iter();
    }
}

impl Iterator for CanonicalHits<'_, '_> {
    type Item = AnchorHit;

    fn next(&mut self) -> Option<AnchorHit> {
        let limit = self.raw.peek().map_or(self.bytes.len(), |h| h.span.end);
        while self.pending.len() == 0 && self.cursor < limit {
            let Some(i) = memchr(0xe1, &self.bytes[self.cursor..limit]) else {
                self.cursor = limit;
                break;
            };
            self.scan(self.cursor + i);
        }
        if self
            .pending
            .as_slice()
            .first()
            .is_some_and(|h| h.span.end <= limit)
        {
            self.pending.next()
        } else {
            self.raw.next()
        }
    }
}
