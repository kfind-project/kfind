//! JavaScript bindings for the kfind in-memory matcher.

mod candidate_retrieval;
#[cfg(feature = "contextual-evidence")]
mod contextual;
mod database;
mod literal_cursor;
mod options;
mod output;
mod resources;
#[cfg(feature = "robust")]
mod robust;
mod session;
mod structured;

use kfind::expert::{
    ComponentRequirement, EngineExt, MatcherExt, MorphologyMatcher as RustMatcher,
    PreparedSearchQuery, prepare_search_query,
};
use kfind::{
    Engine, InputFormat, SearchDiagnostics, SearchMatcher as RustSearchMatcher, SearchQueryOptions,
};
use wasm_bindgen::prelude::*;

use crate::options::{JsSearchOptions, JsSourceOptions, parse_compile_options};
use crate::output::{
    serialize_match, serialize_matches, serialize_matches_with_diagnostics, serialize_progress,
    serialize_projected_matches, serialize_routed_match, serialize_routed_matches,
    serialize_routed_matches_with_diagnostics, serialize_scoped_result, serialize_visited_match,
    utf16_offset_to_byte,
};

#[wasm_bindgen(typescript_custom_section)]
const TYPESCRIPT_TYPES: &str = r#"
export type ExpandMode = "literal" | "inflection" | "derivation";
export type BoundaryPolicy = "smart" | "token" | "any";
export type PartOfSpeech =
  | "auto"
  | "noun"
  | "pronoun"
  | "numeral"
  | "verb"
  | "adjective"
  | "determiner"
  | "adverb"
  | "particle"
  | "interjection"
  | "literal";
export type NormalizationMode = "nfc" | "canonical" | "none";
export type InputFormat = "raw" | "prose" | "markdown" | "c-comments" | "rust-comments"
  | "hash-comments" | "sql-comments" | "semicolon-comments" | "html-comments" | "generic-comments";
export interface SourceOptions {
  morphology?: boolean;
  details?: boolean;
  scope?: "auto" | "raw" | "text" | "comments";
  extension?: string;
  limit?: number;
}
export interface SearchProgress {
  readonly precisionProfile?: "syntax" | "syntax-and-frames";
  readonly enumeration: "complete" | "limited" | "stopped";
  readonly presentationLimited: boolean;
  readonly verification: "complete" | "partial" | "unsupported" | "missing-resource" | "verification-limit" | "failed";
}
export interface ScopedSearchResult {
  readonly matches: readonly Match[];
  readonly progress: SearchProgress;
}
export interface SearchQueryOptions {
  relations?: {
    links: readonly (readonly [number, number, "subject" | "topic" | "object" | "modifier" | "genitive" | "determiner" | "adverb" | "negative-auxiliary" | "vowel-auxiliary"])[];
    policy?: "confirmed" | "possible";
    workspaceBytes?: number;
    steps?: number;
  };
  mode?: "smart" | "exact" | "broad" | "literal";
  derived?: boolean;
  maxGap?: number;
  fuzzy?: boolean;
  fuzzyRecall?: boolean;
  precise?: boolean;
}
export type SearchOptions = SearchQueryOptions & SourceOptions;

export interface CompileOptions {
  expand?: ExpandMode;
  boundary?: BoundaryPolicy;
  pos?: PartOfSpeech;
  normalization?: NormalizationMode;
  maxGap?: number;
  literal?: boolean;
}

export interface ResourceBundle {
  fullPos?: Uint8Array;
  enrichedPredicates?: string;
  component?: Uint8Array;
  predicateFrames?: Uint8Array;
}

export interface Span {
  readonly start: number;
  readonly end: number;
}

export type MorphologyLocation =
  | { readonly status: "exact" | "shared"; readonly range: Span }
  | { readonly status: "unavailable"; readonly reason: string };
