use clap::Parser;
mod isolated;
mod resources;
use kfind::{
    Engine, ProjectedAnalysis, SearchMatcher, SearchMode, SearchQueryOptions, SearchStatus,
};
use kfind_documents::{Error, Format, Limits, extract};
use kfind_search::terminal_text;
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
    #[arg(long,value_name="PATH",conflicts_with_all=["query","paths","component","literal","fuzzy","formats","exact","broad","derived","precise","max_gap","fuzzy_recall","data_dir","hidden","no_ignore","follow","glob","sort","limit","quiet","count","json","plain"])]
    extract: Option<PathBuf>,
    #[arg(long, hide = true)]
    caller_version: Option<String>,
    /// 경로의 두 위치와 관계 종류 (0:1:subject)
    #[arg(long,conflicts_with_all=["extract","literal","precise","fuzzy","fuzzy_recall"])]
    relation: Vec<String>,
    /// confirmed 또는 possible
    #[arg(long, requires = "relation")]
    relation_policy: Option<String>,
    /// 설치 사전 디렉터리
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// 독립 어절 경계
    #[arg(long,conflicts_with_all=["broad","literal"])]
    exact: bool,
    /// 단어 내부 포함
    #[arg(long, conflicts_with = "literal")]
    broad: bool,
    /// 파생형 포함
    #[arg(long, conflicts_with = "literal")]
    derived: bool,
    /// 고유명사일 수 있는 일반명사 오타도 복구
    #[arg(long, conflicts_with = "literal")]
    fuzzy_recall: bool,
    /// 문맥 검증
    #[arg(long, conflicts_with = "literal")]
    precise: bool,
    /// 구문 atom 사이의 최대 문자 수
    #[arg(long, conflicts_with = "literal")]
    max_gap: Option<usize>,
    /// 숨김 파일 포함
    #[arg(long)]
    hidden: bool,
    /// ignore 파일 규칙 해제
    #[arg(long)]
    no_ignore: bool,
    /// 심볼릭 링크 추적
    #[arg(long)]
    follow: bool,
    /// 파일 경로 필터
    #[arg(long)]
    glob: Vec<String>,
    /// 경로순 탐색
    #[arg(long,value_parser=["path"])]
    sort: Option<String>,
    /// 문서당 물리적 일치 상한
    #[arg(long)]
    limit: Option<std::num::NonZeroUsize>,
    /// 첫 일치에서 출력 없이 종료
    #[arg(long,short='q',conflicts_with_all=["count","json","plain","limit"])]
    quiet: bool,
    /// 문서별 물리적 일치 수
    #[arg(long, short = 'c')]
    count: bool,
    /// JSONL 출력
    #[arg(long, conflicts_with = "plain")]
    json: bool,
    /// 문서 위치와 영역 텍스트 출력
    #[arg(long)]
    plain: bool,
    /// 형태 검색용 성분 사전 경로
    #[arg(long, conflicts_with = "literal")]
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
    /// 문서마다 별도 프로세스에서 추출
    #[arg(long)]
    isolate: bool,
    /// 자식 프로세스의 JSON 응답 바이트 상한
    #[arg(long)]
    max_extract_bytes: Option<std::num::NonZeroUsize>,
    /// 파일별 추출 시간 예산 (밀리초, 초과 시 자식 종료)
    #[arg(long)]
    timeout_ms: Option<u64>,
    /// 검색식
    #[arg(required_unless_present = "extract")]
    query: Option<String>,
    /// 파일 또는 디렉터리
    #[arg(required_unless_present = "extract")]
    paths: Vec<PathBuf>,
}

