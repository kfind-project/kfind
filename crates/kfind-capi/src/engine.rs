use super::*;
use kfind::{
    CompileMatcherError, Engine, ResourceProfile, SearchCompileError, SearchMatcher, SearchMode,
    SearchQueryOptions,
    expert::{ComponentRequirement, prepare_search_query},
};
use std::path::PathBuf;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Config {
    resource_profile: Option<String>,
    data_dir: Option<PathBuf>,
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Query {
    mode: Option<String>,
    derived: bool,
    max_gap: Option<usize>,
    fuzzy: bool,
    precise: bool,
}

pub(super) struct State {
    core: Engine,
    profile: ResourceProfile,
    name: String,
    dir: Option<PathBuf>,
}
fn data(e: impl ToString) -> Failure {
    fail(4, e)
}
fn compile_error(e: SearchCompileError) -> Failure {
    match e {
        SearchCompileError::Query(CompileMatcherError::ComponentResourceRequired) => data(e),
        SearchCompileError::Query(CompileMatcherError::Compile(err)) => {
            let mut f = fail(3, &err);
            f.1["atom_index"] = json!(err.atom_index);
            f
        }
        SearchCompileError::Query(_) => fail(3, e),
        _ => fail(5, e),
    }
}
impl State {
    pub fn new(input: &str) -> Result<Self> {
        let config: Config = options(input)?;
        let name = config.resource_profile.unwrap_or_else(|| "standard".into());
        let profile = name.parse().map_err(|e| fail(1, e))?;
        if config.data_dir.as_ref().is_some_and(|d| !d.is_absolute()) {
            return Err(fail(1, "data_dir must be absolute"));
        }
        Ok(Self {
            core: Engine::new().map_err(data)?,
            profile,
            name,
            dir: config.data_dir,
        })
    }
    pub fn status(&self) -> Vec<u8> {
        json!({"schema_version":1,"resource_profile":self.name,"full_pos":self.core.full_pos_loaded(),"enriched_predicates":self.core.enriched_predicates_loaded(),"component":self.core.component_resource_loaded(),"predicate_frames":self.core.predicate_frames_loaded()}).to_string().into_bytes()
    }
    fn read(&self, key: &str, file: &str) -> Result<Vec<u8>> {
        let path = self
            .dir
            .as_ref()
            .ok_or_else(|| data("data_dir required"))?
            .join(file);
        let bytes = std::fs::read(&path).map_err(|e| data(format!("{}: {e}", path.display())))?;
        self.profile.verify(key, &bytes).map_err(data)?;
        Ok(bytes)
    }
    pub fn compile(&mut self, q: &str, input: &str) -> Result<SearchMatcher> {
        let o: Query = options(input)?;
        let mode = match o.mode.as_deref().unwrap_or("smart") {
            "smart" => SearchMode::Smart,
            "exact" => SearchMode::Exact,
            "broad" => SearchMode::Broad,
            "literal" => SearchMode::Literal,
            _ => return Err(fail(1, "unknown mode")),
        };
        let opts = SearchQueryOptions {
            mode,
            derived: o.derived,
            max_gap: o.max_gap,
            fuzzy: o.fuzzy,
            precise: o.precise,
        };
        let external = !self.profile.resources().is_empty();
        if opts.requires_lexicon().map_err(compile_error)? && external {
            if !self.core.full_pos_loaded() {
                self.core
                    .load_full_pos(&self.read("fullPos", "lexicon.bin")?)
                    .map_err(data)?;
            }
            if !self.core.enriched_predicates_loaded() {
                self.core
                    .load_enriched_predicates(
                        std::str::from_utf8(
                            &self.read("enrichedPredicates", "predicates.enriched.tsv")?,
                        )
                        .map_err(data)?,
                    )
                    .map_err(data)?;
            }
        }
        let plan = prepare_search_query(&self.core, q, opts).map_err(compile_error)?;
        if external
            && plan.component_requirement() != ComponentRequirement::Unused
            && !self.core.component_resource_loaded()
        {
            self.core
                .load_component_resource(
                    self.read("component", "morphology-component-compact.kfc")?,
                )
                .map_err(data)?;
        }
        if plan.uses_predicate_frames()
            && self.profile.resources().contains(&"predicateFrames")
            && !self.core.predicate_frames_loaded()
        {
            self.core
                .load_predicate_frames(&self.read("predicateFrames", "krdict.kfpf")?)
                .map_err(data)?;
        }
        plan.compile(&self.core).map_err(compile_error)
    }
}
