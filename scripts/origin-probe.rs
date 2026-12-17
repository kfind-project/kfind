use kfind::{Engine, ProjectedAnalysis, SearchQueryOptions, SourceOptions};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let matcher = Engine::new()
        .unwrap()
        .compile(
            &args[1],
            SearchQueryOptions {
                fuzzy: args[3] == "fuzzy",
                precise: args[3] == "precise",
                ..Default::default()
            },
        )
        .unwrap();
    for details in [false, true] {
        let result = matcher.search(
            &args[2],
            SourceOptions {
                details,
                ..Default::default()
            },
        );
        for mut hit in result.matches {
            let span = hit.routed.matched.span.clone();
            if !details {
                println!("hit\t{}\t{}", span.start, span.end);
                continue;
            }
            let alternatives = std::mem::take(&mut hit.alternatives);
            for analysis in std::iter::once(ProjectedAnalysis::from(hit)).chain(alternatives) {
                for (i, atom) in analysis.routed.matched.atoms.iter().enumerate() {
                    let index = analysis
                        .routed
                        .query_atom_indices
                        .get(i)
                        .copied()
                        .unwrap_or(i);
                    for origin in &atom.origins {
                        let a = matcher.analysis(index, origin.analysis_index).unwrap();
                        println!(
                            "{index}\t{}\t{}\t{}\t{:?}\t{}",
                            origin.analysis_index,
                            a.lemma,
                            a.coarse_pos.as_str(),
                            a.fine_pos,
                            a.source.as_str()
                        );
                    }
                }
            }
        }
    }
}