impl Args {
    fn json_output(&self) -> bool {
        self.json || (!self.plain && self.caller_version.is_none())
    }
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

fn read(path: &Path, limits: &Limits, isolated: bool) -> io::Result<(File, Vec<u8>)> {
    let mut file = File::open(path)?;
    let mut data = Vec::new();
    Read::by_ref(&mut file).take(8).read_to_end(&mut data)?;
    if !isolated && kfind_search::document_header(&data).is_some() {
        Read::by_ref(&mut file)
            .take((limits.input_bytes + 1 - data.len()) as u64)
            .read_to_end(&mut data)?;
    }
    Ok((file, data))
}

fn search(
    path: &Path,
    explicit: bool,
    args: &Args,
    matcher: Option<(&SearchMatcher, Option<&kfind::RelationQuery>)>,
    out: &mut impl Write,
    result: &mut Outcome,
) -> io::Result<()> {
    let id = path.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "문서 경로를 UTF-8로 표현할 수 없습니다",
        )
    })?;
    let mut limits = isolated::limits();
    limits.deadline = args
        .timeout_ms
        .map(|ms| {
            Instant::now()
                .checked_add(Duration::from_millis(ms))
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "시간 예산이 너무 큽니다")
                })
        })
        .transpose()?;
    let isolate = args.isolate || args.timeout_ms.is_some() || args.max_extract_bytes.is_some();
    let (file, data) = read(path, &limits, isolate)?;
    let parsed = if isolate && kfind_search::document_header(&data).is_some() {
        isolated::parse(file, id, &limits, args.max_extract_bytes)?
    } else {
        extract(id.into(), &data, &limits)
    };
    let doc = match parsed {
        Ok(doc) => doc,
        Err(Error::Unsupported) if !explicit => return Ok(()),
        Err(error) => {
            result.incomplete = true;
            if args.quiet || !args.json_output() {
                eprintln!("{}", terminal_text(&format!("{id}: {error:?}")));
                return Ok(());
            }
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
    let Some((matcher, relations)) = matcher else {
        serde_json::to_writer(&mut *out, &doc)?;
        result.found = true;
        result.incomplete |= !complete;
        return writeln!(out);
    };
    let mut count = 0usize;
    let mut enumeration = "complete";
    for (index, r) in doc.regions.iter().enumerate() {
        let mut write = Ok(());
        let mut emit = |hit: kfind::ProjectedMatch, judgment: Option<(bool, Option<String>)>| {
            result.found = true;
            count += 1;
            if args.quiet {
                return false;
            }
            let more = args.limit.is_none_or(|limit| count < limit.get());
            if args.count {
                return more;
            }
            if !args.json_output() {
                let location = match &r.location {
                    kfind_documents::Location::Pdf { page, .. } => format!("page={page}"),
                    kfind_documents::Location::Xml {
                        part, paragraph, ..
                    } => format!("part={}:paragraph={paragraph}", terminal_text(part)),
                };
                let label = match judgment {
                    None => "",
                    Some((true, _)) => "confirmed: ",
                    Some((false, _)) => "undetermined: ",
                };
                write = writeln!(
                    out,
                    "{}:{location}: {label}{}",
                    terminal_text(id),
                    terminal_text(&r.text)
                );
                return write.is_ok() && more;
            }
            let alternatives = hit.alternatives.iter().map(analysis).collect::<Vec<_>>();
            let matched = &r.text[hit.routed.matched.span.clone()];
            let mut value = json!({
                "type":"match", "document":id, "format":doc.format,
                "region":index, "location":r.location, "coordinates":"region-utf8",
                "matchedText":matched, "match":analysis(&hit.into()), "alternatives":alternatives
            });
            if let Some((confirmed, reason)) = judgment {
                value["relationConfirmed"] = json!(confirmed);
                value["relationUncertainty"] = json!(reason);
            }
            write = writeln!(out, "{value}");
            write.is_ok() && more
        };
        let progress = if let Some(query) = relations {
            matcher
                .visit_relations(&r.text, query, |hit| {
                    let projected = kfind::ProjectedMatch {
                        routed: hit.route,
                        atoms: vec![],
                        fragments: vec![],
                        recovered: false,
                        recoveries: vec![],
                        precision: vec![],
                        alternatives: vec![],
                    };
                    emit(projected, Some((hit.confirmed, hit.uncertainty)))
                })
                .map_err(io::Error::other)?
        } else {
            r.visit(matcher, |hit| emit(hit, None))
        };
        write?;
        if progress.verification != SearchStatus::Complete || progress.presentation_limited {
            complete = false;
            if args.json_output() && !args.quiet {
                writeln!(
                    out,
                    "{}",
                    json!({"type":"verification","document":id,"region":index,"verification":progress.verification.as_str(),"presentationLimited":progress.presentation_limited})
                )?;
            }
        }
        if progress.enumeration != kfind::SearchEnumeration::Complete {
            enumeration = if args.limit.is_some_and(|limit| count == limit.get()) {
                "limited"
            } else {
                "stopped"
            };
            break;
        }
    }
    result.incomplete |= !complete;
    if !complete && !args.json_output() {
        eprintln!("{}: 추출 또는 검증 미완료", terminal_text(id));
    }
    if args.quiet {
        return Ok(());
    }
    if !args.json_output() {
        if args.count {
            writeln!(out, "{}:{count}", terminal_text(id))?;
        }
        return Ok(());
    }
    writeln!(
        out,
        "{}",
        json!({"type":"end","document":id,"format":doc.format,"regions":doc.regions.len(),"pagesWithoutText":doc.pages_without_text,"complete":complete && enumeration=="complete","enumeration":enumeration,"count":count})
    )
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        if error
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
        {
            return ExitCode::SUCCESS;
        }
        eprintln!("{}", terminal_text(&error.to_string()));
        ExitCode::from(2)
    })
}

fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--extract-stdin")
    {
        isolated::child()?;
        return Ok(ExitCode::SUCCESS);
    }
    let args = Args::parse();
    if args
        .caller_version
        .as_deref()
        .is_some_and(|v| v != env!("CARGO_PKG_VERSION"))
    {
        return Err("kfind와 같은 버전의 kfind-documents를 설치하세요".into());
    }
    let mut result = Outcome::default();
    let mut out = io::stdout().lock();
    if let Some(path) = &args.extract {
        if !fs::symlink_metadata(path)?.is_file() {
            return Err("일반 파일이 필요합니다".into());
        }
        search(path, true, &args, None, &mut out, &mut result)?;
        return Ok(ExitCode::from(if result.incomplete { 2 } else { 0 }));
    }
    let matcher = resources::compile(&args)?;
    let relations = if args.relation.is_empty() {
        None
    } else {
        let q = kfind::RelationQuery::parse(
            &args.relation,
            args.relation_policy.as_deref().unwrap_or("confirmed"),
        )?;
        matcher.validate_relations(&q)?;
        Some(q)
    };
    let options = kfind_search::WalkOptions {
        hidden: args.hidden,
        no_ignore: args.no_ignore,
        follow_links: args.follow,
        globs: args.glob.clone(),
        ..Default::default()
    };
    for entry in kfind_search::walk_files(&args.paths, &options, args.sort.is_some())? {
        let (path, explicit) = match entry {
            Ok(pair) => pair,
            Err(error) => {
                result.incomplete = true;
                eprintln!("{}", terminal_text(&error.to_string()));
                continue;
            }
        };
        let mut visit = || -> io::Result<()> {
            if explicit && !path.is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "일반 파일이 필요합니다",
                ));
            }
            search(
                &path,
                explicit,
                &args,
                Some((&matcher, relations.as_ref())),
                &mut out,
                &mut result,
            )
        };
        if let Err(error) = visit() {
            if error.kind() == io::ErrorKind::BrokenPipe {
                return Err(error.into());
            }
            result.incomplete = true;
            if args.json_output() && !args.quiet {
                writeln!(
                    out,
                    "{}",
                    json!({"type":"end","document":path.to_string_lossy(),"complete":false,"error":error.to_string()})
                )?;
            } else {
                eprintln!("{}", terminal_text(&format!("{}: {error}", path.display())));
            }
        }
        if args.quiet && result.found {
            break;
        }
    }
    Ok(ExitCode::from(if result.incomplete {
        2
    } else {
        u8::from(!result.found)
    }))
}
