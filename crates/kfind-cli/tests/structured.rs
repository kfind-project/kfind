use std::io::Write;
use std::process::{Command, Stdio};

use kfind_data::{
    COMPONENT_RESOURCE_SOURCE_DIGEST, MecabSourceMorphologyEntry, encode_component_resource,
};
use serde_json::{Value, json};

mod common;
use common::product_stderr;

#[test]
fn directory_search_excludes_binary_headers_before_decoding_and_counting() {
    let directory = tempfile::tempdir().unwrap();
    let image = directory.path().join("image.txt");
    std::fs::write(&image, b"\x89PNG\r\n\x1a\n\xffneedle").unwrap();
    let search = |sort: bool| {
        Command::new(env!("CARGO_BIN_EXE_kfind"))
            .args(["--literal", "--count", "--encoding", "utf-8"])
            .args(if sort { &["--sort", "path"][..] } else { &[] })
            .arg("needle")
            .arg(directory.path())
            .output()
            .unwrap()
    };
    let only = search(false);
    assert_eq!(only.status.code(), Some(1));
    assert!(only.stdout.is_empty());
    assert!(product_stderr(&only.stderr).is_empty());
    std::fs::write(directory.path().join("text.png"), "needle\n").unwrap();
    for sorted in [true, false] {
        let mixed = search(sorted);
        assert!(mixed.status.success());
        assert!(product_stderr(&mixed.stderr).is_empty());
        assert!(
            String::from_utf8(mixed.stdout)
                .unwrap()
                .ends_with("text.png:1\n")
        );
    }
}

#[test]
fn binary_input_preserves_partial_matches_and_reports_the_path() {
    for (prefix, expected) in [("", 1), ("다음 줄.\n".repeat(20_000).as_str(), 2)] {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "걸었다.\n{prefix}\0걸었다.\n").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_kfind"))
            .args(["--embedded", "--json", "--raw", "v:걷다"])
            .arg(file.path())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected));
        assert!(String::from_utf8_lossy(&output.stderr).contains(file.path().to_str().unwrap()));
        if expected == 1 {
            assert!(output.stdout.is_empty());
        } else {
            let record: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(record["line"], 1);
        }
    }
}

