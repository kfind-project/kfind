use super::{Args, Engine, SearchMatcher, SearchMode, SearchQueryOptions};
use kfind::{
    ResourceBundle,
    expert::{ComponentRequirement, prepare_search_query},
};
use kfind_search::resources::{FULL_POS_FILE, auto_data_candidates, auto_full_pos_candidates};
use std::{
    env,
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

fn read(path: PathBuf, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(&path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("사전 크기 한도 초과 {}", path.display()),
        ));
    }
    Ok(bytes)
}

pub(super) fn compile(args: &Args) -> Result<SearchMatcher, Box<dyn std::error::Error>> {
    let options = SearchQueryOptions {
        mode: if args.literal {
            SearchMode::Literal
        } else if args.exact {
            SearchMode::Exact
        } else if args.broad {
            SearchMode::Broad
        } else {
            SearchMode::Smart
        },
        fuzzy: args.fuzzy || args.fuzzy_recall,
        precise: args.precise,
        derived: args.derived,
        max_gap: args.max_gap,
    };
    let query = args.query.as_deref().ok_or("검색식이 필요합니다")?;
    if args.literal {
        return Ok(Engine::new()?.compile(query, options)?);
    }
    let directory = args
        .data_dir
        .clone()
        .or_else(|| env::var_os("KFIND_DATA_DIR").map(PathBuf::from));
    let locate = |file: &str| {
        if let Some(dir) = &directory {
            return Some(dir.join(file)).filter(|p| p.is_file());
        }
        let paths = if file == FULL_POS_FILE {
            auto_full_pos_candidates()
        } else {
            auto_data_candidates(file)
        };
        paths.into_iter().find(|p| p.is_file())
    };
    const MAX_BINARY: u64 = 128 << 20;
    let pos = locate(FULL_POS_FILE)
        .map(|p| read(p, MAX_BINARY))
        .transpose()?;
    let predicates = locate("predicates.enriched.tsv")
        .map(|p| read(p, 16 << 20))
        .transpose()?;
    let mut engine = Engine::with_resources(ResourceBundle {
        full_pos: pos.as_deref(),
        enriched_predicates: predicates.as_deref().map(std::str::from_utf8).transpose()?,
        component: None,
    })
    .map_err(|error| -> Box<dyn std::error::Error> {
        // An invalid header can span the entire dictionary.
        if let kfind::DataErrorKind::InvalidHeader { expected, .. } = error.kind.as_ref() {
            format!(
                "{}: TSV 헤더에 필요한 열은 `{expected}`입니다",
                error.location
            )
            .into()
        } else {
            error.into()
        }
    })?;
    let prepared = if args.fuzzy_recall {
        engine.prepare_fuzzy_recall(query, options)?
    } else {
        prepare_search_query(&engine, query, options)?
    };
    if prepared.component_requirement() != ComponentRequirement::Unused
        && let Some(path) = args
            .component
            .clone()
            .or_else(|| locate("morphology-component-compact.kfc"))
    {
        engine.load_component_resource(read(path, MAX_BINARY)?)?;
    }
    if prepared.uses_predicate_frames()
        && let Some(path) = locate("krdict.kfpf")
    {
        engine.load_predicate_frames(&read(path, MAX_BINARY)?)?;
    }
    Ok(prepared.compile(&engine)?)
}