export interface MorphologyCoordinates {
  readonly prefinals: readonly MorphologyLocation[];
  readonly ending?: MorphologyLocation;
}
export interface FollowingPredicate {
  readonly lemma: string;
  readonly form: MorphologyLocation;
  readonly appliedChanges: readonly string[];
  readonly prefinals: readonly string[];
  readonly ending?: { readonly canonical: string; readonly category: string };
  readonly coordinates: MorphologyCoordinates;
}
export interface MatchOrigin {
  readonly morphology?: {
    readonly basis: "original" | "corrected";
    readonly alternation?: string;
    readonly appliedChanges: readonly string[];
    readonly prefinals: readonly string[];
    readonly coordinates: MorphologyCoordinates;
    readonly following: readonly FollowingPredicate[];
    readonly auxiliaries: readonly { readonly hostLemma: string; readonly host: Span; readonly auxiliary: Span; readonly relation: string; readonly evidence: string; readonly ending?: string; readonly analyses: readonly FollowingPredicate[]; readonly reason?: string }[];
    readonly ending?: { readonly canonical: string; readonly category: string };
    readonly compound: readonly { readonly lemma: string; readonly first: string; readonly head: string; readonly connective: string; readonly position: "first" | "whole"; readonly evidence: "verified" | "candidate"; readonly firstStem: MorphologyLocation; readonly connection: MorphologyLocation; readonly headForm: MorphologyLocation }[];
    readonly coverage: { readonly inflection: string; readonly compound: string; readonly auxiliaries: string; readonly reasons: readonly string[] };
  };
  readonly analysisIndex: number;
  readonly finePos?: string;
  readonly lemma?: string;
  readonly pos: Exclude<PartOfSpeech, "auto">;
  readonly source: "builtin-lexicon" | "enriched-lexicon" | "full-pos-lexicon" | "user-lexicon" | "productive-suffix" | "heuristic" | "forced";
  readonly rulePath: readonly string[];
}

export interface MatchAtom {
  readonly core: Span;
  readonly token: Span;
  readonly origins?: readonly MatchOrigin[];
  readonly coreFragments?: readonly Span[];
  readonly tokenFragments?: readonly Span[];
}

export interface Match {
  readonly relationConfirmed?: boolean;
  readonly relationUncertainty?: string;
  readonly start: number;
  readonly end: number;
  readonly atoms: readonly MatchAtom[];
  readonly queryAtomIndices?: readonly number[];
  readonly fragments?: readonly Span[];
  readonly recovered?: true;
  readonly recoveries?: readonly MatchRecovery[];
  readonly precision?: readonly MatchPrecision[];
  readonly alternatives?: readonly Omit<Match, "alternatives">[];
}

export interface MatchPrecision {
  readonly queryAtomIndex: number;
  readonly verification: SearchProgress["verification"];
  readonly alternatives: readonly PrecisionAlternative[];
}

export interface PrecisionAlternative {
  readonly role: string;
  readonly predicate?: string;
  readonly predicatePos?: string;
  readonly supportsQueryOrigin?: boolean;
  readonly frameSupport: string;
  readonly subjects: readonly (readonly Span[])[];
  readonly objects: readonly (readonly Span[])[];
}

export interface MatchRecovery {
  readonly queryAtomIndex: number;
  readonly rule: string;
  readonly supportingRules: readonly string[];
  readonly cost: number;
  readonly observed: string;
  readonly corrected: string;
  readonly sourceEdits: readonly Span[];
  readonly verification: "morphology" | "syntax" | "syntax-and-frames";
  readonly contextualIncomplete: boolean;
  readonly contextualRanges?: readonly Span[];
  readonly construction?: {
    readonly requirement: "adnominal-head" | "nominalized-clause" | "observed-object-attribution";
    readonly support: "adnominal-head" | "determiner-head" | "lexical-adverb" | "nominative-predicate" | "accusative-predicate" | "frame-accusative-predicate";
    readonly anchor: readonly Span[];
    readonly analyzed: readonly Span[];
  };
}

export interface SearchResult {
  readonly matches: readonly Match[];
  readonly structuralVerificationIncomplete: boolean;
}

