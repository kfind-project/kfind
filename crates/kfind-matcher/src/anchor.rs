use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{collections::HashMap, error::Error, fmt, mem, ops::Range};

use crate::structured_profile::{self as profile, Stage};
use aho_corasick::{
    AhoCorasick, AhoCorasickBuilder, AhoCorasickKind, FindOverlappingIter, MatchKind,
};
use memchr::memmem::Finder;

const LAZY_AUTOMATON_WORK_BYTES: usize = 256 * 1024;
const MIN_AUTOMATON_INPUT_BYTES: usize = 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnchorHit {
    pub anchor_index: usize,
    pub span: Range<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnchorBuildLimits {
    pub max_anchors: usize,
    pub max_memory_bytes: usize,
}

impl Default for AnchorBuildLimits {
    fn default() -> Self {
        Self {
            max_anchors: 4_096,
            max_memory_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Debug)]
pub enum AnchorEngine {
    One {
        finder: Box<Finder<'static>>,
        anchor_len: usize,
    },
    Many {
        finders: Box<[Finder<'static>]>,
        automaton: OnceLock<Option<AhoCorasick>>,
        searched_work_bytes: AtomicUsize,
        max_memory_bytes: usize,
    },
}

impl AnchorEngine {
    pub fn new(anchors: &[Box<[u8]>]) -> Result<Self, AnchorBuildError> {
        Self::new_with_limits(anchors, AnchorBuildLimits::default())
    }

    pub fn new_with_limits(
        anchors: &[Box<[u8]>],
        limits: AnchorBuildLimits,
    ) -> Result<Self, AnchorBuildError> {
        validate_anchors(anchors, limits.max_anchors)?;
        Self::build(anchors, limits)
    }

    pub(crate) fn from_unique_anchors(
        anchors: &[&[u8]],
        limits: AnchorBuildLimits,
    ) -> Result<Self, AnchorBuildError> {
        if !anchors.is_empty() {
            validate_anchor_count(anchors.len(), limits.max_anchors)?;
        }
        if let Some(index) = anchors.iter().position(|anchor| anchor.is_empty()) {
            return Err(AnchorBuildError::EmptyAnchor(index));
        }
        Self::build(anchors, limits)
    }

    fn build(
        anchors: &[impl AsRef<[u8]>],
        limits: AnchorBuildLimits,
    ) -> Result<Self, AnchorBuildError> {
        let estimated = if anchors.len() == 1 {
            anchors[0].as_ref().len()
        } else {
            anchors.iter().fold(
                anchors.len().saturating_mul(size_of::<Finder>()),
                |sum, anchor| sum.saturating_add(anchor.as_ref().len()),
            )
        };
        if estimated > limits.max_memory_bytes {
            return Err(AnchorBuildError::MemoryLimit {
                estimated,
                limit: limits.max_memory_bytes,
            });
        }
        if anchors.len() == 1 {
            let anchor = anchors[0].as_ref();
            return Ok(Self::One {
                finder: Box::new(Finder::new(anchor).into_owned()),
                anchor_len: anchor.len(),
            });
        }
        Ok(Self::Many {
            finders: anchors
                .iter()
                .map(|anchor| Finder::new(anchor.as_ref()).into_owned())
                .collect(),
            automaton: OnceLock::new(),
            searched_work_bytes: AtomicUsize::new(0),
            max_memory_bytes: limits.max_memory_bytes,
        })
    }

    pub fn hits<'engine, 'haystack>(
        &'engine self,
        haystack: &'haystack [u8],
        at: usize,
    ) -> AnchorHits<'engine, 'haystack> {
        // 모든 앵커는 한 바이트 이상이므로 건너뛴 뒤 입력이 없으면 탐색도 끝난다.
        if at >= haystack.len() {
            return AnchorHits::Empty;
        }
        profile::record(Stage::AnchorRequest, haystack.len() - at);

        match self {
            Self::One { finder, anchor_len } => AnchorHits::One {
                finder,
                haystack,
                cursor: at,
                anchor_len: *anchor_len,
            },
            Self::Many {
                finders,
                automaton,
                searched_work_bytes,
                max_memory_bytes,
            } => {
                let matcher = automaton_for_search(
                    finders,
                    automaton,
                    searched_work_bytes,
                    *max_memory_bytes,
                    haystack.len() - at,
                );
                match matcher {
                    Some(matcher) => AnchorHits::Many {
                        offset: at,
                        matches: matcher.find_overlapping_iter(&haystack[at..]),
                        #[cfg(feature = "structured-profile")]
                        frontier: 0,
                        #[cfg(feature = "structured-profile")]
                        length: haystack.len() - at,
                    },
                    None => AnchorHits::Direct(DirectAnchorHits::new(finders, haystack, at)),
                }
            }
        }
    }

    pub(crate) fn first_line_local_start(&self, haystack: &[u8]) -> Option<usize> {
        profile::record(Stage::AnchorRequest, haystack.len());
        match self {
            Self::One { finder, .. } => find_with_frontier(finder, haystack),
            Self::Many {
                finders,
                automaton,
                searched_work_bytes,
                max_memory_bytes,
            } => {
                if let Some(matcher) = automaton_for_search(
                    finders,
                    automaton,
                    searched_work_bytes,
                    *max_memory_bytes,
                    haystack.len(),
                ) {
                    // Ties may choose another anchor ending at the same byte.
                    // A line-local anchor cannot move the result to another line.
                    let found = matcher.find(haystack);
                    profile::record(
                        Stage::AnchorFrontier,
                        found.map_or(haystack.len(), |hit| hit.end()),
                    );
                    return found.map(|hit| hit.start());
                }
                finders
                    .iter()
                    .filter_map(|finder| {
                        let start = find_with_frontier(finder, haystack)?;
                        Some((start + finder.needle().len(), start))
                    })
                    .min()
                    .map(|(_, start)| start)
            }
        }
    }

    #[must_use]
    pub fn memory_usage(&self) -> usize {
        match self {
            Self::One { anchor_len, .. } => *anchor_len,
            Self::Many {
                finders, automaton, ..
            } => {
                direct_memory_usage(finders)
                    + automaton
                        .get()
                        .and_then(Option::as_ref)
                        .map_or(0, AhoCorasick::memory_usage)
            }
        }
    }

    #[cfg(test)]
    fn find_overlapping(&self, haystack: &[u8], at: usize) -> Vec<AnchorHit> {
        self.hits(haystack, at).collect()
    }
}

fn automaton_for_search<'a>(
    finders: &[Finder<'static>],
    automaton: &'a OnceLock<Option<AhoCorasick>>,
    searched_work_bytes: &AtomicUsize,
    max_memory_bytes: usize,
    searched_bytes: usize,
) -> Option<&'a AhoCorasick> {
    if let Some(matcher) = automaton.get() {
        return matcher.as_ref();
    }
    let work_bytes = searched_bytes.saturating_mul(finders.len());
    let previous_work = searched_work_bytes
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            Some(current.saturating_add(work_bytes))
        })
        .unwrap_or_else(|current| current);
    let total_work = previous_work.saturating_add(work_bytes);
    // Building an automaton also scales with the number of anchors. A large
    // plan needs to see enough source even when one short search costs many scans.
    let promotion_work =
        LAZY_AUTOMATON_WORK_BYTES.max(MIN_AUTOMATON_INPUT_BYTES.saturating_mul(finders.len()));
    (total_work >= promotion_work)
        .then(|| {
            automaton.get_or_init(|| build_automaton(finders, max_memory_bytes, searched_bytes))
        })
        .and_then(Option::as_ref)
}

