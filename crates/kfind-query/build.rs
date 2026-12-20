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
    fs::write(output.join("endings.txt"), surfaces.join("\n")).expect("write ending surfaces");
    fs::write(output.join("prefinals.txt"), prefinals.join("\n")).expect("write prefinal surfaces");
}