export type CandidateExpr =
  | { readonly kind: "all" }
  | { readonly kind: "none" }
  | { readonly kind: "contains"; readonly text: string }
  | { readonly kind: "and"; readonly children: readonly number[] }
  | { readonly kind: "or"; readonly children: readonly number[] };

export interface CandidatePlan {
  readonly version: 1;
  readonly root: number;
  readonly nodes: readonly CandidateExpr[];
}

export interface Kfind {
  compile(query: string, options?: CompileOptions): Matcher;
  compileSearch(query: string, options?: SearchQueryOptions): SearchMatcher;
  search(text: string, query: string, options?: SearchOptions): ScopedSearchResult;
}
"#;

/// Reusable lexicon state exposed to JavaScript.
#[wasm_bindgen]
pub struct Kfind {
    inner: Engine,
}

#[cfg(feature = "contextual-evidence")]
#[wasm_bindgen(typescript_custom_section)]
const SYNTAX_SEARCH_TYPES: &str = r#"
export interface Kfind {
  compileSyntaxSearch(query: string, options?: SearchQueryOptions): SearchMatcher;
}
"#;

#[wasm_bindgen]
impl Kfind {
    #[wasm_bindgen(constructor)]
    pub fn new(component_resource: Option<Vec<u8>>) -> Result<Kfind, JsError> {
        let engine = match component_resource {
            Some(component_resource) => Engine::with_component_resource(component_resource),
            None => Engine::new(),
        };
        engine
            .map(|inner| Self { inner })
            .map_err(initialization_error)
    }

    #[wasm_bindgen(js_name = withResources)]
    pub fn with_resources(
        #[wasm_bindgen(unchecked_param_type = "ResourceBundle")] resources: JsValue,
    ) -> Result<Kfind, JsError> {
        resources::engine_from_resources(resources).map(|inner| Self { inner })
    }

    #[wasm_bindgen(js_name = withFullPos)]
    pub fn with_full_pos(
        full_pos: &[u8],
        component_resource: Option<Vec<u8>>,
    ) -> Result<Kfind, JsError> {
        let engine = match component_resource {
            Some(component_resource) => {
                Engine::with_full_pos_and_component(full_pos, component_resource)
            }
            None => Engine::with_full_pos(full_pos),
        };
        engine
            .map(|inner| Self { inner })
            .map_err(initialization_error)
    }

    #[wasm_bindgen(js_name = loadComponentResource)]
    pub fn load_component_resource(&mut self, component_resource: Vec<u8>) -> Result<(), JsError> {
        #[cfg(target_arch = "wasm32")]
        if let Some(hash) = resources::node_sha256() {
            return self
                .inner
                .load_component_with_host_sha256(component_resource, hash)
                .map_err(initialization_error);
        }
        self.inner
            .load_component_resource(component_resource)
            .map_err(initialization_error)
    }

    #[wasm_bindgen(js_name = verifyProfileDigest, skip_typescript)]
    pub fn verify_profile_digest(
        &self,
        profile: &str,
        resource: &str,
        digest: &str,
    ) -> Result<(), JsError> {
        profile
            .parse::<kfind::ResourceProfile>()
            .map_err(JsError::new)?
            .verify_sha256(resource, digest)
            .map_err(initialization_error)
    }

    #[wasm_bindgen(js_name = profileResources)]
    pub fn profile_resources(&self, profile: &str) -> Result<Vec<String>, JsError> {
        let selected = profile
            .parse::<kfind::ResourceProfile>()
            .map_err(JsError::new)?;
        Ok(selected
            .resources()
            .iter()
            .map(|s| (*s).to_owned())
            .collect())
    }

    #[wasm_bindgen(js_name = installProfileResource)]
    pub fn install_profile_resource(
        &mut self,
        profile: &str,
        resource: &str,
        bytes: Vec<u8>,
    ) -> Result<(), JsError> {
        profile
            .parse::<kfind::ResourceProfile>()
            .map_err(JsError::new)?
            .verify(resource, &bytes)
            .map_err(initialization_error)?;
        self.install_search_resource(resource, bytes)
    }

