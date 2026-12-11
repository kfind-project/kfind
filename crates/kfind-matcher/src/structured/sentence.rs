use std::ops::Range;

use super::RegionBuilder;

#[derive(Default)]
pub(super) struct SentenceText {
    after_word: bool,
    after_stop: bool,
}

pub(super) const STOPS: [char; 6] = ['.', '!', '?', '。', '！', '？'];
const CLOSERS: [char; 11] = ['"', '\'', '”', '’', ')', ']', '}', '」', '』', '〉', '》'];

pub(super) fn is_hangul(ch: char) -> bool {
    matches!(ch, '가'..='힣' | '\u{1100}'..='\u{11FF}')
}

pub(super) fn is_sentence_word(ch: char) -> bool {
    ch.is_ascii_alphabetic() || is_hangul(ch)
}

impl SentenceText {
    /// Finds the last restart within a top-level plain sentence sequence.
    pub(super) fn independent_plain_prefix(source: &str, max: usize) -> usize {
        if !source.starts_with(is_sentence_word) {
            return 0;
        }
        let mut sentence = Self::default();
        let mut after_sentence_space = false;
        let mut boundary = 0;
        for (offset, ch) in source.char_indices() {
            if offset > max || matches!(ch, '\r' | '\n') {
                break;
            }
            if ch.is_whitespace() {
                after_sentence_space |= sentence.after_stop;
            } else {
                if after_sentence_space && is_sentence_word(ch) {
                    boundary = offset;
                }
                after_sentence_space = false;
                // An opening delimiter can change the projection to its right.
                if matches!(ch, '*' | '_' | '~' | '[' | '`' | '<' | '&' | '\\' | '|') {
                    break;
                }
            }
            sentence.observe(ch);
        }
        boundary
    }

    pub(super) fn source(&mut self, region: &mut RegionBuilder<'_>, range: Range<usize>) {
        region.source_with_gaps(range, |word, followed_by_gap| {
            let mut significant = word.chars().rev().filter(|ch| !CLOSERS.contains(ch));
            if let Some(last) = significant.next() {
                if STOPS.contains(&last) {
                    let before_stops = significant.find(|ch| !STOPS.contains(ch));
                    self.after_stop =
                        before_stops.map_or(self.after_word || self.after_stop, is_sentence_word);
                    self.after_word = false;
                } else {
                    self.observe(last);
                }
            }
            if followed_by_gap {
                self.after_word = false;
                std::mem::take(&mut self.after_stop)
            } else {
                false
            }
        });
    }

    pub(super) fn replacement(
        &mut self,
        region: &mut RegionBuilder<'_>,
        range: Range<usize>,
        text: &str,
    ) {
        if self.after_stop && text.chars().all(char::is_whitespace) {
            self.line_break(region, range);
            return;
        }
        for ch in text.chars() {
            self.observe(ch);
        }
        region.replacement(range, text);
    }

    pub(super) fn line_break(&mut self, region: &mut RegionBuilder<'_>, range: Range<usize>) {
        let stop = self.after_stop;
        *self = Self::default();
        if stop {
            region.sentence_break(range);
        } else {
            region.space(range);
        }
    }

    fn observe(&mut self, ch: char) {
        if CLOSERS.contains(&ch) {
            return;
        }
        self.after_stop = STOPS.contains(&ch) && (self.after_word || self.after_stop);
        self.after_word = is_sentence_word(ch);
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use std::ops::ControlFlow;

    use super::{RegionBuilder, SentenceText};

    proptest! {
        #[test]
        fn joint_scan_preserves_sentence_text_and_mappings(
            pieces in prop::collection::vec(
                prop_oneof![Just("가나다"), Just("가"), Just("!?"), Just("。“"),
                            Just("！」"), Just("  "), Just("\r\n"), Just("\u{2007}"),
                            Just("\t"), Just("a"), Just("1"), Just(".’"), Just("<")],
                1..48,
            ),
            erased in any::<u8>(),
        ) {
            let source = pieces.concat();
            let mut reference = RegionBuilder::new(&source);
            let mut actual = RegionBuilder::new(&source);
            let mut slow = SentenceText::default();
            let mut fast = SentenceText::default();
            let mut base = 0;
            for (index, piece) in pieces.into_iter().enumerate() {
                let end = base + piece.len();
                if index % 8 != usize::from(erased % 8) {
                    let mut start = base;
                    for (offset, ch) in piece.char_indices() {
                        if ch.is_whitespace() && slow.after_stop {
                            let at = base + offset;
                            reference.source(start..at);
                            start = at + ch.len_utf8();
                            reference.sentence_break(at..start);
                        }
                        slow.observe(ch);
                    }
                    reference.source(start..end);
                    fast.source(&mut actual, base..end);
                    prop_assert_eq!((fast.after_word, fast.after_stop), (slow.after_word, slow.after_stop));
                }
                base = end;
            }
            let snapshot = |region: super::super::LogicalRegion<'_>| {
                (region.text().to_owned(), region.mappings().collect::<Vec<_>>())
            };
            let expected = reference.flush(&mut |region| ControlFlow::Break(snapshot(region)));
            let observed = actual.flush(&mut |region| ControlFlow::Break(snapshot(region)));
            prop_assert_eq!(observed, expected);
        }
    }
}
