use std::{collections::BTreeSet, env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=../../data/lexicon/predicates.tsv");
    println!("cargo:rerun-if-changed=../../data/enriched/predicates.tsv");
    let dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let mut adjectives = BTreeSet::new();
    let mut stems = BTreeSet::new();
    let mut lines = include_str!("../../data/enriched/predicates.tsv").lines();
    let mut lexical = format!("{}\n", lines.next().expect("predicate header"));
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let [lemma, pos, tag, _, surface, target] = fields.as_slice() else {
            panic!("invalid generated predicate row: {line}");
        };
        // 사전 표면형은 모음 어미의 생산적 활용을 만들지 않는다.
        if *tag != "S" {
            lexical.push_str(line);
            lexical.push('\n');
            continue;
        }
        let base = lemma.strip_suffix('다').expect("predicate lemma");
        if *pos == "VA"
            && surface
                .strip_prefix("c=")
                .and_then(|s| s.strip_suffix('는'))
                == Some(base)
        {
            adjectives.insert(*lemma);
        }
        if *pos == "VV"
            && base.chars().count() == 1
            && let Some(stem) = target.strip_prefix("v=").and_then(|s| s.strip_suffix('다'))
            && stem.starts_with(base)
        {
            stems.insert(stem);
        }
    }
    // 모음이나 ㄹ로 끝나는 표면 뒤에 -은/-을을 따로 붙이는 불규칙 활용.
    let irregular = include_str!("../../data/lexicon/predicates.tsv")
        .lines()
        .chain(include_str!("../../data/enriched/predicates.tsv").lines())
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let lemma = fields.next()?;
            match fields.nth(1)? {
                "DToL" | "DropS" => lemma.strip_suffix('다'),
                _ => None,
            }
        })
        .collect();
    for (file, items) in [
        ("adnominals.rs", adjectives),
        ("voice.rs", stems),
        ("irregular_adnominals.rs", irregular),
    ] {
        let values: Vec<_> = items.into_iter().collect();
        fs::write(dir.join(file), format!("&{values:?}")).expect("predicate forms");
    }
    fs::write(dir.join("lexical.tsv"), lexical).expect("productive predicates");

    println!("cargo:rerun-if-changed=../../data/rules/stdict-short-nominal-derivations.tsv");
    let mut derivations = BTreeSet::new();
    for line in include_str!("../../data/rules/stdict-short-nominal-derivations.tsv")
        .lines()
        .skip(1)
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [root, suffix, _, _, _, _, particle_prefix] = fields.as_slice() else {
            panic!("invalid nominal derivation: {line}");
        };
        derivations.insert((*root, *suffix, *particle_prefix));
    }
    let entries: Vec<_> = derivations.into_iter().collect();
    fs::write(dir.join("nominal_derivations.rs"), format!("&{entries:?}"))
        .expect("nominal derivations");
}