    #[wasm_bindgen(js_name = installSearchResource)]
    pub fn install_search_resource(
        &mut self,
        resource: &str,
        bytes: Vec<u8>,
    ) -> Result<(), JsError> {
        match resource {
            "fullPos" => self
                .inner
                .load_full_pos(&bytes)
                .map_err(initialization_error),
            "enrichedPredicates" => self
                .inner
                .load_enriched_predicates(
                    std::str::from_utf8(&bytes).map_err(initialization_error)?,
                )
                .map_err(initialization_error),
            "component" => self.load_component_resource(bytes),
            "predicateFrames" => self
                .inner
                .load_predicate_frames(&bytes)
                .map_err(initialization_error),
            _ => Err(JsError::new(&format!(
                "unknown kfind search resource: {resource}"
            ))),
        }
    }

    #[wasm_bindgen(getter, js_name = fullPosLoaded)]
    pub fn full_pos_loaded(&self) -> bool {
        self.inner.full_pos_loaded()
    }

    #[wasm_bindgen(getter, js_name = enrichedPredicatesLoaded)]
    pub fn enriched_predicates_loaded(&self) -> bool {
        self.inner.enriched_predicates_loaded()
    }

    #[wasm_bindgen(getter, js_name = componentResourceLoaded)]
    pub fn component_resource_loaded(&self) -> bool {
        self.inner.component_resource_loaded()
    }

    #[wasm_bindgen(skip_typescript)]
    pub fn compile(&self, query: &str, options: JsValue) -> Result<Matcher, JsError> {
        let options = parse_compile_options(options)?;
        self.inner
            .compile_morphology(query, &options)
            .map(|inner| Matcher { inner })
            .map_err(|error| JsError::new(&format!("failed to compile query: {error}")))
    }

    /// Compiles a physical substring without interpreting query syntax.
    #[wasm_bindgen(js_name = compileLiteral)]
    pub fn compile_literal(&self, text: &str) -> Result<Matcher, JsError> {
        self.inner
            .compile_literal(text)
            .map(|inner| Matcher { inner })
            .map_err(|error| JsError::new(&format!("failed to compile query: {error}")))
    }

    #[wasm_bindgen(js_name = compileSearch, skip_typescript)]
    pub fn compile_search(&self, query: &str, options: JsValue) -> Result<SearchMatcher, JsValue> {
        let options = JsSearchOptions::parse(options, false)?;
        self.compile_search_options(query, &options)
    }

    #[cfg(feature = "contextual-evidence")]
    #[wasm_bindgen(js_name = compileSyntaxSearch, skip_typescript)]
    pub fn compile_syntax_search(
        &self,
        query: &str,
        options: JsValue,
    ) -> Result<SearchMatcher, JsValue> {
        let options = JsSearchOptions::parse(options, false)?;
        prepare(
            &self.inner,
            query,
            options.query_options(),
            options.fuzzy_recall.unwrap_or_default(),
        )?
        .compile_syntax(&self.inner)
        .map_err(compile_search_error)
        .and_then(|inner| SearchMatcher::bind(inner, options.relation_query()?))
    }

    #[wasm_bindgen(skip_typescript)]
    pub fn search(&self, text: &str, query: &str, options: JsValue) -> Result<JsValue, JsValue> {
        let options = JsSearchOptions::parse(options, true)?;
        let matcher = self.compile_search_options(query, &options)?;
        matcher.search_source(text, &options.source)
    }
}

impl Kfind {
    fn compile_search_options(
        &self,
        query: &str,
        options: &JsSearchOptions,
    ) -> Result<SearchMatcher, JsValue> {
        prepare(
            &self.inner,
            query,
            options.query_options(),
            options.fuzzy_recall.unwrap_or_default(),
        )?
        .compile(&self.inner)
        .map_err(compile_search_error)
        .and_then(|inner| SearchMatcher::bind(inner, options.relation_query()?))
    }
}

