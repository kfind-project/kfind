use std::{env, fs, path::PathBuf};

fn main() {
    // Cargo tracks the included catalog as an input to the build script.
    println!("cargo:rerun-if-changed=build.rs");
    let catalog = include_str!("../../data/rules/nikl-modern-endings.tsv");
    let mut surfaces = Vec::new();
    let mut prefinals = Vec::new();
    for row in catalog.lines().skip(1) {
        let mut fields = row.split('\t');
        let surface = fields.next().expect("ending surface");
        let heads = fields.next().expect("ending headwords");
        assert!(!surface.is_empty() && !heads.is_empty());
        surfaces.push(surface);
        // A trailing hyphen precedes the optional homonym number.
        if heads.split('|').all(|head| {
            head.trim_end_matches(|c: char| c.is_ascii_digit())
                .ends_with('-')
        }) {
            prefinals.push(surface);
        }
    }
    assert!(surfaces.windows(2).all(|pair| pair[0] < pair[1]));
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let redirects = include_str!("../../data/rules/nikl-adverb-redirects.tsv");
    let adverbs: Vec<_> = redirects
        .lines()
        .skip(1)
        .map(|row| row.split_once('\t').expect("adverb sense link").0)
        .collect();
    assert!(!adverbs.is_empty() && adverbs.windows(2).all(|pair| pair[0] < pair[1]));
    fs::write(output.join("adverb_redirects.rs"), format!("&{adverbs:?}"))
        .expect("write adverb redirects");
    println!("cargo:rerun-if-changed=../../data/rules/attested-nominal-compound-components.csv");
    let compounds = include_str!("../../data/rules/attested-nominal-compound-components.csv");
    let surnames = compounds
        .lines()
        .filter_map(|line| line.rsplit_once(',')?.1.strip_suffix("/NNP/인명+씨/XSN/*"))
        .collect::<Vec<_>>();
    assert!(!surnames.is_empty() && surnames.windows(2).all(|pair| pair[0] < pair[1]));
    fs::write(output.join("surnames.rs"), format!("&{surnames:?}"))
        .expect("write surname components");
    println!("cargo:rerun-if-changed=../../data/rules/auto-predicate-reviews.tsv");
    let reviews = include_str!("../../data/rules/auto-predicate-reviews.tsv");
    for tag in ["VA", "VV"] {
        let keys: Vec<_> = reviews
            .lines()
            .skip(1)
            .filter_map(|line| {
                let mut fields = line.split('\t');
                (fields.next() == Some(tag)).then(|| fields.nth(1).expect("reviewed lemma"))
            })
            .collect();
        assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
        fs::write(output.join(format!("{tag}.rs")), format!("&{keys:?}"))
            .expect("write reviewed keys");
    }
    fs::write(output.join("endings.txt"), surfaces.join("\n")).expect("write ending surfaces");
    fs::write(output.join("prefinals.txt"), prefinals.join("\n")).expect("write prefinal surfaces");
}
