use kfind_matcher::structured::{InputFormat, ProjectedMatch, SearchFeatures, SearchProgram};
pub use kfind_query::SearchMode;
use kfind_query::{CompileOptions, QueryPlan, compile_literal_query, compile_query};
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::sync::Arc;

pub use kfind_matcher::structured::{ComponentRequirement, SearchPolicyError};
pub use kfind_matcher::structured::{SearchEnumeration, SearchProgress};

use crate::{
    CandidatePlan, CompileMatcherError, Engine, InputScope, MatchLimitExceeded, Matcher,
    PredicateFrames, SearchDiagnostics,
};

/// Selects the search behavior shared by one-shot and prepared queries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchQueryOptions {
    pub mode: SearchMode,
    pub derived: bool,
    pub max_gap: Option<usize>,
    pub fuzzy: bool,
    pub precise: bool,
}

impl SearchQueryOptions {
    /// Validates input-independent policy and identifies queries that use the lexicon.
    pub fn requires_lexicon(self) -> Result<bool, SearchCompileError> {
        self.features().map(|(_, compile)| compile.is_some())
    }

    fn features(self) -> Result<(SearchFeatures, Option<CompileOptions>), SearchCompileError> {
        if self.mode == SearchMode::Literal {
            if self.derived || self.max_gap.is_some() || self.fuzzy || self.precise {
                return Err(SearchCompileError::LiteralSearchOptions);
            }
            return Ok((SearchFeatures::default(), None));
        }
        let compile = self.mode.compile_options(self.derived, self.max_gap);
        SearchFeatures::validate(
            compile.boundary,
            compile.normalization,
            self.fuzzy,
            self.precise,
        )
        .map(|features| (features, Some(compile)))
        .map_err(SearchCompileError::Policy)
    }
}

/// Invalid settings or query compilation failure in the scoped search API.
#[derive(Debug)]
#[non_exhaustive]
pub enum SearchCompileError {
    Query(CompileMatcherError),
    LiteralSearchOptions,
    Policy(SearchPolicyError),
}

impl Display for SearchCompileError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Query(error) => Display::fmt(error, formatter),
            Self::LiteralSearchOptions => {
                formatter.write_str("literal search cannot use morphology options")
            }
            Self::Policy(error) => Display::fmt(error, formatter),
        }
    }
}

impl Error for SearchCompileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Query(error) => Some(error),
            Self::Policy(error) => Some(error),
            _ => None,
        }
    }
}

/// A resource-independent query plan built before component loading.
pub struct PreparedSearchQuery {
    plan: Arc<QueryPlan>,
    features: SearchFeatures,
}

impl PreparedSearchQuery {
    /// Compile with syntax alone for Precise, even if frames are installed.
    pub fn compile_syntax(self, engine: &Engine) -> Result<SearchMatcher, SearchCompileError> {
        self.compile_with_frames(engine, None)
    }

    #[must_use]
    pub fn component_requirement(&self) -> ComponentRequirement {
        self.features.component_requirement(&self.plan)
    }

    /// Indicates whether a profile supplying predicate frames must load them for this query.
    #[must_use]
    pub fn uses_predicate_frames(&self) -> bool {
        self.features.precise()
    }

    /// Compiles with the component resource installed in the supplied engine.
    pub fn compile(self, engine: &Engine) -> Result<SearchMatcher, SearchCompileError> {
        let frames = if self.uses_predicate_frames() {
            engine.predicate_frames.clone()
        } else {
            None
        };
        self.compile_with_frames(engine, frames)
    }

    pub(crate) fn compile_with_frames(
        self,
        engine: &Engine,
        frames: Option<Arc<PredicateFrames>>,
    ) -> Result<SearchMatcher, SearchCompileError> {
        if engine.component_resource.is_none()
            && self.component_requirement() == ComponentRequirement::Required
        {
            return Err(SearchCompileError::Query(
                CompileMatcherError::ComponentResourceRequired,
            ));
        }
        let program = SearchProgram::compile(
            self.plan,
            engine.component_resource.clone(),
            self.features,
            frames,
        )
        .map_err(|error| SearchCompileError::Query(error.into()))?;
        Ok(SearchMatcher { program })
    }
}

#[derive(Default, Debug)]
pub(crate) struct LastPredicate(std::sync::Mutex<Option<PredicatePlan>>);

#[derive(Debug)]
struct PredicatePlan {
    options: SearchQueryOptions,
    plan: std::sync::Weak<QueryPlan>,
}

impl Clone for LastPredicate {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Engine {
    /// Enable Fuzzy and include common-noun corrections of possible proper names.
    pub fn prepare_fuzzy_recall(
        &self,
        query: &str,
        mut options: SearchQueryOptions,
    ) -> Result<PreparedSearchQuery, SearchCompileError> {
        options.fuzzy = true;
        let mut prepared = self.prepare_search_query(query, options)?;
        prepared.features = prepared.features.with_fuzzy_recall();
        Ok(prepared)
    }

