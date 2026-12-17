use kfind::{Engine, SearchMode, SearchQueryOptions};
use kfind_documents::{Cell, Error, Limits, Location, Story, extract};
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

fn limits() -> Limits {
    Limits {
        input_bytes: 65536,
        decoded_bytes: 65536,
        objects: 100,
        pages: 2,
        regions: 10,
        deadline: None,
    }
}

fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for &(name, body) in files {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn hwpx(section: &str) -> Vec<u8> {
    archive(&[
        ("mimetype", "application/hwp+zip"),
        (
            "Contents/content.hpf",
            r#"<package><manifest><item id="s" href="Contents/section0.xml"/></manifest><spine><itemref idref="s"/></spine></package>"#,
        ),
        ("Contents/section0.xml", section),
    ])
}

#[test]
fn invalid_dictionary_header_reports_schema_without_echoing_input() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("kfind-header-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("predicates.enriched.tsv"), "private-header\x00").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kfind-documents"))
        .args(["--plain", "--data-dir"])
        .arg(&dir)
        .arg("v:걷다")
        .arg(&dir)
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.contains("enriched predicate resource:1") && message.contains("lemma"));
    assert!(!message.contains("private-header"));
}

#[test]
fn plain_records_escape_external_text() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("kfind-records-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(if cfg!(unix) {
        "a\n\r\t\x1b🙂.hwpx"
    } else {
        "a🙂.hwpx"
    });
    fs::write(&file, hwpx("<sec><p><t>🙂a\n\tb</t></p></sec>")).unwrap();
    let run = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kfind-documents"))
            .args(flags)
            .args(["--literal", "a"])
            .arg(&file)
            .output()
            .unwrap()
    };
    let plain = run(&["--plain"]);
    let count = run(&["--plain", "--count"]);
    let quiet = run(&["--quiet"]);
    let json = run(&["--json"]);
    fs::write(&file, b"%PDF-invalid").unwrap();
    let bad = run(&["--plain"]);
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert_eq!(quiet.status.code(), Some(0));
    assert!(quiet.stdout.is_empty());
    for output in [&plain, &count, &json] {
        assert!(output.status.success(), "{output:?}");
    }
    for bytes in [&plain.stdout, &count.stdout, &bad.stderr] {
        let line = std::str::from_utf8(bytes)
            .unwrap()
            .strip_suffix('\n')
            .unwrap();
        assert!(!line.chars().any(char::is_control), "{line:?}");
        if cfg!(unix) {
            assert!(line.contains(r"a\n\r\t\u{001B}🙂"));
        }
    }
    let records: Vec<serde_json::Value> = std::str::from_utf8(&json.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 2);
    for record in &records {
        assert_eq!(record["document"], file.to_str().unwrap());
    }
    assert_eq!(records[0]["matchedText"], "a");
    assert_eq!(
        records[0]["match"]["span"],
        serde_json::json!({"start":4,"end":5})
    );
    assert!(
        std::str::from_utf8(&plain.stdout)
            .unwrap()
            .contains(r"🙂a\n\tb")
    );
}