pub enum AnchorHits<'engine, 'haystack> {
    Empty,
    One {
        finder: &'engine Finder<'static>,
        haystack: &'haystack [u8],
        cursor: usize,
        anchor_len: usize,
    },
    Many {
        offset: usize,
        matches: FindOverlappingIter<'engine, 'haystack>,
        #[cfg(feature = "structured-profile")]
        frontier: usize,
        #[cfg(feature = "structured-profile")]
        length: usize,
    },
    Direct(DirectAnchorHits<'engine, 'haystack>),
}

impl Iterator for AnchorHits<'_, '_> {
    type Item = AnchorHit;

    fn next(&mut self) -> Option<Self::Item> {
        let hit = match self {
            Self::Empty => None,
            Self::One {
                finder,
                haystack,
                cursor,
                anchor_len,
            } => {
                let relative_start = find_with_frontier(finder, &haystack[*cursor..])?;
                let start = *cursor + relative_start;
                *cursor = start + 1;
                Some(AnchorHit {
                    anchor_index: 0,
                    span: start..start + *anchor_len,
                })
            }
            Self::Many {
                offset,
                matches,
                #[cfg(feature = "structured-profile")]
                frontier,
                #[cfg(feature = "structured-profile")]
                length,
            } => {
                let found = matches.next();
                #[cfg(feature = "structured-profile")]
                {
                    let end = found.map_or(*length, |hit| hit.end());
                    profile::record(Stage::AnchorFrontier, end - *frontier);
                    *frontier = end;
                }
                found.map(|matched| AnchorHit {
                    anchor_index: matched.pattern().as_usize(),
                    span: *offset + matched.start()..*offset + matched.end(),
                })
            }
            Self::Direct(matches) => matches.next(),
        };
        if let Some(hit) = &hit {
            profile::record(Stage::AnchorHit, hit.span.len());
        }
        hit
    }
}