    /// Prepares a search query for reuse.
    pub fn compile(
        &self,
        query: &str,
        options: SearchQueryOptions,
    ) -> Result<SearchMatcher, SearchCompileError> {
        if options.mode == SearchMode::Literal || options.fuzzy || options.precise {
            return self.prepare_search_query(query, options)?.compile(self);
        }
        // Only immutable programs are shared. Contending callers can always compile
        // independently and never wait for a different query to finish.
        if let Some(plan) = self.last_predicate.0.try_lock().ok().and_then(|slot| {
            slot.as_ref()
                .filter(|entry| entry.options == options)?
                .plan
                .upgrade()
        }) && plan.raw_query.as_ref() == query
        {
            return PreparedSearchQuery {
                plan,
                features: options.features()?.0,
            }
            .compile(self);
        }
        let matcher = self.prepare_search_query(query, options)?.compile(self)?;
        let plan = matcher.program.standard().plan();
        if let [atom] = plan.atoms.as_slice()
            && plan.graph.is_none()
            && atom.analyses.iter().any(|a| {
                matches!(&a.morphology,
                kfind_query::Morphology::Predicate(p) if !p.derivations.is_empty())
            })
            && let Ok(mut slot) = self.last_predicate.0.try_lock()
        {
            *slot = Some(PredicatePlan {
                options,
                plan: Arc::downgrade(plan),
            });
        }
        Ok(matcher)
    }

    pub(crate) fn prepare_search_query(
        &self,
        query: &str,
        options: SearchQueryOptions,
    ) -> Result<PreparedSearchQuery, SearchCompileError> {
        let (features, compile) = options.features()?;
        let Some(compile) = compile else {
            let plan = compile_literal_query(query, &self.analyzer)
                .map_err(|error| SearchCompileError::Query(error.into()))?;
            return Ok(PreparedSearchQuery {
                plan: Arc::new(plan),
                features,
            });
        };
        let plan = compile_query(query, &compile, &self.analyzer)
            .map_err(|error| SearchCompileError::Query(error.into()))?;
        features
            .validate_plan(&plan)
            .map_err(SearchCompileError::Policy)?;
        Ok(PreparedSearchQuery {
            plan: Arc::new(plan),
            features,
        })
    }

    /// Compiles and runs a one-shot search against a source.
    pub fn search(
        &self,
        source: &str,
        query: &str,
        query_options: SearchQueryOptions,
        source_options: SourceOptions<'_>,
    ) -> Result<ScopedSearchResult, SearchCompileError> {
        Ok(self
            .compile(query, query_options)?
            .search(source, source_options))
    }
}

/// Selects the portion of an input to search and bounds returned results.
#[derive(Clone, Copy, Debug, Default)]
pub struct SourceOptions<'a> {
    pub scope: InputScope,
    pub extension: &'a str,
    pub limit: Option<usize>,
    pub details: bool,
}

#[derive(Debug)]
#[non_exhaustive]
pub struct ScopedSearchResult {
    pub matches: Vec<ProjectedMatch>,
    pub progress: SearchProgress,
}

/// A reusable search whose input handling, recovery and precision share one policy.
#[derive(Clone, Debug)]
pub struct SearchMatcher {
    pub(crate) program: SearchProgram,
}

impl SearchMatcher {
    /// Reuses this plan while retaining per-occurrence evidence on detailed matches.
    #[must_use]
    pub fn with_morphology(&self) -> Self {
        Self {
            program: self.program.clone().with_morphology(),
        }
    }
    /// Returns local auxiliary links in UTF-8 byte coordinates for a Precise match.
    #[must_use]
    pub fn auxiliary_links(
        &self,
        source: &str,
        span: &crate::VerifiedSpan,
    ) -> Vec<crate::Auxiliary> {
        self.program.auxiliary_links(source, span)
    }

