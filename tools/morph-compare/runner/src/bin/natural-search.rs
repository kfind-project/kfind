//! Detailed observations for the natural corpus. No labels enter the matcher.
use anyhow::{Context, Result, bail};
use kfind::{Engine, InputScope, ResourceBundle, SearchMode, SearchQueryOptions, SourceOptions};
use serde::Deserialize;
use serde_json::json;
use std::{
    fs,
    io::{self, BufRead, Write},
};

#[derive(Deserialize)]
struct Request {
    query: String,
    text: String,
    scope: String,
    derived: bool,
}

fn resource(key: &str) -> Result<Vec<u8>> {
    Ok(fs::read(std::env::var_os(key).context(key.to_owned())?)?)
}

fn main() -> Result<()> {
    let policy = std::env::args().nth(1).context("missing policy")?;
    let mode = match policy.as_str() {
        "smart" | "precise" | "fuzzy" | "recall" => SearchMode::Smart,
        "exact" => SearchMode::Exact,
        "broad" => SearchMode::Broad,
        _ => bail!("unknown policy {policy}"),
    };
    let profile = std::env::args().nth(2).unwrap_or_else(|| "FR".into());
    let (full, enriched) = match profile.as_str() {
        "E" => (false, false),
        "F" => (true, false),
        "R" => (false, true),
        "FR" => (true, true),
        _ => bail!("unknown lexicon profile {profile}"),
    };
    let lexicon = full
        .then(|| resource("KFIND_FULL_POS_LEXICON"))
        .transpose()?;
    let predicates = enriched
        .then(|| resource("KFIND_ENRICHED_PREDICATES"))
        .transpose()?;
    let engine = Engine::with_resources(ResourceBundle {
        full_pos: lexicon.as_deref(),
        component: Some(resource("KFIND_COMPONENT_RESOURCE")?),
        enriched_predicates: predicates.as_deref().map(std::str::from_utf8).transpose()?,
    })?;
    eprintln!("profile={profile} full_pos={full} enriched={enriched} component=true");
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let case: Request = serde_json::from_str(&line?)?;
        let options = SearchQueryOptions {
            mode,
            precise: policy == "precise",
            fuzzy: policy == "fuzzy",
            derived: case.derived,
            ..Default::default()
        };
        let compiled = if policy == "recall" {
            engine
                .prepare_fuzzy_recall(&case.query, options)
                .and_then(|prepared| prepared.compile(&engine))
        } else {
            engine.compile(&case.query, options)
        };
        if profile != "FR"
            && matches!(
                compiled,
                Err(kfind::SearchCompileError::Policy(
                    kfind::SearchPolicyError::RequiresMorphology
                ))
            )
        {
            writeln!(out, "{}", json!({"unsupported":"requires-morphology"}))?;
            continue;
        }
        let matcher = compiled.with_context(|| case.query.clone())?;
        let (scope, extension) = match case.scope.as_str() {
            "raw" => (InputScope::Raw, ""),
            "markdown" => (InputScope::Text, "md"),
            "comment" => (InputScope::Comments, "py"),
            _ => bail!("unknown scope {}", case.scope),
        };
        let result = matcher.search(
            &case.text,
            SourceOptions {
                scope,
                extension,
                details: true,
                limit: None,
            },
        );
        let mut hits = Vec::new();
        for hit in result.matches {
            let matched = hit.routed.matched;
            let mut atoms = Vec::new();
            for (atom, index) in matched.atoms.iter().zip(hit.routed.query_atom_indices) {
                let mut analyses = Vec::new();
                for origin in &atom.origins {
                    let analysis = matcher
                        .analysis(index, origin.analysis_index)
                        .context("missing analysis")?;
                    analyses.push((&analysis.lemma, analysis.coarse_pos.as_str()));
                }
                atoms.push(json!({"core":[atom.core.start,atom.core.end],
                    "token":[atom.token.start,atom.token.end], "analysis":analyses}));
            }
            let span = [matched.span.start, matched.span.end];
            let fragments: Vec<_> = hit.fragments.iter().map(|r| [r.start, r.end]).collect();
            let edits: Vec<_> = hit
                .recoveries
                .iter()
                .flat_map(|r| &r.source_edits)
                .map(|r| [r.start, r.end])
                .collect();
            hits.push(json!({"span":span,"fragments":fragments,"atoms":atoms,
                "recovered":hit.recovered,"edits":edits}));
        }
        writeln!(
            out,
            "{}",
            json!({"hits":hits,
            "verification":result.progress.verification.as_str(),
            "enumeration":result.progress.enumeration.as_str(),
            "limited":result.progress.presentation_limited})
        )?;
    }
    out.flush()?;
    Ok(())
}
