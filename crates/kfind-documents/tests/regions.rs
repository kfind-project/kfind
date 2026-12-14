use kfind::{Engine, SearchMode, SearchQueryOptions};
use kfind_documents::{Cell, Error, Limits, Location, extract};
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
    ]);
    let doc = extract("input".into(), &bytes, &limits()).unwrap();
    assert_eq!(doc.regions[0].text, "평가 & 분석");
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
        "BT /F1 12 Tf 20 180 Td (SDK) Tj ET",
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
    assert_eq!(doc.regions.len(), 2);
    for (r, (number, text)) in doc.regions.iter().zip([(1, "API"), (3, "SDK")]) {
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