    /// Checks link positions and compatibility with this query's search mode.
    pub fn validate_relations(&self, query: &crate::RelationQuery) -> Result<(), &'static str> {
        query.validate(&self.program)
    }
    /// Verifies a complete raw region before visiting non-overlapping relation matches.
    /// Inspect verification separately from enumeration, including when no match was emitted.
    pub fn visit_relations(
        &self,
        text: &str,
        query: &crate::RelationQuery,
        emit: impl FnMut(crate::RelationMatch) -> bool,
    ) -> Result<SearchProgress, &'static str> {
        query.visit(&self.program, text, emit)
    }
    /// Returns a document-level necessary condition over the original UTF-8 bytes.
    ///
    /// Use the same source scope when verifying candidates with this matcher.
    /// Projected morphology admits every document. Raw Fuzzy phrases can
    /// retain conditions from literal atoms that never undergo recovery.
    #[must_use]
    pub fn candidate_plan(&self, options: SourceOptions<'_>) -> CandidatePlan<'_> {
        self.program
            .candidate_plan(options.scope.for_extension(options.extension))
    }

    /// Looks up the query analysis referenced by a detailed match origin.
    #[must_use]
    pub fn analysis(
        &self,
        query_atom_index: usize,
        analysis_index: u16,
    ) -> Option<&crate::Analysis> {
        self.program
            .standard()
            .plan()
            .atoms
            .get(query_atom_index)?
            .analyses
            .get(usize::from(analysis_index))
    }

    /// Searches the selected source regions and returns original UTF-8 ranges.
    #[must_use]
    pub fn search(&self, source: &str, options: SourceOptions<'_>) -> ScopedSearchResult {
        let mut matches = Vec::new();
        let progress = self.visit_matches(source, options, |hit| {
            matches.push(hit);
            true
        });
        ScopedSearchResult { matches, progress }
    }

    /// Searches just far enough to return the first match, when one exists.
    #[must_use]
    pub fn search_first(&self, source: &str, options: SourceOptions<'_>) -> ScopedSearchResult {
        self.search(
            source,
            SourceOptions {
                limit: Some(1),
                ..options
            },
        )
    }

    /// Visits physical matches in search order. Return false from the callback to stop.
    pub fn visit_matches(
        &self,
        source: &str,
        options: SourceOptions<'_>,
        mut emit: impl FnMut(ProjectedMatch) -> bool,
    ) -> SearchProgress {
        if options.limit == Some(0) {
            return SearchProgress::new(
                SearchEnumeration::Limited,
                self.program.initial_status(),
                self.program.precision_profile(),
            );
        }
        let view = options.scope.for_extension(options.extension);
        let diagnostics = SearchDiagnostics::default();
        let mut emitted = 0;
        let mut enumeration = SearchEnumeration::Complete;
        let (_, status) =
            self.program
                .visit_source_matches(source, view, &diagnostics, options.details, |hit| {
                    emitted += 1;
                    if !emit(hit) {
                        enumeration = SearchEnumeration::Stopped;
                        return false;
                    }
                    if options.limit == Some(emitted) {
                        enumeration = SearchEnumeration::Limited;
                        return false;
                    }
                    true
                });
        let mut progress =
            SearchProgress::new(enumeration, status, self.program.precision_profile());
        progress.observe_verification(status, &diagnostics);
        progress
    }
}

impl Matcher {
    /// Searches independent logical regions and returns physical UTF-8 coordinates.
    ///
    /// Explicit literal queries use the physical source. To apply contextual or recovery
    /// matchers to logical text, visit regions with [`InputFormat::visit`] and project
    /// evidence ranges with [`crate::LogicalRegion::source_ranges`].
    pub fn find_all_structured(
        &self,
        source: &str,
        format: InputFormat,
        max_matches: usize,
        diagnostics: &SearchDiagnostics,
    ) -> Result<Vec<ProjectedMatch>, MatchLimitExceeded> {
        self.inner
            .find_all_structured(source, format, max_matches, diagnostics)
    }
}

#[cfg(test)]
mod repeated_predicate_tests {
    use super::*;

    #[test]
    fn repeat_reuses_only_the_same_predicate_and_resource_snapshot() {
        let mut engine = Engine::new().unwrap();
        let options = SearchQueryOptions::default();
        let data = include_str!("../../../data/enriched/predicates.tsv");
        engine.load_enriched_predicates(data).unwrap();
        let first = engine.compile("adj:검다", options).unwrap();
        let same = |other: &SearchMatcher| {
            Arc::ptr_eq(
                first.program.standard().plan(),
                other.program.standard().plan(),
            )
        };
        assert!(same(&engine.compile("adj:검다", options).unwrap()));
        assert!(!same(&engine.clone().compile("adj:검다", options).unwrap()));
        assert!(!same(&engine.compile("검다", options).unwrap()));
        assert!(!same(&engine.compile("adj:검다", options).unwrap()));
        let expanded = SearchQueryOptions {
            derived: true,
            ..options
        };
        let next = engine.compile("adj:검다", expanded).unwrap();
        let weak = Arc::downgrade(next.program.standard().plan());
        assert_eq!(
            next.search("검겼다", SourceOptions::default())
                .matches
                .len(),
            1
        );
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    let m = engine.compile("adj:검다", expanded).unwrap();
                    assert_eq!(m.program.standard().plan(), next.program.standard().plan());
                });
            }
        });
        let mut partial = Engine::new().unwrap();
        partial.load_enriched_predicates("lemma\tpos\talternation\tflags\toverrides\tderivations\n들다\tVV\tS\t\t\tv=들리다\n").unwrap();
        let before = partial.compile("v:들다", expanded).unwrap();
        partial.load_enriched_predicates(data).unwrap();
        assert_eq!(
            partial
                .compile("v:들다", expanded)
                .unwrap()
                .search("들췄다", SourceOptions::default())
                .matches
                .len(),
            1
        );
        assert!(
            before
                .search("들췄다", SourceOptions::default())
                .matches
                .is_empty()
        );
        assert_eq!(
            next.search("검겼다", SourceOptions::default())
                .matches
                .len(),
            1
        );
        drop(next);
        assert!(weak.upgrade().is_none());
    }
}