fn prepare(
    engine: &Engine,
    query: &str,
    options: SearchQueryOptions,
    recall: bool,
) -> Result<PreparedSearchQuery, JsValue> {
    if recall {
        engine.prepare_fuzzy_recall(query, options)
    } else {
        prepare_search_query(engine, query, options)
    }
    .map_err(compile_search_error)
}

fn compile_search_error(error: kfind::SearchCompileError) -> JsValue {
    let name = match &error {
        kfind::SearchCompileError::LiteralSearchOptions | kfind::SearchCompileError::Policy(_) => {
            "UnsupportedSearchOptions"
        }
        kfind::SearchCompileError::Query(kfind::CompileMatcherError::ComponentResourceRequired) => {
            "MissingSearchResource"
        }
        _ => "SearchCompileError",
    };
    let js_error = js_sys::Error::new(&format!("failed to compile query: {error}"));
    js_error.set_name(name);
    js_error.into()
}

fn initialization_error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&format!("failed to initialize kfind: {error}"))
}

/// A query and execution options held while the JavaScript host supplies resources.
#[wasm_bindgen]
pub struct SearchPreparation {
    relations: Option<kfind::RelationQuery>,
    draft: Option<(String, SearchQueryOptions)>,
    fuzzy_recall: bool,
    plan: Option<PreparedSearchQuery>,
    source: JsSourceOptions,
    needs_lexicon: bool,
}

#[wasm_bindgen]
impl SearchPreparation {
    #[wasm_bindgen(constructor)]
    pub fn new(query: String, options: JsValue, include_source: bool) -> Result<Self, JsValue> {
        let options = JsSearchOptions::parse(options, include_source)?;
        let query_options = options.query_options();
        let needs_lexicon = query_options
            .requires_lexicon()
            .map_err(compile_search_error)?;
        Ok(Self {
            draft: Some((query, query_options)),
            relations: options.relation_query()?,
            fuzzy_recall: options.fuzzy_recall.unwrap_or_default(),
            plan: None,
            source: options.source,
            needs_lexicon,
        })
    }

    #[wasm_bindgen(getter, js_name = needsLexicon)]
    pub fn needs_lexicon(&self) -> bool {
        self.needs_lexicon
    }

    pub fn plan(&mut self, engine: &Kfind) -> Result<Vec<String>, JsValue> {
        let (query, options) = self
            .draft
            .take()
            .ok_or_else(|| JsError::new("kfind query preparation already planned"))?;
        let plan = prepare(&engine.inner, &query, options, self.fuzzy_recall)?;
        let mut resources = Vec::new();
        if !engine.inner.component_resource_loaded()
            && plan.component_requirement() != ComponentRequirement::Unused
        {
            resources.push("component".to_owned());
        }
        if !engine.inner.predicate_frames_loaded() && plan.uses_predicate_frames() {
            resources.push("predicateFrames".to_owned());
        }
        self.plan = Some(plan);
        Ok(resources)
    }

    pub fn compile(self, engine: &Kfind) -> Result<SearchMatcher, JsValue> {
        SearchMatcher::bind(finalize_plan(self.plan, engine)?, self.relations)
    }

    pub fn search(self, engine: &Kfind, text: &str) -> Result<JsValue, JsValue> {
        let matcher = SearchMatcher::bind(finalize_plan(self.plan, engine)?, self.relations)?;
        matcher.search_source(text, &self.source)
    }
}

fn finalize_plan(
    plan: Option<PreparedSearchQuery>,
    engine: &Kfind,
) -> Result<RustSearchMatcher, JsValue> {
    plan.ok_or_else(|| JsError::new("kfind query has not been planned"))?
        .compile(&engine.inner)
        .map_err(compile_search_error)
}

/// A compiled search with the same policy as the one-shot JavaScript API.
#[wasm_bindgen]
pub struct SearchMatcher {
    inner: RustSearchMatcher,
    relations: Option<kfind::RelationQuery>,
}