fn find_with_frontier(finder: &Finder<'_>, haystack: &[u8]) -> Option<usize> {
    let start = finder.find(haystack);
    profile::record(
        Stage::AnchorFrontier,
        start.map_or(haystack.len(), |at| at + finder.needle().len()),
    );
    start
}

pub struct DirectAnchorHits<'engine, 'haystack> {
    finders: &'engine [Finder<'static>],
    haystack: &'haystack [u8],
    // 적중한 패턴의 인덱스와 다음 시작점만 유지한다.
    next_starts: Vec<(usize, usize)>,
}

impl<'engine, 'haystack> DirectAnchorHits<'engine, 'haystack> {
    fn new(finders: &'engine [Finder<'static>], haystack: &'haystack [u8], at: usize) -> Self {
        let mut next_starts = Vec::new();
        let input = &haystack[at..];
        // 짧은 원문은 후보마다 다시 훑기 전에 마지막 바이트가 존재하는지 확인한다.
        let suffix_mask = (input.len() < finders.len()).then(|| {
            profile::record(Stage::AnchorFrontier, input.len());
            let mut present = [false; 256];
            for &byte in input {
                present[usize::from(byte)] = true;
            }
            present
        });
        for (index, finder) in finders.iter().enumerate() {
            if let Some(mask) = &suffix_mask {
                let needle = finder.needle();
                if needle.len() > input.len()
                    || needle.last().is_some_and(|&byte| !mask[usize::from(byte)])
                {
                    continue;
                }
            }
            if let Some(start) = find_with_frontier(finder, input) {
                if next_starts.is_empty() {
                    next_starts.reserve_exact(finders.len());
                }
                next_starts.push((index, at + start));
            }
        }
        Self {
            finders,
            haystack,
            next_starts,
        }
    }
}

impl Iterator for DirectAnchorHits<'_, '_> {
    type Item = AnchorHit;

    fn next(&mut self) -> Option<Self::Item> {
        let (slot, &(anchor_index, start)) =
            self.next_starts
                .iter()
                .enumerate()
                .min_by_key(|&(_, &(index, start))| {
                    (start + self.finders[index].needle().len(), start)
                })?;
        let anchor_len = self.finders[anchor_index].needle().len();
        let next_at = start.saturating_add(1);
        if let Some(next) =
            find_with_frontier(&self.finders[anchor_index], &self.haystack[next_at..])
        {
            self.next_starts[slot].1 = next_at + next;
        } else {
            self.next_starts.swap_remove(slot);
        }
        Some(AnchorHit {
            anchor_index,
            span: start..start + anchor_len,
        })
    }
}

