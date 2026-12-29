use super::MorphMatcher;
use crate::{AnchorHit, AnchorHits, boundary::next_character_with_end};
use kfind_query::NormalizationMode;
use memchr::memchr;
use std::iter::Peekable;
use unicode_normalization::char::compose;

pub(super) fn compose_tail(text: &str) -> std::borrow::Cow<'_, str> {
    let mut result = String::new();
    let mut last = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((start, mut ch)) = chars.next() {
        if !matches!(ch, '가'..='힣' | '\u{1100}'..='\u{1112}') {
            continue;
        }
        let mut end = start;
        while let Some(&(at, part @ ('\u{1161}'..='\u{1175}' | '\u{11a8}'..='\u{11c2}'))) =
            chars.peek()
            && let Some(composed) = compose(ch, part)
        {
            ch = composed;
            end = at + part.len_utf8();
            chars.next();
        }
        if end != start {
            if last == 0 {
                result.reserve(text.len());
            }
            result.push_str(&text[last..start]);
            result.push(ch);
            last = end;
        }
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

/// 완성형과 받침 분리형의 둘째 바이트, 초성 자모의 셋째 바이트를 대조한다.
#[derive(Debug)]
pub(super) struct StartBytes {
    syllable_start: u8,
    syllable: u8,
    alternate: u8,
    third: Option<u8>,
    shared_lead: bool,
    leading_jamo: u8,
    common_end: Option<u8>,
}

impl StartBytes {
    pub(super) fn from_anchors(anchors: &[&[u8]]) -> Option<Self> {
        let mut required = None;
        let mut third = None;
        let mut end = None;
        let mut shared = true;
        let mut shared_lead = true;
        let mut previous = None;
        let mut leading_jamo = None;
        for anchor in anchors {
            // Composition cannot remove an ASCII separator within an anchor.
            if anchor.iter().any(u8::is_ascii) {
                return None;
            }
            // 같은 어간에 어미만 달리 붙은 앵커는 첫 음절을 다시 분해하지 않는다.
            let prefix = anchor.get(..3)?;
            if previous == Some(prefix) {
                continue;
            }
            previous = Some(prefix);
            let (_, first) = next_character_with_end(anchor, 0)?;
            if ('\u{1100}'..='\u{1112}').contains(&first) {
                if *leading_jamo.get_or_insert(anchor[2]) != anchor[2] {
                    return None;
                }
                continue;
            }
            let parts = kfind_morph::decompose_syllable(first)?;
            let lv = kfind_morph::drop_final(first).unwrap_or(first);
            shared &= first == lv && *end.get_or_insert(anchor[2]) == anchor[2];
            // Modern leading jamo U+1100..U+1112 encode as E1 84 80..92.
            let mut buf = [0; 4];
            let lv_bytes = lv.encode_utf8(&mut buf).as_bytes();
            let leading = 0x80 + parts.choseong;
            if *leading_jamo.get_or_insert(leading) != leading {
                return None;
            }
            let (first, second, other) =
                required.get_or_insert((anchor[0], anchor[1], lv_bytes[1]));
            shared_lead &= *first == anchor[0] && *first == lv_bytes[0];
            // 완성형과 받침을 분리한 표기의 둘째 바이트를 함께 모은다.
            for byte in [anchor[1], lv_bytes[1]] {
                if byte != *second && byte != *other {
                    if *second == *other {
                        *other = byte;
                    } else if *third.get_or_insert(byte) != byte {
                        return None;
                    }
                }
            }
        }
        let (syllable_start, syllable, alternate) = required?;
        Some(Self {
            syllable_start,
            syllable,
            alternate,
            third,
            shared_lead,
            leading_jamo: leading_jamo?,
            common_end: if shared { end } else { None },
        })
    }

    fn skip_to_continuation(&self, bytes: &[u8]) -> usize {
        if let Some(third) = self.third {
            return self.skip_three(bytes, third);
        }
        let first = if self.syllable == self.alternate {
            memchr::memchr2(self.syllable, self.leading_jamo, bytes)
        } else {
            memchr::memchr3(self.syllable, self.alternate, self.leading_jamo, bytes)
        };
        first.map_or(bytes.len(), |i| i.saturating_sub(2))
    }

    // 완성형 세 종류와 초성 자모를 두 번에 찾는다. 앞에서 일치할 때는
    // 뒤쪽까지 미리 읽지 않도록 두 검색을 같은 구간 안에서 진행한다.
    #[inline(never)]
    fn skip_three(&self, bytes: &[u8], third: u8) -> usize {
        let mut start = 0;
        let mut end = 128.min(bytes.len());
        while start < end {
            let chunk = &bytes[start..end];
            let syllable =
                memchr::memchr3(self.syllable, self.alternate, third, chunk).unwrap_or(chunk.len());
            let first = memchr(self.leading_jamo, &chunk[..syllable]).unwrap_or(syllable);
            if first < chunk.len() {
                return (start + first).saturating_sub(2);
            }
            start = end;
            end = (end * 2).min(bytes.len());
        }
        bytes.len()
    }

    // 짧은 입력에도 쓰이는 반복자 생성 경로와 두 번의 바이트 검색을 분리한다.
    #[inline(never)]
    fn skip(&self, bytes: &[u8], check_pair: bool) -> usize {
        // 받침 분리 시 첫 바이트까지 달라질 수 있어 완성형의 첫 바이트로 좁히지 않는다.
        if !self.shared_lead || self.third.is_some() {
            return self.skip_to_continuation(bytes);
        }
        if self.syllable != self.alternate {
            let at = self.skip_to_continuation(bytes);
            let rest = &bytes[at..];
            // 첫 후보가 바로 앞에 있으면 두 검색기를 준비할 필요가 없다.
            let starts_pair =
                |a, b| a == self.syllable_start && (b == self.syllable || b == self.alternate);
            if !check_pair || rest.len() < 3 || rest[0] == 0xe1 || starts_pair(rest[0], rest[1]) {
                return at;
            }
            if starts_pair(rest[1], rest[2]) {
                return at + 1;
            }
            return at + self.skip_disjoint_prefix(rest);
        }
        let Some(i) = memchr::memchr2(self.syllable, self.leading_jamo, bytes) else {
            return bytes.len();
        };
        let at = i.saturating_sub(2);
        if bytes[at] == 0xe1 {
            return at;
        }
        if bytes[at] == self.syllable_start {
            // ‘이’의 첫째·셋째 바이트는 ‘초’의 첫째·둘째 바이트와 같다.
            if check_pair && bytes.get(at + 1) != Some(&self.syllable) {
                return at + self.skip_disjoint_prefix(&bytes[at..]);
            }
            return at;
        }
        // 초성 끝 바이트만 겹쳤다면 완성형의 둘째 바이트는 아직 나타나지 않았다.
        let need_continuation = bytes[i] != self.syllable;
        let required = if need_continuation {
            self.syllable
        } else {
            self.syllable_start
        };
        match memchr::memchr2(required, 0xe1, &bytes[at..]) {
            Some(j) if need_continuation && bytes[at + j] != 0xe1 => (at + j).saturating_sub(1),
            Some(j)
                if check_pair
                    && bytes[at + j] == self.syllable_start
                    && bytes.get(at + j + 1) != Some(&self.syllable) =>
            {
                // 서로 다른 글자에 걸린 두 바이트는 공통 접두가 아니다.
                at + j + self.skip_disjoint_prefix(&bytes[at + j..])
            }
            Some(j) => at + j,
            None => bytes.len(),
        }
    }

    #[inline(never)]
    fn skip_disjoint_prefix(&self, bytes: &[u8]) -> usize {
        // 받침 없는 같은 글자로 시작하면 마지막 바이트만으로도 위치를 좁힐 수 있다.
        if let Some(last) = self.common_end {
            match memchr::memchr2(last, 0xe1, bytes) {
                None => return bytes.len(),
                Some(i) if bytes[i] == 0xe1 => return i,
                Some(i) if i >= 2 && bytes[i - 2..i] == [self.syllable_start, self.syllable] => {
                    return i - 2;
                }
                Some(_) => {}
            }
        }
        let pair = [self.syllable_start, self.syllable];
        let finder = memchr::memmem::Finder::new(&pair);
        let other_pair = [self.syllable_start, self.alternate];
        let other =
            (self.alternate != self.syllable).then(|| memchr::memmem::Finder::new(&other_pair));
        // 가까운 일치에서 남은 문서 전체를 읽지 않도록 탐색 구간을 점차 늘린다.
        let mut start = 0;
        let mut end = 128.min(bytes.len());
        loop {
            let chunk = &bytes[start..end];
            let limit = memchr(0xe1, chunk).unwrap_or(chunk.len());
            let first = finder.find(&chunk[..limit]).unwrap_or(limit);
            // 첫 바이트는 연속 바이트가 될 수 없어 두 쌍이 겹치지 않는다.
            if let Some(found) = other.as_ref().and_then(|f| f.find(&chunk[..first])) {
                return start + found;
            }
            if first < limit {
                return start + first;
            }
            if limit < chunk.len() || end == bytes.len() {
                return start + limit;
            }
            // 두 바이트가 구간 경계에 걸칠 수 있다.
            start = end - 1;
            end = (end * 2).min(bytes.len());
        }
    }
}

#[test]
fn two_prefixes_preserve_each_spelling_and_chunk_boundaries() {
    use unicode_normalization::UnicodeNormalization;

    for (left, right, noise) in [
        ("찬", "채운", "바람이 분다. "),
        // ‘형’의 끝 바이트가 ‘한’의 둘째 바이트와 같다.
        ("한", "했", "형 "),
        ("한", "했", "바람이 분다. "),
        ("건", "겐", "바람이 분다. "),
    ] {
        let start = StartBytes::from_anchors(&[left.as_bytes(), right.as_bytes()]).unwrap();
        let prefix = noise.repeat(256);
        assert_eq!(start.skip(prefix.as_bytes(), true), prefix.len());
        for word in [left, right] {
            let nfd: String = word.nfd().collect();
            let mixed = format!(
                "{}{}",
                nfd.chars().take(2).nfc().collect::<String>(),
                &nfd[6..]
            );
            for tail in [word, &mixed, &nfd] {
                let after_noise = format!("{prefix}{tail}");
                assert_eq!(start.skip(after_noise.as_bytes(), true), prefix.len());
                for n in [0, 1, 126, 127, 128, 255, 256, 511, 1023] {
                    let text = format!("{}{tail}", " ".repeat(n));
                    assert!(start.skip(text.as_bytes(), true) <= n);
                    assert!(start.skip_to_continuation(text.as_bytes()) <= n);
                }
            }
        }
    }
    assert!(StartBytes::from_anchors(&["차".as_bytes(), "카".as_bytes()]).is_none());
    for anchors in [["ᄏ", "차", "채"], ["차", "채", "ᄏ"], ["차", "채", "채 "]] {
        assert!(StartBytes::from_anchors(&anchors.map(str::as_bytes)).is_none());
    }
}

#[test]
fn three_continuations_preserve_each_spelling_and_leading_jamo() {
    use unicode_normalization::UnicodeNormalization;

    for (words, prefix) in [
        (["크", "컸", "키"], "바람이 분다. "),
        (["차", "채", "치"], "마루 "),
    ] {
        let start = StartBytes::from_anchors(&words.map(str::as_bytes)).unwrap();
        let noise = prefix.repeat(4096);
        assert_eq!(start.skip(noise.as_bytes(), true), noise.len());
        for word in words {
            let nfd: String = word.nfd().collect();
            let mixed = format!(
                "{}{}",
                nfd.chars().take(2).nfc().collect::<String>(),
                &nfd[6..]
            );
            for tail in [word, &mixed, &nfd] {
                for n in [0, 1, 126, 127, 128, 255, 256, 511, 1023, noise.len()] {
                    let text = format!("{}{tail}", " ".repeat(n));
                    assert!(start.skip(text.as_bytes(), true) <= n);
                }
            }
        }
    }
    assert!(StartBytes::from_anchors(&["차", "채", "치", "초"].map(str::as_bytes)).is_none());
}

#[test]
fn split_final_prefix_keeps_all_hangul_spellings() {
    use unicode_normalization::UnicodeNormalization;

    let prefix = "바람이 분다. ".repeat(128);
    let mut checked = 0;
    for ch in '가'..='힣' {
        let Some(lv) = kfind_morph::drop_final(ch) else {
            continue;
        };
        let word = ch.to_string();
        if word.as_bytes()[1] == lv.to_string().as_bytes()[1] {
            continue;
        }
        let nfd: String = word.nfd().collect();
        let mixed = format!("{lv}{}", nfd.chars().last().unwrap());
        let start = StartBytes::from_anchors(&[word.as_bytes(), nfd.as_bytes()]).unwrap();
        for tail in [&word, &mixed, &nfd] {
            let text = format!("{prefix}{tail}");
            assert!(start.skip(text.as_bytes(), true) <= prefix.len(), "{tail}");
            assert!(
                start.skip_to_continuation(text.as_bytes()) <= prefix.len(),
                "{tail}"
            );
        }
        if matches!(ch, '쫄' | '쫑' | '쫀') {
            assert_eq!(start.skip(prefix.as_bytes(), true), prefix.len());
        }
        checked += 1;
    }
    assert_eq!(checked, 2100);
}

#[test]
fn unrelated_decomposed_text_skips_to_the_first_possible_leading_jamo() {
    use unicode_normalization::UnicodeNormalization;

    let prefix: String = "비를 보다. ".repeat(128).nfd().collect();
    let nfd: String = "가다".nfd().collect();
    let start = StartBytes::from_anchors(&["가다".as_bytes(), nfd.as_bytes()]).unwrap();
    assert_eq!(start.skip(prefix.as_bytes(), true), prefix.len());
    assert_eq!(
        start.skip(format!("{prefix}{nfd}").as_bytes(), true),
        prefix.len()
    );
}

#[test]
fn separate_byte_matches_do_not_start_a_syllable() {
    use unicode_normalization::UnicodeNormalization;

    // 이는 찌의 첫 바이트, 바는 둘째 바이트만 공유한다.
    let prefix = "바람이 분다. ".repeat(4096);
    for (word, mixed) in [
        ("찔뚝", "찔뚝"),
        ("찝쩍", "찝쩍"),
        ("찡긋", "찡긋"),
        ("씨근", "씨근"),
        ("찌개", "찌개"),
    ] {
        let nfd: String = word.nfd().collect();
        let start = StartBytes::from_anchors(&[word.as_bytes(), nfd.as_bytes()]).unwrap();
        for len in [127, 128, 255, 256] {
            let prefix = " ".repeat(len);
            for tail in [word, mixed, &nfd] {
                assert_eq!(
                    start.skip_disjoint_prefix(format!("{prefix}{tail}").as_bytes()),
                    len
                );
            }
        }
        for tail in ["", word, mixed, &nfd] {
            let text = format!("{prefix}{tail}");
            assert_eq!(start.skip(text.as_bytes(), true), prefix.len(), "{tail}");
        }
    }
}

#[test]
fn promoted_short_queries_skip_unrelated_hangul_before_scanning() {
    use kfind_query::{CompileOptions, LexiconQueryAnalyzer, Lexicons, compile_query};
    use std::sync::Arc;
    use unicode_normalization::UnicodeNormalization;

    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let prefix = "바람이 분다. ".repeat(4096);
    for query in ["v:초대하다", "v:촐촐하다"] {
        let plan = compile_query(query, &options, &analyzer).unwrap();
        let matcher = MorphMatcher::new(Arc::new(plan)).unwrap();
        let engine = matcher.anchor_engine();
        let crate::AnchorEngine::Many { automaton, .. } = engine else {
            panic!("multiple inflections");
        };
        for _ in 0..1024 {
            if automaton.get().is_some() {
                break;
            }
            assert!(engine.hits(&[b'x'; 256], 0).next().is_none());
        }
        assert!(automaton.get().is_some_and(Option::is_some));
        let word = query.strip_prefix("v:").unwrap();
        for tail in [String::new(), word.to_owned(), word.nfd().collect()] {
            let input = format!("{prefix}{tail}");
            let mut hits = CanonicalHits::new(&matcher, input.as_bytes(), 0);
            assert_eq!(hits.at, prefix.len(), "{query}");
            assert_eq!(
                hits.next().map(|h| h.span.start),
                (!tail.is_empty()).then_some(prefix.len())
            );
        }
    }
}

#[test]
fn common_prefix_skips_unrelated_syllables_with_shared_continuation_bytes() {
    use unicode_normalization::UnicodeNormalization;

    for (word, mixed) in [
        ("같이", "같이"),
        ("강물", "강물"),
        ("언뜻", "언뜻"),
        ("얼씬", "얼씬"),
    ] {
        let nfd: String = word.nfd().collect();
        let start = StartBytes::from_anchors(&[word.as_bytes(), nfd.as_bytes()]).unwrap();
        // 바와 가는 둘째 바이트가 같고, 다의 둘째 바이트는 초성 ᄋ의 셋째와 같다.
        let prefix = "바람이 분다. ".repeat(4096);
        for tail in ["", word, mixed, &nfd] {
            let text = format!("{prefix}{tail}");
            assert_eq!(start.skip(text.as_bytes(), true), prefix.len(), "{tail}");
        }
    }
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
        let at = match (&matcher.mixed_start, bytes.get(at..)) {
            (Some(start), Some(rest))
                if matcher.canonical() && rest.len() > matcher.max_anchor_end_from_token_start =>
            {
                // 단문에서 만든 자동자도 긴 원문의 무관한 앞부분을 다시 읽지 않는다.
                let check_pair = matches!(&matcher.anchor_engine, crate::AnchorEngine::Many { .. });
                at + start.skip(rest, check_pair)
            }
            _ => at,
        };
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
        // A syllable starting before the edge can consume up to nine bytes.
        // Keep common blocks local and size the fallback to the anchor overlap.
        let capacity = (self.bytes.len() - base).min(limit - base + 8);
        const INLINE: usize = 256;
        let mut local = [0; INLINE];
        let mut large;
        let text = if capacity <= local.len() {
            &mut local[..capacity]
        } else {
            large = vec![0; capacity];
            &mut large[..]
        };
        // Each composition consumes at least six source bytes. Its last jamo
        // starts three bytes before the recorded source end.
        let mut inline = [(0, 0); INLINE / 6];
        let mut overflow;
        let changes = if capacity <= INLINE {
            &mut inline[..]
        } else {
            overflow = vec![(0, 0); capacity / 6];
            &mut overflow[..]
        };
        let mut count = 0;
        let mut written = 0;
        let mut unchanged = base;
        while pos < limit {
            let Some((next, ch, last)) = syllable(self.bytes, pos) else {
                pos += 1;
                continue;
            };
            if last.is_some() {
                let cut = written + pos - unchanged;
                text[written..cut].copy_from_slice(&self.bytes[unchanged..pos]);
                written = cut + ch.encode_utf8(&mut text[cut..]).len();
                changes[count] = (written, next);
                count += 1;
                unchanged = next;
            }
            pos = next;
        }
        if count == 0 {
            return;
        }
        let size = written + pos - unchanged;
        text[written..size].copy_from_slice(&self.bytes[unchanged..pos]);
        let changes = &changes[..count];
        let mut hits = Vec::new();
        for mut hit in self.matcher.anchor_engine.hits(&text[..size], 0) {
            let preceding = &changes[..changes.partition_point(|c| c.0 <= hit.span.end)];
            let Some(&(cut, source_end)) = preceding.last() else {
                continue;
            };
            if cut <= hit.span.start || !(jamo..end).contains(&(source_end - 3)) {
                continue;
            }
            let start = preceding[..preceding.partition_point(|c| c.0 <= hit.span.start)]
                .last()
                .map_or(base + hit.span.start, |&(at, raw)| {
                    raw + (hit.span.start - at)
                });
            hit.span = start..source_end + (hit.span.end - cut);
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
            let jamo = self.cursor + i;
            if let Some(start) = &self.matcher.mixed_start {
                // Include the overlap: an earlier syllable may start an anchor
                // whose final jamo belongs to this block.
                let base = self
                    .at
                    .max(jamo.saturating_sub(self.matcher.max_anchor_end_from_token_start));
                let base = self.bytes[base..jamo]
                    .iter()
                    .rposition(u8::is_ascii)
                    .map_or(base, |i| base + i + 1);
                let candidate = base + start.skip_to_continuation(&self.bytes[base..limit]);
                if candidate > jamo {
                    self.cursor = candidate;
                    continue;
                }
            }
            self.scan(jamo);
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
