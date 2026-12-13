use kfind::expert::{EngineExt, RobustnessPolicy};
use kfind::{CompileOptions, Engine, ResourceBundle};
use std::{collections::BTreeSet, env, fs, path::PathBuf};
fn main() {
    let dir = PathBuf::from(env::args().nth(1).unwrap());
    let enriched = fs::read_to_string(dir.join("predicates.enriched.tsv")).unwrap();
    let engine = Engine::with_resources(ResourceBundle {
        full_pos: Some(&fs::read(dir.join("lexicon.bin")).unwrap()),
        enriched_predicates: Some(&enriched),
        component: Some(fs::read(dir.join("morphology-component-compact.kfc")).unwrap()),
    })
    .unwrap();
    let mut queries = BTreeSet::new();
    for line in include_str!("../../../data/lexicon/predicates.tsv")
        .lines()
        .skip(1)
        .chain(enriched.lines().skip(1))
    {
        let mut parts = line.split('\t');
        let lemma = parts.next().unwrap();
        queries.insert(lemma.to_owned());
        let pos = match parts.next().unwrap() {
            "VV" => "v",
            "VA" => "adj",
            "VX" | "VCP" | "VCN" => continue,
            other => panic!("{other}"),
        };
        queries.insert(format!("{pos}:{lemma}"));
    }
    for query in queries {
        let matcher = engine
            .compile_robust(
                &query,
                &CompileOptions {
                    normalization: kfind::NormalizationMode::Canonical,
                    ..Default::default()
                },
                RobustnessPolicy::Exploratory,
            )
            .unwrap();
        println!(
            "{query}\t{:?}\t{}",
            matcher.initial_recovery_status(),
            matcher.recovery_anchor_count()
        );
    }
}
