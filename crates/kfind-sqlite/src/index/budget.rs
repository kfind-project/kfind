use super::*;
use kfind::database::{Coverage, Policy, coverage};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    All,
    Empty,
    Restricted,
    Partial,
    CallerSql,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetStop {
    Exhausted,
    FullScan,
    Documents,
    Bytes,
    Timeout,
    Visitor,
}

/// One ordered search in a caller-owned read transaction. Discard on snapshot loss.
#[derive(Debug)]
pub struct CandidateBudget {
    pub policy: Policy,
    pub original: Option<Coverage>,
    pub selection: Selection,
    pub stop: BudgetStop,
    pub documents: usize,
    pub bytes: usize,
    pub last_verified: Option<i64>,
    pub incomplete: bool,
    started: Instant,
}

impl CandidateBudget {
    #[must_use]
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            original: None,
            selection: Selection::CallerSql,
            stop: BudgetStop::Exhausted,
            documents: 0,
            bytes: 0,
            last_verified: None,
            incomplete: false,
            started: Instant::now(),
        }
    }

    pub fn extend(&mut self, documents: usize, bytes: usize, time: Duration) {
        let p = &mut self.policy;
        p.max_candidate_documents = p
            .max_candidate_documents
            .map(|n| n.saturating_add(documents));
        p.max_candidate_bytes = p.max_candidate_bytes.map(|n| n.saturating_add(bytes));
        p.timeout = p.timeout.map(|t| t.saturating_add(time));
    }

    pub(super) fn expired(&mut self) -> bool {
        if self
            .policy
            .timeout
            .is_some_and(|t| self.started.elapsed() >= t)
        {
            self.stop = BudgetStop::Timeout;
            return true;
        }
        false
    }

    pub(super) fn admit(&mut self, size: usize) -> bool {
        if self.expired() {
            return false;
        }
        if self
            .policy
            .max_candidate_documents
            .is_some_and(|n| self.documents >= n)
        {
            self.stop = BudgetStop::Documents;
        } else if self
            .policy
            .max_candidate_bytes
            .is_some_and(|n| size > n.saturating_sub(self.bytes))
        {
            self.stop = BudgetStop::Bytes;
        } else {
            return true;
        }
        false
    }

    pub(super) fn commit(&mut self, id: i64, size: usize, incomplete: bool) {
        self.documents += 1;
        self.bytes += size;
        self.last_verified = Some(id);
        self.incomplete |= incomplete;
    }
}

impl IndexedStore<'_> {
    /// Resume in the same snapshot. A rejected full scan never opens the document query.
    pub fn search_with_budget(
        &self,
        matcher: &Matcher,
        options: impl Into<SearchOptions>,
        budget: &mut CandidateBudget,
        visit: impl FnMut(VerifiedDocument) -> ControlFlow<()>,
    ) -> Result<SearchStatus> {
        let options = options.into();
        let after = budget.last_verified.or(options.after_id);
        let plan = matcher.candidate_plan();
        budget.original = Some(coverage(&plan));
        let (sql, selection) = match options.mode {
            SearchMode::Scan => (SearchSql::scan(after), Selection::All),
            SearchMode::Indexed => SearchSql::indexed(self.db, &plan, after)?,
        };
        budget.selection = selection;
        budget.stop = BudgetStop::Exhausted;
        if selection == Selection::All && !budget.policy.allow_full_scan {
            budget.stop = BudgetStop::FullScan;
        }
        if budget.stop == BudgetStop::FullScan || budget.expired() {
            return Ok(SearchStatus {
                exhausted: false,
                structural_verification_incomplete: budget.incomplete,
            });
        }
        let mut stmt = self.db.prepare_cached(&sql.statement)?;
        let mut rows = stmt.query(params_from_iter(&sql.parameters))?;
        let mut status = verify_selected(
            &mut rows,
            matcher,
            options.max_matches_per_document,
            false,
            Some(budget),
            visit,
        )?;
        status.structural_verification_incomplete = budget.incomplete;
        Ok(status)
    }
}

/// The caller enforces scan policy before executing SQL and reopens rows after last_verified.
pub fn verify_rows_with_budget(
    rows: &mut Rows<'_>,
    matcher: &Matcher,
    max_matches_per_document: Option<usize>,
    budget: &mut CandidateBudget,
    visit: impl FnMut(VerifiedDocument) -> ControlFlow<()>,
) -> Result<SearchStatus> {
    budget.stop = BudgetStop::Exhausted;
    budget.selection = Selection::CallerSql;
    budget.original = None;
    let mut status = verify_selected(
        rows,
        matcher,
        max_matches_per_document,
        true,
        Some(budget),
        visit,
    )?;
    status.structural_verification_incomplete = budget.incomplete;
    Ok(status)
}