#[wasm_bindgen]
impl SearchMatcher {
    #[wasm_bindgen(js_name = postgresPredicate, skip_typescript)]
    pub fn postgres_predicate(
        &self,
        fields: JsValue,
        bound: f64,
        options: JsValue,
    ) -> Result<JsValue, JsError> {
        #[derive(serde::Serialize)]
        struct Output {
            sql: String,
            parameters: Vec<String>,
            fallback: Option<&'static str>,
            candidates: database::Candidates,
        }
        let options = JsSourceOptions::parse(options)?;
        let fields: Vec<String> =
            serde_wasm_bindgen::from_value(fields).map_err(|e| JsError::new(&e.to_string()))?;
        let plan = self.inner.candidate_plan(options.source_options());
        let predicate = kfind::postgres::predicate(
            &plan,
            &fields.iter().map(String::as_str).collect::<Vec<_>>(),
            nonnegative_u32(bound, "bound")?,
        )
        .map_err(JsError::new)?;
        serde_wasm_bindgen::to_value(&Output {
            candidates: database::candidates(&plan, predicate.fallback, predicate.parameters.len()),
            sql: predicate.sql,
            parameters: predicate.parameters,
            fallback: predicate.fallback,
        })
        .map_err(|e| JsError::new(&e.to_string()))
    }

    #[wasm_bindgen(js_name = candidatePlan, skip_typescript)]
    pub fn candidate_plan(&self, options: JsValue) -> Result<JsValue, JsError> {
        let options = JsSourceOptions::parse(options)?;
        candidate_retrieval::serialize(&self.inner.candidate_plan(options.source_options()))
    }

    #[wasm_bindgen(skip_typescript)]
    pub fn search(&self, text: &str, options: JsValue) -> Result<JsValue, JsValue> {
        self.search_source(text, &JsSourceOptions::parse(options)?)
    }

    #[wasm_bindgen(js_name = searchFirst, skip_typescript)]
    pub fn search_first(&self, text: &str, options: JsValue) -> Result<JsValue, JsValue> {
        let options = JsSourceOptions::parse_first(options)?;
        if let Some(query) = &self.relations {
            if options.morphology {
                return Err(JsError::new("morphology conflicts with relations").into());
            }
            let mut source = options.source_options();
            source.limit = Some(1);
            return output::relations(&self.inner, text, query, source, None);
        }
        let prepared = options.morphology.then(|| self.inner.with_morphology());
        let result = prepared
            .as_ref()
            .unwrap_or(&self.inner)
            .search_first(text, options.source_options());
        serialize_scoped_result(
            text,
            &result,
            self.inner.plan(),
            options.morphology.then_some(&self.inner),
        )
        .map_err(Into::into)
    }

    // JSPI wraps this export in a Promise. Return a single externref so the
    // synchronous bindgen glue never unpacks a pending multi-value Result.
    #[wasm_bindgen(js_name = workerVisit, skip_typescript)]
    pub fn worker_visit(&self, text: &str, emit: &js_sys::Function, options: JsValue) -> JsValue {
        match self.visit_matches(text, emit, options) {
            Ok(progress) => js_sys::Array::of1(&progress),
            Err(error) => js_sys::Array::of2(&JsValue::UNDEFINED, &error),
        }
        .into()
    }

    #[wasm_bindgen(js_name = visitMatches, skip_typescript)]
    pub fn visit_matches(
        &self,
        text: &str,
        emit: &js_sys::Function,
        options: JsValue,
    ) -> Result<JsValue, JsValue> {
        let options = JsSourceOptions::parse(options)?;
        if let Some(query) = &self.relations {
            if options.morphology {
                return Err(JsError::new("morphology conflicts with relations").into());
            }
            return output::relations(
                &self.inner,
                text,
                query,
                options.source_options(),
                Some(emit),
            );
        }
        let plan = self.inner.plan();
        let mut cursor = (0, 0);
        let mut error = None;
        let prepared = options.morphology.then(|| self.inner.with_morphology());
        let progress = prepared.as_ref().unwrap_or(&self.inner).visit_matches(
            text,
            options.source_options(),
            |matched| {
                let result = serialize_visited_match(
                    text,
                    &matched,
                    plan,
                    &mut cursor,
                    None,
                    options.morphology.then_some(&self.inner),
                )
                .map_err(JsValue::from)
                .and_then(|matched| emit.call1(&JsValue::UNDEFINED, &matched));
                match result {
                    Ok(response) => response.as_bool() != Some(false),
                    Err(failure) => {
                        error = Some(failure);
                        false
                    }
                }
            },
        );
        if let Some(error) = error {
            return Err(error);
        }
        Ok(serialize_progress(progress)?)
    }
}

