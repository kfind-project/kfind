#[cfg(feature = "structured-profile")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use kfind_data::{COMPONENT_RESOURCE_SOURCE_DIGEST, decode_component_resource};
    use kfind_matcher::MorphMatcher;
    use kfind_query::{
        CompileOptions, LexiconQueryAnalyzer, Lexicons, NormalizationMode, compile_query,
    };
    use std::{fs, path::Path, sync::Arc};

    let args: Vec<_> = std::env::args().skip(1).collect();
    let [dir, query, text, offset, limit] = args.as_slice() else {
        return Err("DATA QUERY TEXT BYTE_OFFSET LIMIT".into());
    };
    let dir = Path::new(dir);
    let mut lexicons = Lexicons::embedded_with(Some(&fs::read(dir.join("lexicon.bin"))?), None)?;
    lexicons.load_enriched_predicates(
        "predicates.enriched.tsv",
        &fs::read_to_string(dir.join("predicates.enriched.tsv"))?,
    )?;
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..Default::default()
    };
    let plan = compile_query(
        query,
        &options,
        &LexiconQueryAnalyzer::new(Arc::new(lexicons)),
    )?;
    if plan.atoms.len() != 1 {
        return Err("단일 질의 단위가 필요합니다".into());
    }
    let component = dir.join("morphology-component-compact.kfc");
    let resource = decode_component_resource(
        "component",
        fs::read(component)?,
        &COMPONENT_RESOURCE_SOURCE_DIGEST,
    )?;
    let matcher = MorphMatcher::with_component_resource(Arc::new(plan), Arc::new(resource))?;
    let at = offset.parse()?;
    if !text.is_char_boundary(at) {
        return Err("UTF-8 문자 경계가 필요합니다".into());
    }
    print!("{}", matcher.trace_candidates(text, at, limit.parse()?));
    Ok(())
}

#[cfg(not(feature = "structured-profile"))]
fn main() {
    eprintln!("--features structured-profile 옵션이 필요합니다");
    std::process::exit(2);
}
