//! Compare query origins and successful routes with the same old/new resource inputs.
use kfind::{Engine, expert::EngineExt};
use kfind_morph::CoarsePos;
use kfind_query::{BoundaryPolicy, CompileOptions, LexiconQueryAnalyzer, Lexicons, compile_query};
use std::{fs, path::PathBuf, sync::Arc};

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let old = fs::read(std::env::args_os().nth(2).unwrap()).unwrap();
    let full = fs::read(dir.join("lexicon.bin")).unwrap();
    let extra = fs::read_to_string(dir.join("predicates.enriched.tsv")).unwrap();
    let cases: Vec<_> = include_str!("../../../data/rules/auto-predicate-reviews.tsv")
        .lines()
        .skip(1)
        .map(|s| s.split('\t').collect::<Vec<_>>())
        .collect();
    for (label, binary) in [("none", None), ("old", Some(&old)), ("new", Some(&full))] {
        for enriched in [false, true] {
            for user in ["none", "false", "true"] {
                let mut lexicons = Lexicons::embedded().unwrap();
                if let Some(bytes) = binary {
                    lexicons.load_full_pos(bytes).unwrap();
                }
                if enriched {
                    lexicons.load_enriched_predicates("extra", &extra).unwrap();
                }
                if user != "none" {
                    let mut entries = String::new();
                    for row in &cases {
                        let pos = if row[0] == "VV" { "verb" } else { "adjective" };
                        entries.push_str(&format!("[[predicate]]\nlemma='{}'\npos='{pos}'\nalternation='Regular'\nreplace={user}\n",row[2]));
                    }
                    let parsed =
                        kfind_data::parse_user_lexicon_toml("user", &entries, lexicons.rules())
                            .unwrap();
                    lexicons.merge_user(&parsed);
                }
                let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons.clone()));
                let engine = Engine::from_lexicons_with_component(
                    lexicons.clone(),
                    fs::read(dir.join("morphology-component-compact.kfc")).unwrap(),
                )
                .unwrap();
                for row in &cases {
                    let word = row[2];
                    let stem = word.strip_suffix('다').unwrap();
                    let text = format!(
                        "{word} {} {} {} {stem}고 {stem}니 {stem}시다 {stem}지 않았다 {stem}음 {stem}는 {stem}지만",
                        row[5], row[6], row[7]
                    );
                    let prefix = format!("{label}\t{enriched}\t{user}\t{word}");
                    println!("{prefix}\tdictionary\t{:?}", lexicons.lookup(word));
                    println!(
                        "{prefix}\tliteral\t{:?}",
                        engine
                            .compile_literal(word)
                            .unwrap()
                            .find_all_with_routes(text.as_bytes())
                    );
                    let pos = if row[0] == "VV" {
                        CoarsePos::Verb
                    } else {
                        CoarsePos::Adjective
                    };
                    for (mode, q) in [
                        ("auto", word.to_owned()),
                        ("global", word.to_owned()),
                        ("verb", format!("v:{word}")),
                        ("adj", format!("adj:{word}")),
                        ("quote", format!("\"{word}\"")),
                        ("rival", row[5].to_owned()),
                    ] {
                        for boundary in [
                            BoundaryPolicy::Smart,
                            BoundaryPolicy::Token,
                            BoundaryPolicy::Any,
                        ] {
                            let opts = CompileOptions {
                                boundary,
                                global_pos: (mode == "global").then_some(pos),
                                ..Default::default()
                            };
                            let plan = compile_query(&q, &opts, &analyzer).unwrap();
                            let atom = &plan.atoms[0];
                            let count: usize = atom.programs.iter().map(|p| p.origins.len()).sum();
                            let hits = engine
                                .compile_morphology(&q, &opts)
                                .unwrap()
                                .find_all_with_routes(text.as_bytes());
                            println!(
                                "{prefix}\t{mode}\t{boundary:?}\t{}\t{count}\t{:?}\t{:?}\t{hits:?}",
                                atom.programs.len(),
                                atom.analyses,
                                plan.diagnostics
                            );
                        }
                    }
                }
            }
        }
    }
}