fn build_automaton(
    finders: &[Finder<'static>],
    max_memory_bytes: usize,
    searched_bytes: usize,
) -> Option<AhoCorasick> {
    let remaining_memory = max_memory_bytes.checked_sub(direct_memory_usage(finders))?;
    // All three aho-corasick representations retain a u32 length per pattern.
    if remaining_memory < finders.len().saturating_mul(size_of::<u32>()) {
        return None;
    }
    let build = |kind| {
        let matcher = AhoCorasickBuilder::new()
            .match_kind(MatchKind::Standard)
            .kind(kind)
            .build(finders.iter().map(Finder::needle))
            .ok()?;
        (matcher.memory_usage() <= remaining_memory).then_some(matcher)
    };
    // 짧은 입력을 반복해 전환한 경우에는 큰 전이표를 강제하지 않는다.
    if searched_bytes < MIN_AUTOMATON_INPUT_BYTES {
        return build(None);
    }
    // Different inflections often share both a long prefix and a small byte
    // alphabet. Check the table estimate before asking for a DFA.
    let mut alphabet = [false; 256];
    let mut states = 3usize;
    for finder in finders {
        states = states.saturating_add(finder.needle().len());
        for &byte in finder.needle() {
            alphabet[usize::from(byte)] = true;
        }
    }
    let stride = (1 + alphabet.into_iter().filter(|used| *used).count()).next_power_of_two();
    if states
        .saturating_mul(stride)
        .saturating_mul(size_of::<u32>())
        <= remaining_memory
        && let Some(matcher) = build(Some(AhoCorasickKind::DFA))
    {
        return Some(matcher);
    }
    build(None)
}

fn direct_memory_usage(finders: &[Finder<'static>]) -> usize {
    mem::size_of_val(finders)
        .saturating_add(finders.iter().map(|finder| finder.needle().len()).sum())
}

#[derive(Debug, Eq, PartialEq)]
pub enum AnchorBuildError {
    EmptySet,
    EmptyAnchor(usize),
    TooManyAnchors { actual: usize, limit: usize },
    MemoryLimit { estimated: usize, limit: usize },
    DuplicateAnchor { first: usize, duplicate: usize },
    Build(String),
}

impl fmt::Display for AnchorBuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySet => formatter.write_str("an anchor engine requires at least one anchor"),
            Self::EmptyAnchor(index) => write!(formatter, "anchor {index} is empty"),
            Self::TooManyAnchors { actual, limit } => {
                write!(formatter, "anchor count {actual} exceeds limit {limit}")
            }
            Self::MemoryLimit { estimated, limit } => write!(
                formatter,
                "anchor matcher requires approximately {estimated} bytes; limit is {limit}"
            ),
            Self::DuplicateAnchor { first, duplicate } => write!(
                formatter,
                "anchor {duplicate} duplicates anchor {first}; merge branch origins before matching"
            ),
            Self::Build(message) => write!(formatter, "failed to build anchor matcher: {message}"),
        }
    }
}

impl Error for AnchorBuildError {}

fn validate_anchor_count(count: usize, max_anchors: usize) -> Result<(), AnchorBuildError> {
    if count == 0 {
        return Err(AnchorBuildError::EmptySet);
    }
    if count > max_anchors {
        return Err(AnchorBuildError::TooManyAnchors {
            actual: count,
            limit: max_anchors,
        });
    }
    Ok(())
}

