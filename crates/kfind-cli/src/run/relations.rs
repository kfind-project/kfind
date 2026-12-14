use super::*;
use clap::Parser;
use kfind_matcher::structured::RelationQuery;
use std::{
    io::{BufRead, BufReader, IsTerminal},
    process::ExitCode,
};

#[derive(Parser)]
#[command(name = "kfind", about = "UTF-8 원문을 행별로 통사 관계 검색합니다")]
struct Request {
    /// 경로 내 두 위치와 관계 종류 (0:1:subject)
    #[arg(long, required = true)]
    relation: Vec<String>,
    #[arg(long, default_value = "confirmed")]
    relation_policy: String,
    #[arg(long)]
    data_dir: Option<PathBuf>,
    #[arg(long)]
    max_gap: Option<usize>,
    #[arg(long)]
    derived: bool,
    #[arg(long)]
    json: bool,
    #[arg(long)]
    hidden: bool,
    #[arg(long)]
    no_ignore: bool,
    #[arg(long)]
    glob: Vec<String>,
    query: String,
    paths: Vec<PathBuf>,
}

pub fn run_relations() -> Result<ExitCode, Box<dyn Error>> {
    let request = Request::parse();
    let relations = RelationQuery::parse(&request.relation, &request.relation_policy)?;
    let mut args = Args::try_parse_from(["kfind", "--", &request.query])?;
    args.data_dir = request.data_dir;
    args.max_gap = request.max_gap;
    args.derived = request.derived;
    let loaded = load_lexicons(&args, FullPosMode::Auto)?;
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(loaded.lexicons));
    let plan = compile_query(&request.query, &args.compile_options(), &analyzer)?;
    let component = load_component_resource(&resolve_component_resource(&args)?)?;
    let matcher = SearchProgram::compile(
        Arc::new(plan),
        Some(Arc::new(component)),
        SearchFeatures::default(),
        None,
    )?;
    relations.validate(&matcher)?;
    let stdin = io::stdin();
    let paths = resolve_search_paths(&request.paths, stdin.is_terminal());
    let walk = WalkOptions {
        globs: request.glob,
        hidden: request.hidden,
        no_ignore: request.no_ignore,
        ..Default::default()
    };
    let mut found = false;
    let mut incomplete = false;
    let mut stdout = io::stdout().lock();
    for entry in kfind_search::walk_files(&paths, &walk, false)? {
        let (path, explicit) = entry?;
        let mut reader: Box<dyn BufRead> = if path == Path::new("-") {
            Box::new(stdin.lock())
        } else {
            if !path.is_file() {
                return Err("일반 파일이 필요합니다".into());
            }
            Box::new(BufReader::new(fs::File::open(&path)?))
        };
        let prefix = reader.fill_buf()?;
        if prefix.contains(&0) || kfind_search::document_header(prefix).is_some() {
            if explicit {
                return Err(
                    "UTF-8 텍스트가 필요합니다. 문서는 kfind --documents --relation으로 검색하세요"
                        .into(),
                );
            }
            continue;
        }
        for (index, line) in reader.lines().enumerate() {
            let line = line?;
            let line = line
                .strip_prefix('\u{feff}')
                .filter(|_| index == 0)
                .unwrap_or(&line);
            let mut write = Ok(());
            let progress = relations.visit(&matcher, line, |hit| {
                found = true;
                let span = hit.route.matched.span;
                let text = &line[span.clone()];
                write = if request.json {
                    let value = serde_json::json!({
                        "type":"match", "path":path, "line":index+1,
                        "coordinates":"line-utf8", "span":span, "text":text,
                        "queryAtomIndices":hit.route.query_atom_indices,
                        "relationConfirmed":hit.confirmed, "relationUncertainty":hit.uncertainty
                    });
                    writeln!(stdout, "{value}")
                } else {
                    let judgment = if hit.confirmed {
                        "confirmed"
                    } else {
                        "undetermined"
                    };
                    (|| {
                        write_safe_path(&mut stdout, &path)?;
                        write!(stdout, ":{}:{judgment}: ", index + 1)?;
                        write_safe_text(&mut stdout, text)?;
                        writeln!(stdout)
                    })()
                };
                write.is_ok()
            })?;
            write?;
            if progress.verification != SearchStatus::Complete {
                incomplete = true;
                if request.json {
                    writeln!(
                        stdout,
                        "{}",
                        serde_json::json!({"type":"verification","path":path,"line":index+1,"verification":progress.verification.as_str(),"enumeration":progress.enumeration.as_str()})
                    )?;
                } else {
                    eprintln!(
                        "{}:{}: {}",
                        path.display(),
                        index + 1,
                        progress.verification.as_str()
                    );
                }
            }
        }
    }
    Ok(ExitCode::from(if incomplete {
        2
    } else {
        u8::from(!found)
    }))
}
