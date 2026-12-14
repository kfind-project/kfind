use clap::Parser;
use kfind::{
    Engine, ProjectedAnalysis, SearchMatcher, SearchMode, SearchQueryOptions, SearchStatus,
};
use kfind_documents::{Error, Format, Limits, extract};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Duration, Instant},
};

#[derive(Parser)]
#[command(
    version,
    about = "PDF·DOCX·HWPX 문서 영역을 검색하고 JSONL을 출력합니다"
)]
struct Args {
    /// 파일 하나의 영역과 구조를 Document JSON으로 출력
    #[arg(long,value_name="PATH",conflicts_with_all=["query","paths","component","literal","fuzzy","formats"])]
    extract: Option<PathBuf>,
    /// 형태 검색용 성분 사전 경로
    #[arg(long)]
    component: Option<PathBuf>,
    /// 문자열 그대로 검색
    #[arg(long, conflicts_with = "fuzzy")]
    literal: bool,
    /// 형태 복구 사용
    #[arg(long)]
    fuzzy: bool,
    /// 내부 구조로 판별한 문서 형식 (여러 번 지정 가능)
    #[arg(long="type",value_parser=parse_format)]
    formats: Vec<Format>,
    /// 파일별 추출 시간 예산 (밀리초, 작업 경계에서 검사)
    #[arg(long)]
    timeout_ms: Option<u64>,
    /// 검색식
    #[arg(required_unless_present = "extract")]
    query: Option<String>,
    /// 파일 또는 디렉터리
    #[arg(required_unless_present = "extract")]
    paths: Vec<PathBuf>,
}

fn parse_format(value: &str) -> Result<Format, String> {
    match value {
        "pdf" => Ok(Format::Pdf),
        "docx" => Ok(Format::Docx),
        "hwpx" => Ok(Format::Hwpx),
        _ => Err("pdf, docx, hwpx 중 하나를 지정하세요".into()),
    }
}

fn analysis(a: &ProjectedAnalysis) -> Value {
    let mut atoms = Vec::new();
    for (i, atom) in a.routed.matched.atoms.iter().enumerate() {
        let parts = a.atoms.get(i);
        let origins = atom
            .origins
            .iter()
            .map(|origin| {
                let rules = origin
                    .rule_path
                    .iter()
                    .map(|r| r.as_str())
                    .collect::<Vec<_>>();
                json!({"analysisIndex":origin.analysis_index,"rules":rules})
            })
            .collect::<Vec<_>>();
        atoms.push(json!({
            "core":atom.core, "token":atom.token, "origins":origins,
            "coreFragments":parts.map(|p|&p.core),
            "tokenFragments":parts.map(|p|&p.token)
        }));
    }
    let recoveries = a
        .recoveries
        .iter()
        .map(|r| {
            json!({
                "queryAtomIndex":r.query_atom_index, "rule":r.rule,
                "supportingRules":r.supporting_rules, "sourceEdits":r.source_edits,
                "observed":r.observed, "corrected":r.corrected, "cost":r.cost,
                "verification":r.verification, "contextualIncomplete":r.contextual_incomplete,
                "contextualRanges":r.contextual_ranges
            })
        })
        .collect::<Vec<_>>();
    json!({
        "span":a.routed.matched.span, "queryAtomIndices":a.routed.query_atom_indices,
        "atoms":atoms, "fragments":a.fragments, "recovered":a.recovered,
        "recoveries":recoveries
    })
}

#[derive(Default)]
struct Outcome {
    found: bool,
    incomplete: bool,
}

fn read(path: &Path, limits: &Limits) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut data = Vec::new();
    Read::by_ref(&mut file).take(8).read_to_end(&mut data)?;
    if kfind_search::document_header(&data).is_some() {
        file.take((limits.input_bytes + 1 - data.len()) as u64)
            .read_to_end(&mut data)?;
    }
    Ok(data)
}

