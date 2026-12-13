//! Native 메모리 검색과 점진 검색의 좌표와 복구 근거 대조.
use kfind::{
    Engine, InputScope, ProjectedMatch, ResourceBundle, SearchQueryOptions, SourceOptions,
};
use std::path::PathBuf;
use std::{env, fs, io};

fn record(base: u64, hit: &ProjectedMatch) -> String {
    let absolute = |pos: usize| base + pos as u64;
    let m = &hit.routed.matched;
    let mut fields = vec![
        absolute(m.span.start).to_string(),
        absolute(m.span.end).to_string(),
    ];
    for atom in &m.atoms {
        for pos in [
            atom.core.start,
            atom.core.end,
            atom.token.start,
            atom.token.end,
        ] {
            fields.push(absolute(pos).to_string());
        }
    }
    for edit in &hit.recoveries {
        fields.extend([
            edit.rule.to_string(),
            edit.cost.to_string(),
            edit.corrected.clone(),
        ]);
        for range in &edit.source_edits {
            fields.push(absolute(range.start).to_string());
            fields.push(absolute(range.end).to_string());
        }
    }
    fields.join("\t")
}

fn main() {
    let mut args = env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap());
    let query = args.next().unwrap();
    let engine = Engine::with_resources(ResourceBundle {
        full_pos: Some(&fs::read(dir.join("lexicon.bin")).unwrap()),
        enriched_predicates: Some(
            &fs::read_to_string(dir.join("predicates.enriched.tsv")).unwrap(),
        ),
        component: Some(fs::read(dir.join("morphology-component-compact.kfc")).unwrap()),
    })
    .unwrap();
    let matcher = engine
        .compile(
            &query,
            SearchQueryOptions {
                fuzzy: true,
                precise: args.next().unwrap() == "precise",
                ..Default::default()
            },
        )
        .unwrap();
    let source = io::read_to_string(io::stdin()).unwrap();
    for (scope, name) in [
        (InputScope::Raw, "raw"),
        (InputScope::Text, "text"),
        (InputScope::Auto, "auto"),
    ] {
        let options = SourceOptions {
            scope,
            details: true,
            ..Default::default()
        };
        let full = matcher.search(&source, options);
        let expected = full
            .matches
            .iter()
            .map(|hit| record(0, hit))
            .collect::<Vec<_>>();
        for step in [1, 7, 31, 127, 4093] {
            let mut session = matcher.session(options, 1024 * 1024);
            let mut actual = Vec::new();
            let mut start = 0;
            while start < source.len() {
                let end = source.ceil_char_boundary((start + step).min(source.len()));
                session
                    .push(&source[start..end], end == source.len(), |base, _, hit| {
                        actual.push(record(base, &hit));
                        true
                    })
                    .unwrap();
                start = end;
            }
            assert_eq!(actual, expected, "{name} {step}");
            assert_eq!(session.progress(), full.progress);
        }
        for row in expected {
            println!("{name}\t{row}");
        }
    }
}