#[test]
fn markdown_text_reports_source_fragments_and_keeps_raw_literal_queries() {
    let mut file = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    let source = "앞 문단.\r\n\r\n🙂 검증**했다**.\r\n";
    file.write_all(source.as_bytes()).unwrap();
    let kfind = env!("CARGO_BIN_EXE_kfind");
    let output = Command::new(kfind)
        .args(["--embedded", "--json", "--column", "--text", "v:검증하다"])
        .arg(file.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let matched: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(matched["line"], 3);
    assert_eq!(matched["column"], 3);
    assert_eq!(matched["absolute_byte_offset"], "앞 문단.\r\n\r\n".len());
    assert_eq!(
        matched["spans"][0]["token_fragments"],
        json!([
            {"start": 5, "end": 11}, {"start": 13, "end": 19}
        ])
    );
    let literal = Command::new(kfind)
        .args(["--embedded", "--json", "--text", "--literal", "**했다**"])
        .arg(file.path())
        .output()
        .unwrap();
    assert!(literal.status.success());
    let hit: Value = serde_json::from_slice(&literal.stdout).unwrap();
    assert_eq!(hit["spans"][0]["surface"], "**했다**");
}

#[test]
fn json_uses_the_alternate_route_atom_indices_and_omits_empty_alternatives() {
    let resources = component_fixture();
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all("🙂 길을 걸었다.\n길도 걸었다.".as_bytes())
        .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kfind"))
        .arg("--data-dir")
        .arg(resources.path())
        .args([
            "--embedded",
            "--raw",
            "--json",
            "(n:길 v:걷다) | (lit:길을 v:걷다)",
        ])
        .arg(file.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let records = serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter::<Value>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(records.len(), 2);
    let alternatives = records[0]["alternate_analyses"].as_array().unwrap();
    let [alternative] = alternatives.as_slice() else {
        panic!("expected one alternate route");
    };
    assert_eq!(alternative["range"], json!({"start": 5, "end": 21}));
    assert_eq!(alternative["spans"][0]["atom"], 2);
    assert_eq!(alternative["spans"][1]["atom"], 3);
    assert!(records[1].get("alternate_analyses").is_none());
}

#[test]
fn structured_summary_counts_physical_lines_and_stops_after_a_hit() {
    let mut file = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    file.write_all("검증**했다** 검증**하고**\r\n\r\n**검증했다**".as_bytes())
        .unwrap();
    let kfind = env!("CARGO_BIN_EXE_kfind");
    let execute = |mode: &str, query: &str| {
        Command::new(kfind)
            .args(["--embedded", "--text", mode, query])
            .arg(file.path())
            .output()
            .unwrap()
    };
    let count = execute("--count", "v:검증하다");
    assert!(count.status.success());
    assert_eq!(count.stdout, b"2\n");
    assert!(product_stderr(&count.stderr).is_empty());
    #[cfg(feature = "structured-profile")]
    assert!(String::from_utf8_lossy(&count.stderr).lines().any(|line| {
        line.strip_prefix("counter AnchorHit ")
            .and_then(|counter| counter.split_once(' '))
            .and_then(|(calls, _)| calls.parse::<u64>().ok())
            .is_some_and(|calls| calls > 0)
    }));
    let quiet = execute("--quiet", "v:검증하다");
    assert!(quiet.status.success());
    assert!(quiet.stdout.is_empty());
    assert_eq!(execute("--quiet", "v:걷다").status.code(), Some(1));
}

#[test]
fn auto_keeps_sentence_matches_after_a_complete_decoder_batch() {
    let resources = component_fixture();
    for count in [0, 1, 16_384] {
        let mut file = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
        let prefix = "a.\n\n".repeat(count);
        write!(file, "{prefix}산을 보았다. 길을 걸었다.").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_kfind"))
            .arg("--data-dir")
            .arg(resources.path())
            .args(["--embedded", "--json", "(길|산) 걷다"])
            .arg(file.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["absolute_byte_offset"], prefix.len());
        let tokens: Vec<_> = record["spans"]
            .as_array()
            .unwrap()
            .iter()
            .map(|atom| atom["token"].clone())
            .collect();
        let mut expected = vec![json!({"start":0,"end":6}), json!({"start":25,"end":34})];
        if count != 0 {
            expected.extend([json!({"start":18,"end":24}), json!({"start":25,"end":34})]);
        }
        assert_eq!(tokens, expected, "{count}");
    }
}

#[test]
fn structured_stdin_preserves_decoded_source_context_and_line_numbers() {
    // The Smart phrase requires a component profile even when the POS lexicon is embedded.
    let resources = component_fixture();
    let mut child = Command::new(env!("CARGO_BIN_EXE_kfind"))
        .arg("--data-dir")
        .arg(resources.path())
        .args([
            "--embedded",
            "--json",
            "-C",
            "1",
            "--max-gap",
            "1",
            "--comments",
            "입력을 검증하다",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let source = "앞줄\r\n/// 입력을\r\n\t/// 검증했다.\r\n뒷줄\r\n";
    let mut encoded = vec![0xff, 0xfe];
    encoded.extend(source.encode_utf16().flat_map(u16::to_le_bytes));
    child.stdin.take().unwrap().write_all(&encoded).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(json.len(), 3);
    assert_eq!(json[0]["context_kind"], "before");
    assert_eq!(json[1]["line"], 2);
    assert_eq!(json[1]["absolute_byte_offset"], "앞줄\r\n".len());
    assert_eq!(json[1]["text"], "/// 입력을\r\n\t/// 검증했다.");
    assert_eq!(json[1]["spans"][1]["surface"], "검증했다");
    assert_eq!(json[2]["line"], 4);
    assert_eq!(json[2]["context_kind"], "after");
}

#[test]
fn file_names_stop_at_a_match_and_preserve_verification_limits() {
    let resources = component_fixture();
    let file = tempfile::NamedTempFile::new().unwrap();
    for (text, status) in [
        ("사용자가 검증할 입력입니다. 검증한다.".to_owned(), 0),
        ("확인할 입력입니다.".to_owned(), 1),
        // A long clause reaches the verification limit before the first match is reported.
        ("사용자가 검증할 입력 ".repeat(4_000), 2),
    ] {
        std::fs::write(file.path(), text).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_kfind"))
            .arg("--data-dir")
            .arg(resources.path())
            .args([
                "--embedded",
                "--raw",
                "--files-with-matches",
                "--precise",
                "v:검증하다",
            ])
            .arg(file.path())
            .output()
            .unwrap();
        let diagnostics = String::from_utf8(product_stderr(&out.stderr)).unwrap();
        assert_eq!(out.status.code(), Some(status), "{diagnostics}");
        if status == 1 {
            assert!(out.stdout.is_empty());
        } else {
            assert_eq!(
                String::from_utf8(out.stdout).unwrap().trim_end(),
                file.path().to_str().unwrap()
            );
        }
        if status == 2 {
            assert!(diagnostics.trim_end().ends_with(": verification-limit"));
            assert!(!diagnostics.contains(": limited"));
        } else {
            assert!(diagnostics.is_empty(), "{diagnostics}");
        }
    }
}

#[test]
fn precise_count_keeps_only_the_diagnostics_of_complete_source_lines() {
    let resources = component_fixture();
    let file = tempfile::NamedTempFile::new().unwrap();
    let source = "사용자가 검증할 입력 ".repeat(4_000);
    for (suffix, expected_count, expected_status, verification_limited) in [
        ("", "1\n", 2, true),
        ("\n\0", "1\n", 2, true),
        ("\0", "0\n", 1, false),
    ] {
        std::fs::write(file.path(), format!("{source}{suffix}")).unwrap();
        for fuzzy in [false, true] {
            let out = Command::new(env!("CARGO_BIN_EXE_kfind"))
                .arg("--data-dir")
                .arg(resources.path())
                .args(["--embedded", "--raw", "--count", "--precise"])
                .args(fuzzy.then_some("--fuzzy"))
                .args(["--", "v:검증하다"])
                .arg(file.path())
                .output()
                .unwrap();
            let diagnostics = String::from_utf8(out.stderr).unwrap();
            assert_eq!(out.status.code(), Some(expected_status), "{diagnostics}");
            assert_eq!(out.stdout, expected_count.as_bytes());
            assert_eq!(
                diagnostics.contains("verification-limit"),
                verification_limited
            );
        }
    }
}

#[test]
fn raw_precise_count_keeps_recovered_matches_after_a_verification_limit() {
    let resources = component_fixture();
    let source = tempfile::NamedTempFile::new().unwrap();
    let rejected_prefix = "그것이 사실이 아닌 경우 ".repeat(4_000);
    let input = format!("{rejected_prefix} 사용자가 아니다면 검증한다.");
    std::fs::write(source.path(), &input).unwrap();
    let search = |output_mode| {
        Command::new(env!("CARGO_BIN_EXE_kfind"))
            .arg("--data-dir")
            .arg(resources.path())
            .args([
                "--embedded",
                "--raw",
                "--fuzzy",
                "--precise",
                output_mode,
                "--",
                "n:사용자 adj:아니다",
            ])
            .arg(source.path())
            .output()
            .unwrap()
    };
    let count = search("--count");
    let detailed = search("--json");
    assert_eq!(count.status.code(), Some(2));
    assert_eq!(count.stdout, b"1\n");
    assert_eq!(count.status, detailed.status);
    let count_diagnostics = product_stderr(&count.stderr);
    assert_eq!(count_diagnostics, product_stderr(&detailed.stderr));
    assert!(String::from_utf8_lossy(&count_diagnostics).contains("verification-limit"));
    let matched: Value = serde_json::from_slice(&detailed.stdout).unwrap();
    let atom = &matched["spans"][1];
    assert_eq!(atom["recoveries"][0]["observed"], "아니다면");
    assert_eq!(atom["recoveries"][0]["corrected"], "아니라면");
    let start = rejected_prefix.len() + " 사용자가 ".len();
    assert_eq!(
        atom["token"],
        json!({"start": start, "end": start + "아니다면".len()})
    );
}

#[test]
fn fuzzy_projects_formal_edits_across_markdown_fragments() {
    let resources = component_fixture();
    let mut file = tempfile::Builder::new().suffix(".md").tempfile().unwrap();
    write!(file, "만**둘습**니다 만둘입니다").unwrap();
    for precise in [false, true] {
        let output = Command::new(env!("CARGO_BIN_EXE_kfind"))
            .arg("--data-dir")
            .arg(resources.path())
            .args(["--embedded", "--text", "--json", "--fuzzy"])
            .args(precise.then_some("--precise"))
            .arg("v:만들다")
            .arg(file.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        let [atom] = record["spans"].as_array().unwrap().as_slice() else {
            panic!("{record}")
        };
        assert_eq!(
            atom["core_fragments"],
            json!([{"start":0,"end":3},{"start":5,"end":11}])
        );
        assert_eq!(
            atom["token_fragments"],
            json!([{"start":0,"end":3},{"start":5,"end":11},{"start":13,"end":19}])
        );
        let repair = &atom["recoveries"][0];
        assert_eq!(
            repair["absolute_source_edits"],
            json!([{"start":5,"end":11}])
        );
        assert_eq!(repair["corrected"], "만듭니다");
        assert_eq!(repair["cost"], 2);
        assert_eq!(
            repair["verification"],
            if precise { "syntax" } else { "morphology" }
        );
    }
}

#[test]
fn minimal_skips_distribution_data_and_rejects_required_components() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.txt");
    std::fs::write(&file, "API 평가가 마감되었다.").unwrap();
    let search = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kfind"))
            .args(["--resource-profile", "minimal", "--data-dir"])
            .arg(dir.path())
            .args(flags)
            .arg(&file)
            .output()
            .unwrap()
    };
    assert!(search(&["--literal", "API"]).status.success());
    let relation = search(&["--relation", "0:1:subject", "n:평가 v:마감되다"]);
    assert_eq!(relation.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&relation.stderr).contains("standard"));
}

#[test]
fn relation_pipe_close_stops_output_and_preserves_input_errors() {
    let resources = component_fixture();
    // Close the reader before supplying stdin. An invalid UTF-8 line must
    // still count as incomplete even when its diagnostic cannot be delivered.
    for (json, invalid, code) in [
        (true, false, 0),
        (false, false, 0),
        (true, true, 2),
        (false, true, 2),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kfind"));
        if json {
            command.arg("--json");
        }
        let mut child = command
            .args(["--embedded", "--data-dir"])
            .arg(resources.path())
            .args(["--relation=0:1:subject", "n:평가 v:마감되다", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let mut input = Vec::new();
        if invalid {
            input.extend_from_slice(b"\xff\n");
        }
        input.extend_from_slice("평가가 마감되었다.\n".as_bytes());
        child.stdin.take().unwrap().write_all(&input).unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        if invalid && !json {
            assert!(String::from_utf8_lossy(&output.stderr).contains("invalid_utf8"));
        } else {
            assert!(output.stderr.is_empty(), "{output:?}");
        }
    }
}

#[test]
fn relation_options_share_the_search_parser() {
    let resources = component_fixture();
    let dir = tempfile::tempdir().unwrap();
    for name in ["hit.txt", ".hidden.txt", "skip.log"] {
        std::fs::write(dir.path().join(name), "\u{feff}평가가 마감되었다.\r\n").unwrap();
    }
    let search = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kfind"))
            .args(flags)
            .args(["--embedded", "--data-dir"])
            .arg(resources.path())
            .args(["--glob", "!*.log", "--", "n:평가 v:마감되다"])
            .arg(dir.path())
            .output()
            .unwrap()
    };
    let first = search(&["--relation", "0:1:subject", "--json"]);
    assert!(first.status.success(), "{:?}", first);
    let record: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(record["relationConfirmed"], true);
    assert_eq!(record["span"]["start"], 0);
    for flags in [
        &["--json", "--relation", "0:1:subject"][..],
        &["--json", "--relation=0:1:subject"],
    ] {
        let next = search(flags);
        assert_eq!(next.status, first.status);
        assert_eq!(next.stdout, first.stdout);
    }
    for flags in [
        &["--relation=0:9:subject"][..],
        &["--relation=0:1:subject", "--literal"],
    ] {
        let error = search(flags);
        assert_eq!(error.status.code(), Some(2));
        assert!(!error.stderr.is_empty());
    }
}

fn component_fixture() -> tempfile::TempDir {
    let resources = tempfile::tempdir().unwrap();
    let component = encode_component_resource(
        COMPONENT_RESOURCE_SOURCE_DIGEST,
        &[
            ("입력", "NNG"),
            ("평가", "NNG"),
            ("가", "JKS"),
            ("마감", "NNG"),
            ("되", "XSV"),
            ("었", "EP"),
            ("다", "EF"),
        ]
        .map(|(surface, pos)| MecabSourceMorphologyEntry {
            surface: surface.to_owned(),
            pos: pos.to_owned(),
            left_id: 1,
            right_id: 1,
            word_cost: 0,
            analysis_type: "*".to_owned(),
            start_pos: "*".to_owned(),
            end_pos: "*".to_owned(),
            expression: "*".to_owned(),
        }),
    )
    .unwrap();
    std::fs::write(
        resources.path().join("morphology-component-compact.kfc"),
        component,
    )
    .unwrap();
    resources
}