#[test]
fn isolated_parser_reaps_on_deadline_and_pipe_limit() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("kfind-isolated-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("report.hwpx");
    fs::write(&file, hwpx("<sec><p><t>평가</t></p></sec>")).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kfind-documents"))
            .args(args)
            .arg("--extract")
            .arg(&file)
            .output()
            .unwrap()
    };
    let local = run(&[]);
    let isolated = run(&["--isolate"]);
    assert!(local.status.success() && isolated.status.success());
    assert_eq!(local.stdout, isolated.stdout);
    for args in [["--timeout-ms", "0"], ["--max-extract-bytes", "8"]] {
        let failed = run(&args);
        assert_eq!(failed.status.code(), Some(2));
        let end: serde_json::Value = serde_json::from_slice(&failed.stdout).unwrap();
        assert_eq!(end["complete"], false);
        assert_eq!(end["error"], "Limit");
    }
    for data in [
        b"%PDF-1.4\ninvalid".to_vec(),
        hwpx("<!DOCTYPE sec><sec/>"),
        archive(&[("../outside", "invalid")]),
    ] {
        fs::write(&file, data).unwrap();
        let failed = run(&["--isolate"]);
        assert_eq!(failed.status.code(), Some(2));
        let end: serde_json::Value = serde_json::from_slice(&failed.stdout).unwrap();
        assert_eq!(end["complete"], false);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cli_respects_ignore_explicit_files_and_per_document_limits() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("kfind-docs-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join(".ignore"), "ignored.hwpx\n").unwrap();
    let source = hwpx("<sec><p><t>평가 평가</t></p></sec>");
    for file in ["visible.hwpx", ".hidden.hwpx", "ignored.hwpx"] {
        fs::write(dir.join(file), &source).unwrap();
    }
    let search = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_kfind-documents"))
            .current_dir(&dir)
            .args(["--literal", "--count"])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        String::from_utf8(result.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .collect::<Vec<_>>()
    };
    let hits = search(&["평가", "."]);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["count"], 2);
    assert_eq!(hits[0]["complete"], true);
    let limited = search(&["--limit", "1", "평가", "ignored.hwpx"]);
    assert_eq!(limited[0]["count"], 1);
    assert_eq!(limited[0]["enumeration"], "limited");
    assert_eq!(limited[0]["complete"], false);
    assert_eq!(search(&["--hidden", "--no-ignore", "평가", "."]).len(), 3);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn form_cells_are_independent_sources() {
    let bytes = hwpx(
        "<sec><p><tbl><tr><tc><p><run><t>😀평</t></run><run><t>가</t></run></p></tc><tc><p><run><t>결과</t></run></p></tc></tr></tbl></p></sec>",
    );
    let doc = extract("form".into(), &bytes, &limits()).unwrap();
    assert_eq!(doc.regions.len(), 2);
    assert_eq!(
        doc.regions[1].location,
        Location::Xml {
            part: "Contents/section0.xml".into(),
            story: Story::Body,
            paragraph: 3,
            cells: vec![Cell {
                table: 1,
                row: 1,
                column: 2
            }],
        }
    );
    let engine = Engine::new().unwrap();
    for (query, want) in [("평가", Some(4..10)), ("평가결과", None)] {
        let matcher = engine
            .compile(
                query,
                SearchQueryOptions {
                    mode: SearchMode::Literal,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut spans = vec![];
        for region in &doc.regions {
            region.visit(&matcher, |hit| {
                spans.push(hit.routed.matched.span);
                true
            });
        }
        assert_eq!(spans, want.as_slice());
    }
    let mut limited = limits();
    limited.regions = 1;
    assert_eq!(
        extract("form".into(), &bytes, &limited).unwrap_err(),
        Error::Limit
    );
}

#[test]
fn nested_stories_restore_the_enclosing_paragraph() {
    let bytes = hwpx(
        "<sec><p><run><t>처음</t><ctrl><header><p><t>앞</t></p></header><footer><p><t>뒤</t></p></footer><footNote><p><t>하나</t></p></footNote><endNote><p><t>둘</t></p></endNote></ctrl><t>마지막</t></run></p></sec>",
    );
    let doc = extract("form".into(), &bytes, &limits()).unwrap();
    let actual: Vec<_> = doc
        .regions
        .iter()
        .map(|region| {
            let Location::Xml {
                paragraph, story, ..
            } = region.location
            else {
                panic!("XML 위치가 필요합니다")
            };
            (story, paragraph, region.text.as_str())
        })
        .collect();
    assert_eq!(
        actual,
        [
            (Story::Body, 1, "처음"),
            (Story::Header, 2, "앞"),
            (Story::Footer, 3, "뒤"),
            (Story::Footnote, 4, "하나"),
            (Story::Endnote, 5, "둘"),
            (Story::Body, 1, "마지막"),
        ]
    );
}

#[test]
fn docx_follows_the_main_part_and_visible_runs() {
    let bytes = archive(&[
        (
            "[Content_Types].xml",
            r#"<Types><Override PartName="/word/body.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships><Relationship Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/body.xml"/></Relationships>"#,
        ),
        (
            "word/body.xml",
            "<document><p><r><t>평</t></r><del><r><t>삭제</t></r></del><r><rPr><vanish/></rPr><t>비밀</t></r><hyperlink><r><t>가 &amp; 분석</t></r></hyperlink></p></document>",
        ),
        (
            "word/_rels/body.xml.rels",
            r#"<Relationships>
          <Relationship Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="top.xml"/>
          <Relationship Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="/word/bottom.xml"/>
          <Relationship Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="notes.xml"/>
          <Relationship Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes" Target="last.xml"/>
          <Relationship Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" TargetMode="External" Target="https://example.invalid/remote.xml"/>
        </Relationships>"#,
        ),
        ("word/top.xml", "<hdr><p><t>앞</t></p></hdr>"),
        ("word/bottom.xml", "<ftr><p><t>뒤</t></p></ftr>"),
        (
            "word/notes.xml",
            "<footnotes><footnote><p><t>하나</t></p></footnote></footnotes>",
        ),
        (
            "word/last.xml",
            "<endnotes><endnote><p><t>둘</t></p></endnote></endnotes>",
        ),
    ]);
    let doc = extract("input".into(), &bytes, &limits()).unwrap();
    assert_eq!(doc.regions[0].text, "평가 & 분석");
    assert_eq!(doc.regions.len(), 5);
    for (region, (expected, text)) in doc.regions[1..].iter().zip([
        (Story::Header, "앞"),
        (Story::Footer, "뒤"),
        (Story::Footnote, "하나"),
        (Story::Endnote, "둘"),
    ]) {
        assert!(matches!(region.location, Location::Xml{story,..} if story==expected));
        assert_eq!(region.text, text);
    }
}

#[test]
fn pdf_preserves_page_boundaries_and_reports_blank_pages() {
    use pdfluent_lopdf::{Document, Object, Stream, dictionary};
    let mut pdf = Document::with_version("1.5");
    let pages = pdf.new_object_id();
    let font = pdf.add_object(dictionary! {
        "Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"
    });
    let mut kids = vec![];
    for content in [
        "BT /F1 12 Tf 20 180 Td (API) Tj ET",
        "",
        "q 0.5 0 0 -0.5 10 200 cm BT /F1 12 Tf 1 0 0 -1 20 160 Tm (SDK) Tj 1 0 0 -1 20 40 Tm (TITLE) Tj ET Q",
    ] {
        let stream = pdf.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
        kids.push(Object::Reference(pdf.add_object(dictionary! {
            "Type"=>"Page","Parent"=>pages,"Contents"=>stream,
            "MediaBox"=>vec![0.into(),0.into(),200.into(),200.into()],
            "Resources"=>dictionary!{"Font"=>dictionary!{"F1"=>font}}
        })));
    }
    pdf.objects.insert(
        pages,
        dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>3}.into(),
    );
    let root = pdf.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    pdf.trailer.set("Root", root);
    let mut bytes = vec![];
    pdf.save_to(&mut bytes).unwrap();
    assert_eq!(
        extract("report".into(), &bytes, &limits()).unwrap_err(),
        Error::Limit
    );
    let doc = extract(
        "report".into(),
        &bytes,
        &Limits {
            pages: 3,
            ..limits()
        },
    )
    .unwrap();
    assert_eq!(doc.pages_without_text, [2]);
    assert_eq!(doc.regions.len(), 3);
    assert!(
        matches!(doc.regions[1].location,Location::Pdf{bounds,..} if bounds[0]==20. && bounds[1]==180. && bounds[3]==186.)
    );
    for (r, (number, text)) in doc
        .regions
        .iter()
        .zip([(1, "API"), (3, "TITLE"), (3, "SDK")])
    {
        assert_eq!(r.text, text);
        assert!(
            matches!(r.location,Location::Pdf{page,bounds} if page==number && bounds[2]>bounds[0])
        );
    }
}

#[test]
fn document_limits_include_manifest_and_archive() {
    let bytes = hwpx("<sec><p><t>보고서</t></p></sec>");
    for budget in [
        Limits {
            objects: 10,
            ..limits()
        },
        Limits {
            deadline: Some(std::time::Instant::now()),
            ..limits()
        },
        Limits {
            input_bytes: bytes.len() - 1,
            ..limits()
        },
    ] {
        assert_eq!(
            extract("form".into(), &bytes, &budget).unwrap_err(),
            Error::Limit
        );
    }
}

#[test]
fn reject_unsafe_or_incomplete_parts() {
    for bytes in [
        hwpx("<document><p><t>잘못 연결된 부품</t></p></document>"),
        hwpx("<!DOCTYPE sec><sec><p/></sec>"),
        hwpx("<sec><p>"),
        archive(&[("../escape", "text")]),
        b"%PDF-1.4\n".to_vec(),
    ] {
        assert_eq!(
            extract("bad".into(), &bytes, &limits()).unwrap_err(),
            Error::Invalid
        );
    }
    let bytes = hwpx(&format!("<sec><p><t>{}</t></p></sec>", "가".repeat(30000)));
    assert_eq!(
        extract("large".into(), &bytes, &limits()).unwrap_err(),
        Error::Limit
    );
    assert_eq!(
        extract(
            "fake.docx".into(),
            &archive(&[("notes", "평가")]),
            &limits()
        )
        .unwrap_err(),
        Error::Unsupported
    );
}
