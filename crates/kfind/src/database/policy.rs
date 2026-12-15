use super::{Page, Search};
use crate::{CandidateExpr, CandidatePlan, ScopedSearchResult};
use std::{
    iter::Peekable,
    num::NonZeroUsize,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    All,
    Empty,
    Restricted(usize),
}

impl Coverage {
    fn combine(self, other: Self, and: bool) -> Self {
        use Coverage::*;
        match (self, other, and) {
            (Empty, _, true) | (_, Empty, true) => Empty,
            (All, _, false) | (_, All, false) => All,
            (Restricted(a), Restricted(b), _) => Restricted(if and { a.max(b) } else { a.min(b) }),
            (Restricted(n), _, _) | (_, Restricted(n), _) => Restricted(n),
            _ => self,
        }
    }
}

#[must_use]
pub fn coverage(plan: &CandidatePlan<'_>) -> Coverage {
    use Coverage::*;
    let mut values = Vec::with_capacity(plan.nodes().len());
    for node in plan.nodes() {
        let value = match node {
            CandidateExpr::None => Empty,
            CandidateExpr::Contains(bytes) if !bytes.is_empty() => Restricted(bytes.len()),
            CandidateExpr::And(ids) => ids.iter().fold(All, |acc, &i| acc.combine(values[i], true)),
            CandidateExpr::Or(ids) => ids
                .iter()
                .fold(Empty, |acc, &i| acc.combine(values[i], false)),
            _ => All,
        };
        values.push(value);
    }
    values[plan.root()]
}

#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub allow_full_scan: bool,
    pub max_candidate_documents: Option<usize>,
    pub max_candidate_bytes: Option<usize>,
    pub timeout: Option<Duration>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            allow_full_scan: true,
            max_candidate_documents: None,
            max_candidate_bytes: None,
            timeout: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    Exhausted,
    Page,
    Documents,
    Bytes,
    Timeout,
}

#[derive(Debug)]
pub struct BudgetPage<K> {
    pub page: Page,
    pub reason: Stop,
    pub candidates: usize,
    pub bytes: usize,
    pub last_verified: Option<K>,
}

pub struct Session<'s, 'a, C, K> {
    search: &'s Search<'a, C>,
    pub original: Coverage,
    pub effective: Coverage,
    pub fallback: Option<&'static str>,
    pub bindings: usize,
    pub nodes: usize,
    policy: Policy,
    start: Instant,
    candidates: usize,
    bytes: usize,
    last: Option<K>,
}

impl<'a, C> Search<'a, C> {
    pub(crate) fn start<K>(
        &self,
        policy: Policy,
        fallback: Option<&'static str>,
        bindings: usize,
    ) -> Result<Session<'_, 'a, C, K>, &'static str> {
        let plan = self.matcher.candidate_plan(self.options);
        let original = coverage(&plan);
        let effective = if fallback.is_some() {
            Coverage::All
        } else {
            original
        };
        if !policy.allow_full_scan && effective == Coverage::All {
            return Err(fallback.unwrap_or("full candidate scan forbidden"));
        }
        Ok(Session {
            search: self,
            original,
            effective,
            fallback,
            bindings,
            nodes: plan.nodes().len(),
            policy,
            start: Instant::now(),
            candidates: 0,
            bytes: 0,
            last: None,
        })
    }
}

impl<C, K: Clone> Session<'_, '_, C, K> {
    /// Reuse both the session and the peekable cursor across pages.
    pub fn page<
        T: AsRef<str>,
        E: From<&'static str>,
        I: Iterator<Item = Result<(K, Vec<Option<T>>), E>>,
    >(
        &mut self,
        rows: &mut Peekable<I>,
        limit: NonZeroUsize,
        visit: impl FnMut(K, Vec<(usize, ScopedSearchResult)>) -> Result<(), E>,
    ) -> Result<BudgetPage<K>, E> {
        self.page_at(rows, limit, visit, Instant::now)
    }