impl SearchMatcher {
    fn bind(
        inner: RustSearchMatcher,
        relations: Option<kfind::RelationQuery>,
    ) -> Result<Self, JsValue> {
        if let Some(q) = &relations {
            inner.validate_relations(q).map_err(JsError::new)?;
        }
        Ok(Self { inner, relations })
    }
    fn search_source(&self, text: &str, options: &JsSourceOptions) -> Result<JsValue, JsValue> {
        if let Some(query) = &self.relations {
            if options.morphology {
                return Err(JsError::new("morphology conflicts with relations").into());
            }
            return output::relations(&self.inner, text, query, options.source_options(), None);
        }
        let prepared = options.morphology.then(|| self.inner.with_morphology());
        let result = prepared
            .as_ref()
            .unwrap_or(&self.inner)
            .search(text, options.source_options());
        serialize_scoped_result(
            text,
            &result,
            self.inner.plan(),
            options.morphology.then_some(&self.inner),
        )
        .map_err(Into::into)
    }
}

/// A compiled query exposed to JavaScript.
#[wasm_bindgen]
pub struct Matcher {
    inner: RustMatcher,
}

#[wasm_bindgen(js_name = inputFormatForExtension, unchecked_return_type = "InputFormat")]
pub fn input_format_for_extension(extension: &str) -> String {
    InputFormat::for_extension(extension).as_str().to_owned()
}

#[wasm_bindgen]
impl Matcher {
    #[wasm_bindgen(js_name = findAllStructured, unchecked_return_type = "SearchResult")]
    pub fn find_all_structured(
        &self,
        text: &str,
        #[wasm_bindgen(unchecked_param_type = "InputFormat")] format: &str,
        max_matches: Option<f64>,
    ) -> Result<JsValue, JsError> {
        let format = format
            .parse::<InputFormat>()
            .map_err(|error| JsError::new(&error.to_string()))?;
        let limit = max_matches
            .map(|value| nonnegative_u32(value, "maxMatches"))
            .transpose()?
            .unwrap_or(usize::MAX);
        let diagnostics = SearchDiagnostics::default();
        let matches = self
            .inner
            .find_all_structured(text, format, limit, &diagnostics)
            .map_err(|error| JsError::new(&error.to_string()))?;
        serialize_projected_matches(
            text,
            &matches,
            self.inner.plan(),
            diagnostics.structural_verification_incomplete(),
        )
    }
    #[wasm_bindgen(js_name = candidatePlan, unchecked_return_type = "CandidatePlan")]
    pub fn candidate_plan(&self) -> Result<JsValue, JsError> {
        candidate_retrieval::serialize(&self.inner.candidate_plan())
    }

    #[wasm_bindgen(js_name = findAll, unchecked_return_type = "readonly Match[]")]
    pub fn find_all(&self, text: &str) -> Result<JsValue, JsError> {
        if self.inner.plan().graph.is_none() {
            return serialize_matches(
                text,
                &self.inner.find_all(text.as_bytes()),
                self.inner.plan(),
            );
        }
        serialize_routed_matches(
            text,
            &self.inner.find_all_with_routes(text.as_bytes()),
            self.inner.plan(),
        )
    }

