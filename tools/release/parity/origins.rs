use kfind_morph::{FinePos, GenerateError, PredicatePos};
use kfind_query::{
    CandidateConsumption, CompileErrorKind, CompileOptions, LexiconQueryAnalyzer, Lexicons,
    compile_query,
};
use std::{env, fs, path::PathBuf, sync::Arc};

fn main() {
    let mut args = env::args_os().skip(1);
    let old = fs::read(args.next().expect("baseline lexicon")).unwrap();
    let dir = PathBuf::from(args.next().expect("candidate resources"));
    let lexicon = kfind_data::decode_pos_lexicon(&old).unwrap();
    let mut words: Vec<_> = lexicon
        .entries()
        .iter()
        .filter(|entry| entry.pos == kfind_data::DataFinePos::Vx)
        .map(|entry| entry.lemma.as_str())
        .collect();
    assert_eq!(words.len(), 119);
    let source = include_str!("../../morph-compare/predicates/precision/final.tsv");
    words.extend(
        source
            .lines()
            .skip(1)
            .map(|line| line.split_once('\t').unwrap().0),
    );
    assert_eq!(words.len(), 119 + 993);
    let data = fs::read(dir.join("lexicon.bin")).unwrap();
    let extra = fs::read_to_string(dir.join("predicates.enriched.tsv")).unwrap();
    for (full, enriched) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut lexicons = Lexicons::embedded().unwrap();
        if full {
            lexicons.load_full_pos(&data).unwrap();
        }
        if enriched {
            lexicons.load_enriched_predicates("audit", &extra).unwrap();
        }
        let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));
        let mut rejected = 0;
        for &word in &words {
            for prefix in ["", "v:", "adj:"] {
                let query = format!("{prefix}{word}");
                let result = compile_query(&query, &CompileOptions::default(), &analyzer);
                // Without Full POS, the two jamo-only entries cannot generate forced forms.
                if !full && !prefix.is_empty() && matches!(word, "ㅓㅆ다" | "ㅕㅆ다") {
                    let error = result.err().expect("expected an invalid lemma");
                    assert!(
                        matches!(*error.kind,CompileErrorKind::Generate(GenerateError::InvalidLemma(ref lemma)) if lemma.as_ref() == word)
                    );
                    rejected += 1;
                    continue;
                }
                for atom in result.unwrap().atoms {
                    assert!(
                        atom.analyses.iter().all(|analysis| !matches!(
                            analysis.fine_pos,
                            FinePos::AuxiliaryVerb | FinePos::AuxiliaryAdjective
                        )),
                        "{query}"
                    );
                    for program in atom.programs {
                        assert!(
                            program
                                .origins
                                .iter()
                                .all(|origin| usize::from(origin.analysis_index)
                                    < atom.analyses.len())
                        );
                        if let CandidateConsumption::PredicateContinuation {
                            source_positions,
                            ..
                        }
                        | CandidateConsumption::StructuralPredicateEnding {
                            source_positions,
                            ..
                        } = program.consumption
                        {
                            for pos in [
                                PredicatePos::AuxiliaryVerb,
                                PredicatePos::AuxiliaryAdjective,
                            ] {
                                assert!(!source_positions.contains(pos), "{query}");
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(rejected, if full { 0 } else { 4 });
        println!(
            "full={full} enriched={enriched} attempts={} rejected={rejected}",
            words.len() * 3
        );
    }
}
