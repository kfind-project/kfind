use super::*;
use kfind_matcher::structured::RelationQuery;
use std::{
    io::{BufRead, BufReader, IsTerminal},
    process::ExitCode,
};

pub fn run_relations(args: &Args) -> Result<ExitCode, Box<dyn Error>> {
    if !matches!(args.encoding, EncodingArg::Auto | EncodingArg::Utf8) {
        return Err("--relation requires UTF-8 input".into());
    }
    if args.resource_profile == Some(kfind_data::ResourceProfile::Minimal) {
        return Err("--relation requires --resource-profile standard or full".into());
    }
    let relations = RelationQuery::parse(
        &args.relation,
        args.relation_policy.as_deref().unwrap_or("confirmed"),
    )?;
    let mode = if args.embedded {
        FullPosMode::Disabled(FullPosNotRequiredReason::EmbeddedMode)
    } else {
        FullPosMode::Auto
    };
    let loaded = load_lexicons(args, mode)?;
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(loaded.lexicons));
    let plan = compile_query(
        args.query().ok_or("missing query")?,
        &args.compile_options(),
        &analyzer,
    )?;
    let component = load_component_resource(args, &resolve_component_resource(args)?)?;
    let matcher = SearchProgram::compile(
        Arc::new(plan),
        Some(Arc::new(component)),
        SearchFeatures::default(),
        None,
    )?;
    relations.validate(&matcher)?;
    let stdin = io::stdin();
    let config = search_config(args, resolve_search_paths(&args.paths, stdin.is_terminal()));
    let mut found = false;
    let mut incomplete = false;
    let mut stdout = io::stdout().lock();
    for entry in kfind_search::walk_files(&config.paths, &config.walk, false)? {
        let (path, explicit) = match entry {
            Ok(item) => item,
            Err(error) => {
                incomplete = true;
                writeln!(io::stderr(), "kfind: {error}")?;
                continue;
            }
        };
        let mut reader: Box<dyn BufRead> = if path == Path::new("-") {
            Box::new(stdin.lock())
        } else {
            if !path.is_file() {
                incomplete = true;
                diagnostic(&path, 1, "일반 파일이 필요합니다")?;
                continue;
            }
            match fs::File::open(&path) {
                Ok(file) => Box::new(BufReader::new(file)),
                Err(error) => {
                    incomplete = true;
                    diagnostic(&path, 1, &error)?;
                    continue;
                }
            }
        };
        let prefix = match reader.fill_buf() {
            Ok(prefix) => prefix,
            Err(error) => {
                incomplete = true;
                diagnostic(&path, 1, error)?;
                continue;
            }
        };
        if prefix.contains(&0) || kfind_search::document_header(prefix).is_some() {
            if explicit {
                incomplete = true;
                diagnostic(
                    &path,
                    1,
                    "UTF-8 텍스트가 필요합니다. 문서는 kfind --documents --relation으로 검색하세요",
                )?;
            }
            continue;
        }
        const LIMIT: usize = 4 * 1024 * 1024;
        let mut bytes = Vec::new();
        for index in 0usize.. {
            let line = match physical_line(&mut reader, &mut bytes, index == 0, LIMIT) {
                Ok(None) => break,
                Ok(Some(Ok(line))) => line,
                Ok(Some(Err(reason))) => {
                    incomplete = true;
                    if args.json {
                        if output_closed(writeln!(
                            stdout,
                            "{}",
                            serde_json::json!({"type":"verification","path":path.to_string_lossy(),"line":index+1,"verification":reason,"enumeration":"incomplete"})
                        ))? {
                            return Ok(ExitCode::from(2));
                        }
                    } else {
                        diagnostic(&path, index + 1, reason)?;
                    }
                    continue;
                }
                Err(error) => {
                    incomplete = true;
                    diagnostic(&path, index + 1, error)?;
                    break;
                }
            };
            let mut write = Ok(());
            let progress = relations.visit(&matcher, line, |hit| {
                found = true;
                let span = hit.route.matched.span;
                let text = &line[span.clone()];
                write = if args.json {
                    let value = serde_json::json!({
                        "type":"match", "path":path.to_string_lossy(), "line":index+1,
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
            if output_closed(write)? {
                return Ok(ExitCode::from(
                    if incomplete || progress.verification != SearchStatus::Complete {
                        2
                    } else {
                        0
                    },
                ));
            }
            if progress.verification != SearchStatus::Complete {
                incomplete = true;
                if args.json {
                    if output_closed(writeln!(
                        stdout,
                        "{}",
                        serde_json::json!({"type":"verification","path":path.to_string_lossy(),"line":index+1,"verification":progress.verification.as_str(),"enumeration":progress.enumeration.as_str()})
                    ))? {
                        return Ok(ExitCode::from(2));
                    }
                } else {
                    diagnostic(&path, index + 1, progress.verification.as_str())?;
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

fn output_closed(result: io::Result<()>) -> io::Result<bool> {
    match result {
        Ok(()) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(true),
        Err(error) => Err(error),
    }
}

fn diagnostic(path: &Path, line: usize, reason: impl Display) -> io::Result<()> {
    let mut err = io::stderr().lock();
    write_safe_path(&mut err, path)?;
    writeln!(err, ":{line}: {reason}")
}

fn physical_line<'a>(
    reader: &mut dyn BufRead,
    bytes: &'a mut Vec<u8>,
    first: bool,
    limit: usize,
) -> io::Result<Option<Result<&'a str, &'static str>>> {
    bytes.clear();
    // Reserve room for BOM, CRLF and a byte proving overflow.
    let cap = limit + if first { 6 } else { 3 };
    let n = reader.take(cap as u64).read_until(b'\n', bytes)?;
    if n == 0 {
        return Ok(None);
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
    } else if n == cap {
        reader.skip_until(b'\n')?;
    }
    let content = if first {
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
    } else {
        bytes
    };
    Ok(Some(if content.len() > limit {
        Err("line_byte_limit")
    } else if content.contains(&0) {
        Err("binary_input")
    } else {
        std::str::from_utf8(content).map_err(|_| "invalid_utf8")
    }))
}

#[test]
fn physical_line_propagates_partial_read_failure() {
    struct Failure;
    impl io::Read for Failure {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("injected read failure"))
        }
    }
    // Failure before LF and while discarding overflow must both reject the fragment.
    for prefix in ["ab", "abcdefghijk"] {
        let mut stream = BufReader::new(prefix.as_bytes().chain(Failure));
        let error = physical_line(&mut stream, &mut Vec::new(), false, 3).unwrap_err();
        assert_eq!(error.to_string(), "injected read failure");
    }
}

#[test]
fn physical_lines_preserve_boundaries_after_overflow() {
    let mut input = &b"\xef\xbb\xbfabc\r\nab\n1234\n123456789\n\xff\nok\n12345678"[..];
    let mut bytes = Vec::new();
    for (i, expected) in [
        Ok("abc"),
        Ok("ab"),
        Err("line_byte_limit"),
        Err("line_byte_limit"),
        Err("invalid_utf8"),
        Ok("ok"),
        Err("line_byte_limit"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            physical_line(&mut input, &mut bytes, i == 0, 3).unwrap(),
            Some(expected)
        );
    }
    assert_eq!(
        physical_line(&mut input, &mut bytes, false, 3).unwrap(),
        None
    );
}