    fn page_at<
        T: AsRef<str>,
        E: From<&'static str>,
        I: Iterator<Item = Result<(K, Vec<Option<T>>), E>>,
    >(
        &mut self,
        rows: &mut Peekable<I>,
        limit: NonZeroUsize,
        mut visit: impl FnMut(K, Vec<(usize, ScopedSearchResult)>) -> Result<(), E>,
        mut now: impl FnMut() -> Instant,
    ) -> Result<BudgetPage<K>, E> {
        let mut page = Page::default();
        let mut expired = || {
            self.policy
                .timeout
                .is_some_and(|d| now().duration_since(self.start) >= d)
        };
        let reason = loop {
            if expired() {
                break Stop::Timeout;
            }
            let next = rows.peek();
            if expired() {
                break Stop::Timeout;
            }
            let fields = match next {
                None => {
                    page.exhausted = true;
                    break Stop::Exhausted;
                }
                Some(Err(_)) => return Err(rows.next().unwrap().err().unwrap()),
                Some(Ok((_, fields))) => fields,
            };
            if self
                .policy
                .max_candidate_documents
                .is_some_and(|n| self.candidates >= n)
            {
                break Stop::Documents;
            }
            let Some(bytes) = fields
                .iter()
                .flatten()
                .try_fold(self.bytes, |n, t| n.checked_add(t.as_ref().len()))
            else {
                break Stop::Bytes;
            };
            if self.policy.max_candidate_bytes.is_some_and(|n| bytes > n) {
                break Stop::Bytes;
            }
            if fields.len() != self.search.fields {
                return Err("unexpected document field count".into());
            }
            let (key, values) = rows.next().unwrap()?;
            self.candidates = self.candidates.checked_add(1).ok_or("candidate overflow")?;
            self.bytes = bytes;
            let one =
                self.search
                    .page([Ok((key.clone(), values))], NonZeroUsize::MIN, &mut visit)?;
            self.last = Some(key);
            page.documents += one.documents;
            page.verification = page.verification.max(one.verification);
            page.presentation_limited |= one.presentation_limited;
            if expired() {
                break Stop::Timeout;
            }
            if page.documents == limit.get() {
                break Stop::Page;
            }
        };
        Ok(BudgetPage {
            page,
            reason,
            candidates: self.candidates,
            bytes: self.bytes,
            last_verified: self.last.clone(),
        })
    }
}

#[test]
fn timeout_after_fetch_preserves_the_row() {
    use crate::{Engine, SearchMode, SearchQueryOptions, SourceOptions};
    let matcher = Engine::new()
        .unwrap()
        .compile(
            "a",
            SearchQueryOptions {
                mode: SearchMode::Literal,
                ..Default::default()
            },
        )
        .unwrap();
    let search =
        crate::mysql::Search::new(&matcher, SourceOptions::default(), &["body"], 0).unwrap();
    let mut session = search
        .session(Policy {
            timeout: Some(Duration::from_secs(1)),
            ..Default::default()
        })
        .unwrap();
    let mut times = [session.start, session.start + Duration::from_secs(1)].into_iter();
    let mut rows = [Ok::<_, &'static str>((1, vec![Some("a")]))]
        .into_iter()
        .peekable();
    let page = session
        .page_at(
            &mut rows,
            NonZeroUsize::MIN,
            |_, _| panic!("deadline passed"),
            || times.next().unwrap(),
        )
        .unwrap();
    assert_eq!(page.reason, Stop::Timeout);
    assert_eq!(page.candidates, 0);
    assert_eq!(rows.next().unwrap().unwrap().0, 1);
}

#[test]
fn constants_do_not_weaken_a_surviving_conjunction() {
    use Coverage::*;
    assert_eq!(All.combine(Restricted(3), true), Restricted(3));
    assert_eq!(All.combine(Restricted(3), false), All);
    assert_eq!(Empty.combine(Restricted(3), true), Empty);
    assert_eq!(Empty.combine(Restricted(3), false), Restricted(3));
}