fn search(
    path: &Path,
    explicit: bool,
    args: &Args,
    matcher: Option<&SearchMatcher>,
    out: &mut impl Write,
    result: &mut Outcome,
) -> io::Result<()> {
    let id = path.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "문서 경로를 UTF-8로 표현할 수 없습니다",
        )
    })?;
    let limits = Limits {
        input_bytes: 64 << 20,
        decoded_bytes: 128 << 20,
        objects: 1_000_000,
        pages: 10_000,
        regions: 100_000,
        deadline: args
            .timeout_ms
            .map(|ms| {
                Instant::now()
                    .checked_add(Duration::from_millis(ms))
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidInput, "시간 예산이 너무 큽니다")
                    })
            })
            .transpose()?,
    };
    let data = read(path, &limits)?;
    let doc = match extract(id.into(), &data, &limits) {
        Ok(doc) => doc,
        Err(Error::Unsupported) if !explicit => return Ok(()),
        Err(error) => {
            result.incomplete = true;
            return writeln!(
                out,
                "{}",
                json!({"type":"end","document":id,"complete":false,"error":format!("{error:?}")})
            );
        }
    };
    if !args.formats.is_empty() && !args.formats.contains(&doc.format) {
        return Ok(());
    }
    let mut complete = doc.pages_without_text.is_empty();
    let Some(matcher) = matcher else {
        serde_json::to_writer(&mut *out, &doc)?;
        result.found = true;
        result.incomplete |= !complete;
        return writeln!(out);
    };
    for (index, r) in doc.regions.iter().enumerate() {
        let mut write = Ok(());
        let progress = r.visit(matcher, |hit| {
            result.found = true;
            let alternatives = hit.alternatives.iter().map(analysis).collect::<Vec<_>>();
            let matched = &r.text[hit.routed.matched.span.clone()];
            let value = json!({
                "type":"match", "document":id, "format":doc.format,
                "region":index, "location":r.location, "coordinates":"region-utf8",
                "matchedText":matched, "match":analysis(&hit.into()), "alternatives":alternatives
            });
            write = writeln!(out, "{value}");
            write.is_ok()
        });
        write?;
        if progress.verification != SearchStatus::Complete || progress.presentation_limited {
            complete = false;
            writeln!(
                out,
                "{}",
                json!({"type":"verification","document":id,"region":index,"verification":progress.verification.as_str(),"presentationLimited":progress.presentation_limited})
            )?;
        }
    }
    result.incomplete |= !complete;
    writeln!(
        out,
        "{}",
        json!({"type":"end","document":id,"format":doc.format,"regions":doc.regions.len(),"pagesWithoutText":doc.pages_without_text,"complete":complete})
    )
}

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let args = Args::parse();
    let mut result = Outcome::default();
    let mut out = io::stdout().lock();
    if let Some(path) = &args.extract {
        if !fs::symlink_metadata(path)?.is_file() {
            return Err("일반 파일이 필요합니다".into());
        }
        search(path, true, &args, None, &mut out, &mut result)?;
        return Ok(ExitCode::from(if result.incomplete { 2 } else { 0 }));
    }
    let engine = match &args.component {
        Some(path) => Engine::with_component_resource(fs::read(path)?)?,
        None => Engine::new()?,
    };
    let matcher = engine.compile(
        args.query.as_deref().ok_or("검색식이 필요합니다")?,
        SearchQueryOptions {
            mode: if args.literal {
                SearchMode::Literal
            } else {
                SearchMode::Smart
            },
            fuzzy: args.fuzzy,
            ..Default::default()
        },
    )?;
    let mut stack = vec![];
    for root in &args.paths {
        stack.push((root.clone(), true));
        while let Some((path, explicit)) = stack.pop() {
            let mut visit = || -> io::Result<()> {
                let meta = fs::symlink_metadata(&path)?;
                if meta.is_dir() {
                    for child in fs::read_dir(&path)? {
                        stack.push((child?.path(), false));
                    }
                } else if meta.is_file() {
                    search(
                        &path,
                        explicit,
                        &args,
                        Some(&matcher),
                        &mut out,
                        &mut result,
                    )?;
                } else if explicit {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "일반 파일이나 디렉터리가 필요합니다",
                    ));
                }
                Ok(())
            };
            if let Err(error) = visit() {
                if error.kind() == io::ErrorKind::BrokenPipe {
                    return Err(error.into());
                }
                result.incomplete = true;
                writeln!(
                    out,
                    "{}",
                    json!({"type":"end","document":path.to_string_lossy(),"complete":false,"error":error.to_string()})
                )?;
            }
        }
    }
    Ok(ExitCode::from(if result.incomplete {
        2
    } else {
        u8::from(!result.found)
    }))
}