fn validate_anchors(anchors: &[Box<[u8]>], max_anchors: usize) -> Result<(), AnchorBuildError> {
    validate_anchor_count(anchors.len(), max_anchors)?;
    let mut seen = HashMap::<&[u8], usize>::with_capacity(anchors.len());
    for (index, anchor) in anchors.iter().enumerate() {
        if anchor.is_empty() {
            return Err(AnchorBuildError::EmptyAnchor(index));
        }
        if let Some(first) = seen.insert(anchor, index) {
            return Err(AnchorBuildError::DuplicateAnchor {
                first,
                duplicate: index,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchors(values: &[&str]) -> Vec<Box<[u8]>> {
        values.iter().map(|value| value.as_bytes().into()).collect()
    }

    #[test]
    fn first_line_local_anchor_preserves_the_first_candidate_line() {
        let matcher = AnchorEngine::new(&anchors(&["권한", "접근권한", "행정"])).unwrap();
        let head = b"first line\n";
        let body = "사용자 접근권한\n행정".as_bytes();
        let mut text = [head, body].concat();
        for minimum_bytes in [0, LAZY_AUTOMATON_WORK_BYTES] {
            text.resize(text.len().max(minimum_bytes), b' ');
            let start = matcher.first_line_local_start(&text).unwrap();
            assert!((head.len()..head.len() + "사용자 접근권한".len()).contains(&start));
        }
    }

    #[test]
    fn one_anchor_reports_overlapping_hits() {
        let matcher = AnchorEngine::new(&anchors(&["aba"])).unwrap();

        assert_eq!(
            matcher.find_overlapping(b"ababa", 0),
            [
                AnchorHit {
                    anchor_index: 0,
                    span: 0..3,
                },
                AnchorHit {
                    anchor_index: 0,
                    span: 2..5,
                },
            ]
        );
    }

    #[test]
    fn many_anchors_preserve_pattern_indices() {
        let matcher = AnchorEngine::new(&anchors(&["걸어", "걸었"])).unwrap();
        let haystack = "걸어서 걸었다".as_bytes();

        assert_eq!(
            matcher.find_overlapping(haystack, 0),
            [
                AnchorHit {
                    anchor_index: 0,
                    span: 0..6,
                },
                AnchorHit {
                    anchor_index: 1,
                    span: 10..16,
                },
            ]
        );
    }

    #[test]
    fn exhausted_input_skips_direct_anchor_setup() {
        let engine = AnchorEngine::new(&anchors(&["들", "들어", "들고"])).unwrap();
        let text = "바람이 분다.".as_bytes();
        assert!(matches!(engine.hits(text, text.len()), AnchorHits::Empty));
        assert!(matches!(engine.hits(b"", 0), AnchorHits::Empty));
    }

    #[test]
    fn short_direct_scan_keeps_overlaps_and_non_utf8_matches_after_offset() {
        let values = (0..=255)
            .map(|byte| Box::<[u8]>::from([byte]))
            .chain([
                Box::<[u8]>::from([0xff, 0xff]),
                Box::<[u8]>::from([0, 0xff]),
            ])
            .collect::<Vec<_>>();
        let engine = AnchorEngine::new(&values).unwrap();
        let reference = AhoCorasickBuilder::new()
            .match_kind(MatchKind::Standard)
            .build(&values)
            .unwrap();
        let text = [0x7f, 0, 0xff, 0xff, 0xff, 0];
        for at in 0..=text.len() {
            let expected = reference
                .find_overlapping_iter(&text[at..])
                .map(|hit| AnchorHit {
                    anchor_index: hit.pattern().as_usize(),
                    span: at + hit.start()..at + hit.end(),
                })
                .collect::<Vec<_>>();
            assert_eq!(engine.find_overlapping(&text, at), expected);
        }
    }

    #[test]
    fn direct_hits_keep_pattern_order_when_an_earlier_pattern_expires() {
        let values = anchors(&["x", "ba", "missing", "a"]);
        let matcher = AnchorEngine::new(&values).unwrap();
        let hits = matcher.find_overlapping(b"axbaba", 1);
        assert_eq!(
            hits.iter()
                .map(|h| (h.anchor_index, h.span.start))
                .collect::<Vec<_>>(),
            [(0, 1), (1, 2), (3, 3), (1, 4), (3, 5)]
        );
    }

    #[test]
    fn direct_hits_preserve_standard_overlapping_order() {
        let values = anchors(&["a", "ab", "ba", "aba"]);
        let matcher = AnchorEngine::new(&values).unwrap();
        let reference = AhoCorasickBuilder::new()
            .match_kind(MatchKind::Standard)
            .build(&values)
            .unwrap()
            .find_overlapping_iter(b"ababa")
            .map(|matched| AnchorHit {
                anchor_index: matched.pattern().as_usize(),
                span: matched.start()..matched.end(),
            })
            .collect::<Vec<_>>();

        assert_eq!(matcher.find_overlapping(b"ababa", 0), reference);
    }

    #[test]
    fn direct_estimate_matches_the_exact_limit_before_promotion() {
        let values = anchors(&["가", "걷다", "거리"]);
        let estimated = AnchorEngine::new(&values).unwrap().memory_usage();
        let build = |max_memory_bytes| {
            AnchorEngine::new_with_limits(
                &values,
                AnchorBuildLimits {
                    max_anchors: values.len(),
                    max_memory_bytes,
                },
            )
        };
        assert_eq!(
            build(estimated - 1).unwrap_err(),
            AnchorBuildError::MemoryLimit {
                estimated,
                limit: estimated - 1
            }
        );
        let engine = build(estimated).unwrap();
        let text = "가 걷다 거리 ".repeat(10000);
        assert_eq!(
            engine.find_overlapping(text.as_bytes(), 0),
            AnchorEngine::new(&values)
                .unwrap()
                .find_overlapping(text.as_bytes(), 0)
        );
        assert_eq!(engine.memory_usage(), estimated);
    }

    #[test]
    fn repeated_search_promotes_many_anchors_to_an_automaton() {
        let matcher = AnchorEngine::new(&anchors(&["needle", "other"])).unwrap();
        let haystack = vec![b'x'; LAZY_AUTOMATON_WORK_BYTES / 2];

        assert!(matcher.find_overlapping(&haystack, 0).is_empty());
        let AnchorEngine::Many { automaton, .. } = &matcher else {
            panic!("two anchors must use the adaptive engine");
        };
        assert!(automaton.get().is_some_and(Option::is_some));
    }

    #[test]
    fn repeated_short_searches_preserve_overlap_order_with_a_smaller_automaton() {
        let mut values = anchors(&["ba", "aba", "a"]);
        values.extend((0..1024).map(|i| format!("pattern-{i}").into_bytes().into_boxed_slice()));
        let short = AnchorEngine::new(&values).unwrap();
        let long = AnchorEngine::new(&values).unwrap();
        let mut input = b"ababa pattern-123".to_vec();
        input.resize(MIN_AUTOMATON_INPUT_BYTES / 4, b' ');
        let expected = short.find_overlapping(&input, 0);
        // ababa에서 7개, pattern의 a와 숫자 접두 1, 12, 123에서 4개가 일치한다.
        assert_eq!(expected.len(), 11);
        let direct_bytes = short.memory_usage();
        for _ in 0..3 {
            assert_eq!(short.find_overlapping(&input, 0), expected);
        }
        assert!(short.memory_usage() > direct_bytes);
        input.resize(MIN_AUTOMATON_INPUT_BYTES, b' ');
        assert_eq!(long.find_overlapping(&input, 0), expected);
        assert_eq!(short.find_overlapping(&input, 0), expected);
        assert!(short.memory_usage() < long.memory_usage());
    }

    #[test]
    fn short_inputs_amortize_a_large_plan_without_changing_hits() {
        let values = (0..1_024)
            .map(|index| format!("anchor{index}").into_bytes().into_boxed_slice())
            .collect::<Vec<_>>();
        let matcher = AnchorEngine::new(&values).unwrap();
        let AnchorEngine::Many { automaton, .. } = &matcher else {
            panic!("the large plan must use the adaptive engine");
        };
        let mut input = b"anchor18 anchor1023".to_vec();
        input.resize(LAZY_AUTOMATON_WORK_BYTES / values.len(), b' ');
        let direct = matcher.find_overlapping(&input, 0);
        assert!(!direct.is_empty());
        assert!(automaton.get().is_none());

        input.resize(MIN_AUTOMATON_INPUT_BYTES, b' ');
        assert_eq!(matcher.find_overlapping(&input, 0), direct);
        assert!(automaton.get().is_some_and(Option::is_some));
    }

    #[test]
    fn automaton_promotion_preserves_the_matcher_memory_limit() {
        let values = anchors(&["needle", "other"]);
        let direct_memory = AnchorEngine::new(&values).unwrap().memory_usage();
        let matcher = AnchorEngine::new_with_limits(
            &values,
            AnchorBuildLimits {
                max_anchors: values.len(),
                max_memory_bytes: direct_memory,
            },
        )
        .unwrap();
        let haystack = vec![b'x'; LAZY_AUTOMATON_WORK_BYTES / values.len()];

        assert!(matcher.find_overlapping(&haystack, 0).is_empty());
        let AnchorEngine::Many { automaton, .. } = &matcher else {
            panic!("two anchors must use the adaptive engine");
        };
        assert!(automaton.get().is_some_and(Option::is_none));
        assert_eq!(matcher.memory_usage(), direct_memory);
    }

    #[test]
    fn search_start_is_an_absolute_byte_offset() {
        let matcher = AnchorEngine::new(&anchors(&["가"])).unwrap();

        assert_eq!(
            matcher.find_overlapping("가 가".as_bytes(), 3),
            [AnchorHit {
                anchor_index: 0,
                span: 4..7,
            }]
        );
    }

    #[test]
    fn duplicate_anchors_are_rejected() {
        let error = AnchorEngine::new(&anchors(&["걷", "걷"])).unwrap_err();

        assert_eq!(
            error,
            AnchorBuildError::DuplicateAnchor {
                first: 0,
                duplicate: 1,
            }
        );
    }

    #[test]
    fn limits_are_checked_without_truncating() {
        let values = anchors(&["걷", "걸"]);
        let count_error = AnchorEngine::new_with_limits(
            &values,
            AnchorBuildLimits {
                max_anchors: 1,
                max_memory_bytes: usize::MAX,
            },
        )
        .unwrap_err();
        assert_eq!(
            count_error,
            AnchorBuildError::TooManyAnchors {
                actual: 2,
                limit: 1,
            }
        );

        let memory_error = AnchorEngine::new_with_limits(
            &anchors(&["걷"]),
            AnchorBuildLimits {
                max_anchors: 1,
                max_memory_bytes: 1,
            },
        )
        .unwrap_err();
        assert_eq!(
            memory_error,
            AnchorBuildError::MemoryLimit {
                estimated: "걷".len(),
                limit: 1,
            }
        );
    }
}