    #[wasm_bindgen(js_name = findAllLimit, unchecked_return_type = "readonly Match[]")]
    pub fn find_all_limit(&self, text: &str, max_matches: f64) -> Result<JsValue, JsError> {
        let max_matches = nonnegative_u32(max_matches, "maxMatches")?;
        if self.inner.plan().graph.is_none() {
            let matches = self
                .inner
                .find_all_limit(text.as_bytes(), max_matches)
                .map_err(|error| JsError::new(&error.to_string()))?;
            return serialize_matches(text, &matches, self.inner.plan());
        }
        let matches = self
            .inner
            .find_all_with_routes_limit(text.as_bytes(), max_matches)
            .map_err(|error| JsError::new(&error.to_string()))?;
        serialize_routed_matches(text, &matches, self.inner.plan())
    }

    #[wasm_bindgen(js_name = findAt, unchecked_return_type = "Match | null")]
    pub fn find_at(&self, text: &str, offset: f64) -> Result<JsValue, JsError> {
        let offset = nonnegative_u32(offset, "offset")?;
        let Some(byte_offset) = utf16_offset_to_byte(text, offset)? else {
            return Ok(JsValue::NULL);
        };
        if self.inner.plan().graph.is_none() {
            return match self.inner.find_at(text.as_bytes(), byte_offset) {
                Some(matched) => serialize_match(text, &matched, self.inner.plan()),
                None => Ok(JsValue::NULL),
            };
        }
        match self.inner.find_at_with_route(text.as_bytes(), byte_offset) {
            Some(matched) => serialize_routed_match(text, &matched, self.inner.plan()),
            None => Ok(JsValue::NULL),
        }
    }

    #[wasm_bindgen(js_name = findAllWithDiagnostics, unchecked_return_type = "SearchResult")]
    pub fn find_all_with_diagnostics(&self, text: &str) -> Result<JsValue, JsError> {
        let diagnostics = SearchDiagnostics::default();
        if self.inner.plan().graph.is_none() {
            let matches = self
                .inner
                .find_all_with_diagnostics(text.as_bytes(), &diagnostics);
            return serialize_matches_with_diagnostics(
                text,
                &matches,
                self.inner.plan(),
                diagnostics.structural_verification_incomplete(),
            );
        }
        let matches = self
            .inner
            .find_all_with_routes_with_diagnostics(text.as_bytes(), &diagnostics);
        serialize_routed_matches_with_diagnostics(
            text,
            &matches,
            self.inner.plan(),
            diagnostics.structural_verification_incomplete(),
        )
    }
}

fn nonnegative_u32(value: f64, name: &str) -> Result<usize, JsError> {
    if !value.is_finite() || value.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&value) {
        return Err(JsError::new(&format!(
            "{name} must be a non-negative 32-bit integer"
        )));
    }
    Ok(value as usize)
}

#[wasm_bindgen(typescript_custom_section)]
const INSTANCE_TYPES: &str = r#"
declare const kfindWasmInstance: unique symbol;

export interface Kfind {
    readonly [kfindWasmInstance]: void;
}

export interface Matcher {
  readonly [kfindWasmInstance]: void;
}

export interface SearchMatcher {
  session(workspaceBytes: number, options?: SourceOptions): SearchSession;
  candidatePlan(options?: SourceOptions): CandidatePlan;
  mysqlPredicate(fields: readonly string[], bound: number, options?: SourceOptions): ReturnType<SearchMatcher["postgresPredicate"]>;
  mongoFilter(fields: readonly string[], options?: SourceOptions): { filter: Record<string, unknown>; fallback?: string };
  postgresPredicate(fields: readonly string[], bound: number, options?: SourceOptions): {
    readonly sql: string;
    readonly parameters: readonly string[];
    readonly fallback?: string;
  };
  search(text: string, options?: SourceOptions): ScopedSearchResult;
  searchFirst(text: string, options?: Omit<SourceOptions, "limit">): ScopedSearchResult;
  visitMatches(text: string, emit: (match: Match) => boolean | void, options?: SourceOptions): SearchProgress;
  readonly [kfindWasmInstance]: void;
}
export interface SearchSession {
  push(text: string, eof: boolean, emit: (match: Match, surface: string, line: number, column: number) => boolean | void): SearchProgress;
}
"#;
