use std::collections::BTreeSet;
use std::sync::Arc;

use kfind_data::{
    DataAlternation, DataFinePos, LexiconData, NominalRecord, PredicateRecord, collect_pos_entries,
    encode_pos_lexicon, parse_user_lexicon_toml,
};
use kfind_morph::{CoarsePos, FinePos, LexicalAlternation};
use kfind_query::{
    AnalysisSource, CandidateConsumption, CompileOptionOverrides, CompileOptions, ExpandMode,
    LexiconQueryAnalyzer, Lexicons, Morphology, QueryAnalyzer, QueryAtom, QueryDiagnostic,
    compile_query,
};

fn atom(value: &str) -> QueryAtom {
    QueryAtom {
        auxiliary_only: false,
        raw: value.into(),
        forced_pos: None,
        quoted_literal: false,
    }
}

#[test]
fn automatic_review_preserves_dictionary_forced_and_user_origins() {
    let rows: Vec<_> = include_str!("../../../data/rules/auto-predicate-reviews.tsv")
        .lines()
        .skip(1)
        .map(|line| {
            let mut fields = line.split('\t');
            let tag = fields.next().unwrap();
            let lemma = fields.nth(1).unwrap();
            (lemma, DataFinePos::parse(tag).unwrap())
        })
        .collect();
    let data = LexiconData {
        predicates: rows
            .iter()
            .map(|&(lemma, pos)| PredicateRecord {
                lemma: lemma.into(),
                pos,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..Default::default()
    };
    let full = encode_pos_lexicon(&collect_pos_entries(&data)).unwrap();
    let lexicons = Lexicons::embedded_with(Some(&full), None).unwrap();
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons.clone()));
    for &(lemma, pos) in &rows {
        assert!(
            lexicons
                .lookup(lemma)
                .iter()
                .any(|a| a.source == AnalysisSource::FullPosLexicon),
            "{lemma}"
        );
        let mut forced = atom(lemma);
        forced.forced_pos = Some(if pos == DataFinePos::Vv {
            CoarsePos::Verb
        } else {
            CoarsePos::Adjective
        });
        assert!(
            analyzer
                .analyze(&forced)
                .unwrap()
                .iter()
                .any(|a| a.source == AnalysisSource::Forced),
            "{lemma}"
        );
        let plan = compile_query(lemma, &CompileOptions::default(), &analyzer).unwrap();
        assert!(
            plan.diagnostics
                .iter()
                .any(|d| matches!(d, QueryDiagnostic::UnregisteredDaLiteralOnly { .. })),
            "{lemma} {:?}",
            plan.atoms[0].analyses
        );
    }
    // Supply a second Full POS reading to isolate the source POS in both directions.
    let mut paired = data;
    let mut opposite = paired.predicates.clone();
    for entry in &mut opposite {
        entry.pos = if entry.pos == DataFinePos::Vv {
            DataFinePos::Va
        } else {
            DataFinePos::Vv
        };
    }
    let other = LexiconData {
        predicates: opposite,
        ..Default::default()
    };
    let full = encode_pos_lexicon(&collect_pos_entries(&other)).unwrap();
    let single = Lexicons::embedded_with(Some(&full), None).unwrap();
    let single = LexiconQueryAnalyzer::new(Arc::new(single));
    paired.predicates.extend(other.predicates);
    let full = encode_pos_lexicon(&collect_pos_entries(&paired)).unwrap();
    let dual = Lexicons::embedded_with(Some(&full), None).unwrap();
    let dual = LexiconQueryAnalyzer::new(Arc::new(dual));
    for &(lemma, _) in &rows {
        // Previously confirmed aliases (e.g. 어떠/VA) stay excluded even in isolation.
        let query = atom(lemma);
        assert_eq!(
            dual.analyze(&query).unwrap(),
            single.analyze(&query).unwrap(),
            "{lemma}"
        );
    }
    for replace in [false, true] {
        let mut lexicons = lexicons.clone();
        let text = rows.iter().map(|&(lemma,pos)| {
            let tag = if pos == DataFinePos::Vv { "verb" } else { "adjective" };
            format!("[[predicate]]\nlemma='{lemma}'\npos='{tag}'\nalternation='Regular'\nreplace={replace}\n")
        }).collect::<String>();
        let user = parse_user_lexicon_toml("user", &text, lexicons.rules()).unwrap();
        lexicons.merge_user(&user);
        let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));
        for &(lemma, _) in &rows {
            let analyses = analyzer.analyze(&atom(lemma)).unwrap();
            assert!(
                analyses
                    .iter()
                    .any(|a| a.source == AnalysisSource::UserLexicon),
                "{lemma}"
            );
            assert!(
                analyses
                    .iter()
                    .all(|a| a.source != AnalysisSource::FullPosLexicon),
                "{lemma}"
            );
        }
    }
}

#[test]
fn verified_predicate_corrections_apply_to_inference_and_old_full_pos_rows() {
    let corrected = [
        ("같다", DataFinePos::Vv, CoarsePos::Verb),
        ("깨끗하다", DataFinePos::Vv, CoarsePos::Verb),
        ("맛있다", DataFinePos::Vv, CoarsePos::Verb),
        ("충실하다", DataFinePos::Vv, CoarsePos::Verb),
        ("늙다", DataFinePos::Va, CoarsePos::Adjective),
        ("듣다", DataFinePos::Va, CoarsePos::Adjective),
        ("웃다", DataFinePos::Va, CoarsePos::Adjective),
        ("읽다", DataFinePos::Va, CoarsePos::Adjective),
        ("지다", DataFinePos::Va, CoarsePos::Adjective),
        ("나쁘다", DataFinePos::Vv, CoarsePos::Verb),
        ("걷다", DataFinePos::Va, CoarsePos::Adjective),
        ("피곤하다", DataFinePos::Vv, CoarsePos::Verb),
        ("세련되다", DataFinePos::Vv, CoarsePos::Verb),
        ("우울하다", DataFinePos::Vv, CoarsePos::Verb),
        ("잘나다", DataFinePos::Va, CoarsePos::Adjective),
        ("척하다", DataFinePos::Va, CoarsePos::Adjective),
        ("재끼다", DataFinePos::Vv, CoarsePos::Verb),
        ("아니하다", DataFinePos::Vv, CoarsePos::Verb),
    ];
    let old_data = LexiconData {
        predicates: corrected
            .iter()
            .map(|&(lemma, pos, _)| PredicateRecord {
                lemma: lemma.to_owned(),
                pos,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..LexiconData::default()
    };
    let old_pos = encode_pos_lexicon(&collect_pos_entries(&old_data)).unwrap();
    for full_pos in [None, Some(old_pos.as_slice())] {
        let lexicons = Lexicons::embedded_with(full_pos, None).unwrap();
        let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));
        for (lemma, _, pos) in corrected {
            let mut forced = atom(lemma);
            forced.forced_pos = Some(pos);
            assert!(analyzer.analyze(&forced).unwrap().is_empty(), "{lemma}");
        }
        for lemma in ["깨끗하다", "충실하다", "피곤하다", "세련되다", "우울하다"]
        {
            let analyses = analyzer.analyze(&atom(lemma)).unwrap();
            assert!(
                matches!(analyses.as_slice(), [analysis] if analysis.fine_pos == FinePos::Adjective)
            );
        }
        for (lemma, pos) in [
            ("플러그인하다", CoarsePos::Verb),
            ("듣다", CoarsePos::Verb),
            ("지다", CoarsePos::Verb),
            ("질다", CoarsePos::Adjective),
            ("못하다", CoarsePos::Verb),
            ("못하다", CoarsePos::Adjective),
        ] {
            let mut forced = atom(lemma);
            forced.forced_pos = Some(pos);
            assert!(!analyzer.analyze(&forced).unwrap().is_empty(), "{lemma}");
        }
    }
}

#[test]
fn verified_predicate_corrections_preserve_literal_and_user_pos() {
    let mut lexicons = Lexicons::embedded().unwrap();
    let literal_options = CompileOptions {
        expand: ExpandMode::Literal,
        ..CompileOptions::default()
    };
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons.clone()));
    let literal = compile_query("v:깨끗하다", &literal_options, &analyzer).unwrap();
    assert!(!literal.atoms[0].programs.is_empty());

    let user = parse_user_lexicon_toml(
        "user.toml",
        "[[predicate]]\nlemma = \"깨끗하다\"\npos = \"verb\"\nalternation = \"Ha\"\n",
        lexicons.rules(),
    )
    .unwrap();
    lexicons.merge_user(&user);
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));
    let plan = compile_query("v:깨끗하다", &CompileOptions::default(), &analyzer).unwrap();
    assert!(!plan.atoms[0].programs.is_empty());
}

#[test]
fn embedded_lexicon_preserves_multiple_predicate_analyses() {
    let lexicons = Arc::new(Lexicons::embedded().unwrap());
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let analyses = analyzer.analyze(&atom("걷다")).unwrap();

    assert_eq!(analyses.len(), 2);
    let alternations = analyses
        .iter()
        .filter_map(|analysis| match &analysis.morphology {
            Morphology::Predicate(predicate) => Some(predicate.alternation),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        alternations,
        BTreeSet::from([LexicalAlternation::Regular, LexicalAlternation::DToL])
    );
}

#[test]
fn auxiliary_only_lemmas_cannot_generate_predicates_with_or_without_old_tags() {
    let words = [
        "아니하다",
        "척하다",
        "재끼다",
        "듯하다",
        "성부르다",
        "성싶다",
        "싶다",
    ];
    let old = LexiconData {
        predicates: words
            .iter()
            .flat_map(|&lemma| {
                [DataFinePos::Vv, DataFinePos::Va, DataFinePos::Vx]
                    .into_iter()
                    .filter(move |&pos| match lemma {
                        "아니하다" | "재끼다" => pos != DataFinePos::Va,
                        "척하다" => pos != DataFinePos::Vv,
                        _ => true,
                    })
                    .map(move |pos| PredicateRecord {
                        lemma: lemma.into(),
                        pos,
                        alternation: DataAlternation::Regular,
                        flags: BTreeSet::new(),
                        overrides: Vec::new(),
                        derivations: Vec::new(),
                    })
            })
            .collect(),
        ..Default::default()
    };
    let data = encode_pos_lexicon(&collect_pos_entries(&old)).unwrap();
    for full in [None, Some(data.as_slice())] {
        let analyzer =
            LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded_with(full, None).unwrap()));
        for lemma in words {
            let auto = analyzer.analyze(&atom(lemma)).unwrap();
            assert!(
                matches!(auto.as_slice(), [a] if a.fine_pos == FinePos::Literal),
                "{lemma}"
            );
            for (tag, pos) in [("v:", CoarsePos::Verb), ("adj:", CoarsePos::Adjective)] {
                for (q, global_pos) in [
                    (format!("{tag}{lemma}"), None),
                    (lemma.to_owned(), Some(pos)),
                ] {
                    let plan = compile_query(
                        &q,
                        &CompileOptions {
                            global_pos,
                            ..Default::default()
                        },
                        &analyzer,
                    )
                    .unwrap();
                    assert!(plan.atoms[0].programs.is_empty(), "{q}");
                }
            }
        }
    }
}

#[test]
fn query_programs_only_keep_independent_predicates() {
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    for (query, pos, expected) in [
        ("않다", CoarsePos::Adjective, &[][..]),
        ("않다", CoarsePos::Verb, &[FinePos::Verb][..]),
        ("아니하다", CoarsePos::Adjective, &[][..]),
        ("못하다", CoarsePos::Adjective, &[FinePos::Adjective][..]),
    ] {
        let options = CompileOptions::resolve(CompileOptionOverrides {
            pos: Some(pos),
            ..CompileOptionOverrides::default()
        })
        .unwrap();
        let plan = compile_query(query, &options, &analyzer).unwrap();
        let atom = &plan.atoms[0];
        let actual = atom
            .analyses
            .iter()
            .map(|analysis| analysis.fine_pos)
            .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected.iter().copied().collect(), "{query}");
        for (index, analysis) in atom.analyses.iter().enumerate() {
            assert!(
                atom.programs.iter().any(|program| program
                    .origins
                    .iter()
                    .any(|origin| usize::from(origin.analysis_index) == index)),
                "{query} {:?}",
                analysis.fine_pos
            );
        }
    }
}

#[test]
fn full_pos_adds_homonymous_pos_without_replacing_core_entries() {
    let full_data = LexiconData {
        nominals: vec![NominalRecord {
            lemma: "새".to_owned(),
            pos: DataFinePos::Nng,
            flags: BTreeSet::new(),
            overrides: Vec::new(),
        }],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let lexicons = Arc::new(Lexicons::embedded_with(Some(&binary), None).unwrap());
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let analyses = analyzer.analyze(&atom("새")).unwrap();

    assert!(
        analyses
            .iter()
            .any(|analysis| analysis.coarse_pos == CoarsePos::Noun
                && analysis.source == AnalysisSource::FullPosLexicon)
    );
    assert!(
        analyses
            .iter()
            .any(|analysis| analysis.coarse_pos == CoarsePos::Determiner)
    );
    let plan = compile_query("새", &CompileOptions::default(), &analyzer).unwrap();
    assert!(
        !plan
            .diagnostics
            .contains(&QueryDiagnostic::FullPosLexiconUnavailable)
    );
}

#[test]
fn embedded_lexicon_includes_the_exact_common_determiner() {
    let lexicons = Arc::new(Lexicons::embedded().unwrap());
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let analyses = analyzer.analyze(&atom("몇")).unwrap();

    assert!(analyses.iter().any(|analysis| {
        analysis.coarse_pos == CoarsePos::Determiner
            && analysis.fine_pos == FinePos::Determiner
            && analysis.source == AnalysisSource::BuiltinLexicon
            && analysis.morphology == Morphology::Exact
    }));
}

#[test]
fn full_pos_adds_regular_analysis_for_non_core_predicates() {
    let full_data = LexiconData {
        predicates: vec![PredicateRecord {
            lemma: "달리다".to_owned(),
            pos: DataFinePos::Vv,
            alternation: DataAlternation::Regular,
            flags: BTreeSet::new(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        }],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let lexicons = Arc::new(Lexicons::embedded_with(Some(&binary), None).unwrap());
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let analyses = analyzer.analyze(&atom("달리다")).unwrap();

    assert!(analyses.iter().any(|analysis| {
        analysis.source == AnalysisSource::FullPosLexicon
            && matches!(
                &analysis.morphology,
                Morphology::Predicate(predicate)
                    if predicate.alternation == LexicalAlternation::Regular
            )
    }));
}

#[test]
fn full_pos_preserves_multiple_predicate_pos_candidates() {
    let full_data = LexiconData {
        predicates: vec![
            PredicateRecord {
                lemma: "밝다".to_owned(),
                pos: DataFinePos::Vv,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            },
            PredicateRecord {
                lemma: "밝다".to_owned(),
                pos: DataFinePos::Va,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            },
        ],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(
        Lexicons::embedded_with(Some(&binary), None).unwrap(),
    ));
    let analyses = analyzer.analyze(&atom("밝다")).unwrap();

    assert_eq!(analyses.len(), 2);
    assert!(analyses.iter().all(|analysis| {
        analysis.source == AnalysisSource::FullPosLexicon
            && matches!(analysis.coarse_pos, CoarsePos::Verb | CoarsePos::Adjective)
    }));
}

#[test]
fn full_pos_preserves_productive_alternation_for_non_core_predicates() {
    let full_data = LexiconData {
        predicates: vec![PredicateRecord {
            lemma: "커스텀하다".to_owned(),
            pos: DataFinePos::Vv,
            alternation: DataAlternation::Regular,
            flags: BTreeSet::new(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        }],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let lexicons = Arc::new(Lexicons::embedded_with(Some(&binary), None).unwrap());
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let analyses = analyzer.analyze(&atom("커스텀하다")).unwrap();

    assert!(analyses.iter().any(|analysis| {
        analysis.source == AnalysisSource::FullPosLexicon
            && matches!(
                &analysis.morphology,
                Morphology::Predicate(predicate)
                    if predicate.alternation == LexicalAlternation::Ha
            )
    }));
    let plan = compile_query("커스텀하다", &CompileOptions::default(), &analyzer).unwrap();
    let anchors = plan.atoms[0]
        .programs
        .iter()
        .map(|branch| String::from_utf8_lossy(&branch.anchor))
        .collect::<BTreeSet<_>>();
    assert!(anchors.contains("커스텀해"));
    assert!(!anchors.contains("커스텀핬"));
}

#[test]
fn known_predicate_shape_selects_productive_alternation_for_its_pos() {
    let full_data = LexiconData {
        predicates: vec![
            PredicateRecord {
                lemma: "가난하다".to_owned(),
                pos: DataFinePos::Va,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            },
            PredicateRecord {
                lemma: "자유롭다".to_owned(),
                pos: DataFinePos::Va,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            },
        ],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(
        Lexicons::embedded_with(Some(&binary), None).unwrap(),
    ));

    for (lemma, expected) in [
        ("가난하다", LexicalAlternation::Ha),
        ("자유롭다", LexicalAlternation::BToWo),
    ] {
        assert!(
            analyzer
                .analyze(&atom(lemma))
                .unwrap()
                .iter()
                .any(|analysis| {
                    matches!(
                        &analysis.morphology,
                        Morphology::Predicate(predicate) if predicate.alternation == expected
                    )
                })
        );
    }
}

#[test]
fn dictionary_surfaces_preserve_inflection_and_derivation_boundaries() {
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_enriched_predicates(
            "fixture.tsv",
            concat!(
                "lemma\tpos\talternation\tflags\toverrides\n",
                "있다\tVA\tSurfaceOnly\t\tlexical.dictionary-conjugation=있는\n",
                "같다\tVA\tSurfaceOnly\t\tlexical.dictionary-adverbial-i=같이\n",
                "상관없다\tVA\tSurfaceOnly\t\tlexical.dictionary-related-adverb=상관없이\n",
            ),
        )
        .unwrap();
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));

    let inflection = compile_query("있다", &CompileOptions::default(), &analyzer).unwrap();
    assert!(inflection.atoms[0].programs.iter().any(|branch| {
        branch.anchor.as_ref() == "있는".as_bytes()
            && branch.origins.iter().any(|origin| {
                origin
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "lexical.dictionary-conjugation")
            })
    }));

    let adverbial = compile_query("같다", &CompileOptions::default(), &analyzer).unwrap();
    let branch = adverbial.atoms[0]
        .programs
        .iter()
        .find(|branch| {
            branch.anchor.as_ref() == "같이".as_bytes()
                && branch.origins.iter().any(|origin| {
                    origin
                        .rule_path
                        .iter()
                        .any(|rule| rule.as_str() == "lexical.dictionary-adverbial-i")
                })
        })
        .expect("dictionary-attested adverbial branch");
    assert_eq!(branch.consumption, CandidateConsumption::Anchor);
    assert_eq!(branch.structural_patterns()[0].fine_pos, DataFinePos::Mag);
    assert_eq!(
        branch.structural_patterns()[0].component_capability,
        kfind_morph::ComponentCapability::WholeOnly
    );

    let default_plan = compile_query("상관없다", &CompileOptions::default(), &analyzer).unwrap();
    assert!(
        default_plan.atoms[0]
            .programs
            .iter()
            .all(|branch| branch.anchor.as_ref() != "상관없이".as_bytes())
    );
    let derivation_options = CompileOptions {
        expand: ExpandMode::Derivation,
        ..CompileOptions::default()
    };
    let derivation = compile_query("상관없다", &derivation_options, &analyzer).unwrap();
    // 원형에서 파생한 부사에는 원래 용언의 어미를 이어 붙일 수 없다.
    for program in derivation.atoms[0].programs.iter().filter(|program| {
        program.origins.iter().any(|origin| {
            origin
                .rule_path
                .iter()
                .any(|rule| rule.as_str() == "lexical.dictionary-related-adverb")
        })
    }) {
        assert_eq!(program.consumption, CandidateConsumption::Anchor);
        assert_eq!(program.structural_patterns()[0].fine_pos, DataFinePos::Mag);
        assert_eq!(
            program.structural_patterns()[0].component_capability,
            kfind_morph::ComponentCapability::WholeOnly
        );
    }
    assert!(derivation.atoms[0].programs.iter().any(|branch| {
        branch.anchor.as_ref() == "상관없이".as_bytes()
            && branch.origins.iter().any(|origin| {
                origin
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "lexical.dictionary-related-adverb")
            })
    }));
}

#[test]
fn dictionary_voice_derivation_reuses_the_target_predicate_inflection() {
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_enriched_predicates(
            "fixture.tsv",
            concat!(
                "lemma\tpos\talternation\tflags\toverrides\tderivations\n",
                "밀다\tVV\tSurfaceOnly\t\t\tlexical.dictionary-voice=밀리다\n",
            ),
        )
        .unwrap();
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));

    let inflection = compile_query("밀다", &CompileOptions::default(), &analyzer).unwrap();
    assert!(inflection.atoms[0].programs.iter().any(|branch| {
        branch.anchor.as_ref() == "밀려".as_bytes()
            && branch.origins.iter().any(|origin| {
                origin
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "lexical.dictionary-voice")
            })
    }));

    let literal = compile_query(
        "밀다",
        &CompileOptions {
            expand: ExpandMode::Literal,
            ..CompileOptions::default()
        },
        &analyzer,
    )
    .unwrap();
    assert!(
        literal.atoms[0]
            .programs
            .iter()
            .all(|branch| branch.anchor.as_ref() != "밀려".as_bytes())
    );
}

#[test]
fn distinct_dictionary_voice_derivations_compile_independently() {
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_enriched_predicates(
            "fixture.tsv",
            concat!(
                "lemma\tpos\talternation\tflags\toverrides\tderivations\n",
                "들다\tVV\tSurfaceOnly\t\t\tlexical.dictionary-voice=들리다\n",
                "들다\tVV\tSurfaceOnly\t\t\tlexical.dictionary-voice=들이다\n",
            ),
        )
        .unwrap();
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));

    let plan = compile_query("들다", &CompileOptions::default(), &analyzer).unwrap();

    assert!(
        plan.atoms[0]
            .programs
            .iter()
            .any(|branch| branch.anchor.as_ref() == "들려".as_bytes())
    );
    assert!(
        plan.atoms[0]
            .programs
            .iter()
            .any(|branch| branch.anchor.as_ref() == "들여".as_bytes())
    );
}

#[test]
fn core_predicate_analysis_suppresses_the_same_full_pos_coarse_pos() {
    let full_data = LexiconData {
        predicates: vec![
            PredicateRecord {
                lemma: "걷다".to_owned(),
                pos: DataFinePos::Vv,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            },
            PredicateRecord {
                lemma: "걷다".to_owned(),
                pos: DataFinePos::Vx,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            },
            PredicateRecord {
                lemma: "걷다".to_owned(),
                pos: DataFinePos::Va,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            },
        ],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let lexicons = Arc::new(Lexicons::embedded_with(Some(&binary), None).unwrap());
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let analyses = analyzer.analyze(&atom("걷다")).unwrap();

    assert!(analyses.iter().any(|analysis| {
        analysis.source == AnalysisSource::BuiltinLexicon && analysis.fine_pos == FinePos::Verb
    }));
    assert!(analyses.iter().all(|a| a.fine_pos != FinePos::Adjective));
    assert!(!analyses.iter().any(|analysis| {
        analysis.source == AnalysisSource::FullPosLexicon
            && matches!(analysis.fine_pos, FinePos::Verb | FinePos::AuxiliaryVerb)
    }));
}

#[test]
fn automatic_predicates_yield_to_loaded_analyses_in_either_order() {
    let data = LexiconData {
        predicates: [DataFinePos::Va, DataFinePos::Vv, DataFinePos::Vx]
            .map(|pos| PredicateRecord {
                lemma: "없다".to_owned(),
                pos,
                alternation: DataAlternation::Regular,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .into(),
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&data)).unwrap();
    let enriched = include_str!("../../../data/enriched/predicates.tsv");
    let mut outcomes = Vec::new();
    for full_first in [true, false] {
        let mut analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
        // A truncated header must fail without changing the next automatic query.
        assert!(analyzer.load_full_pos(&binary[..1]).is_err());
        let initial = analyzer.analyze(&atom("없다")).unwrap();
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].source, AnalysisSource::BuiltinLexicon);
        if full_first {
            analyzer.load_full_pos(&binary).unwrap();
        } else {
            analyzer.load_enriched_predicates(enriched).unwrap();
        }
        let partial = analyzer.analyze(&atom("없다")).unwrap();
        assert!(partial.iter().all(|a| a.source
            == if full_first {
                AnalysisSource::FullPosLexicon
            } else {
                AnalysisSource::EnrichedLexicon
            }));
        if full_first {
            analyzer.load_enriched_predicates(enriched).unwrap();
        } else {
            analyzer.load_full_pos(&binary).unwrap();
        }
        let combined = analyzer.analyze(&atom("없다")).unwrap();
        assert!(combined.iter().all(|a| a.fine_pos == FinePos::Adjective));
        assert_eq!(
            combined
                .iter()
                .filter(|a| a.source == AnalysisSource::FullPosLexicon)
                .count(),
            1
        );
        let mut surfaces = Vec::new();
        let mut targets = Vec::new();
        let mut enriched_count = 0;
        for analysis in combined
            .iter()
            .filter(|a| a.source == AnalysisSource::EnrichedLexicon)
        {
            let Morphology::Predicate(entry) = &analysis.morphology else {
                panic!("보강 용언의 형태 정보가 필요합니다");
            };
            enriched_count += 1;
            surfaces.extend(entry.overrides.iter().map(|form| form.surface.as_ref()));
            targets.extend(entry.derivations.iter().map(|d| d.target_lemma.as_ref()));
        }
        surfaces.sort_unstable();
        assert_eq!(enriched_count, 3);
        assert_eq!(surfaces, ["없는", "없이"]);
        assert_eq!(targets, ["없애다"]);
        outcomes.push(combined);
    }
    assert_eq!(outcomes[0], outcomes[1]);
}

#[test]
fn user_replacement_controls_predicate_fallback_before_inflection() {
    for (tag, expected) in [
        ("auxiliary-verb", FinePos::Literal),
        ("auxiliary-adjective", FinePos::Literal),
        ("verb", FinePos::Verb),
        ("adjective", FinePos::Adjective),
    ] {
        let mut l = Lexicons::embedded().unwrap();
        let user = parse_user_lexicon_toml(
            "user.toml",
            &format!(
                r#"[[predicate]]
lemma = "못하다"
pos = "{tag}"
alternation = "Ha"
replace = true
"#
            ),
            l.rules(),
        )
        .unwrap();
        l.merge_user(&user);
        let analyzer = LexiconQueryAnalyzer::new(Arc::new(l));
        let analyses = analyzer.analyze(&atom("못하다")).unwrap();
        assert!(
            matches!(&analyses[..], [a] if a.fine_pos == expected),
            "{tag}"
        );
        if expected == FinePos::Literal {
            for query in ["v:못하다", "adj:못하다"] {
                let plan = compile_query(query, &CompileOptions::default(), &analyzer).unwrap();
                assert!(plan.atoms[0].programs.is_empty());
            }
        }
    }
}

#[test]
fn user_replace_suppresses_lazy_full_pos_category() {
    let full_data = LexiconData {
        predicates: vec![PredicateRecord {
            lemma: "달리다".to_owned(),
            pos: DataFinePos::Vv,
            alternation: DataAlternation::Regular,
            flags: BTreeSet::new(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        }],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let mut lexicons = Lexicons::embedded_with(Some(&binary), None).unwrap();
    let user = parse_user_lexicon_toml(
        "user.toml",
        concat!(
            "[[predicate]]\n",
            "lemma = \"달리다\"\n",
            "pos = \"verb\"\n",
            "alternation = \"DToL\"\n",
            "replace = true\n",
        ),
        lexicons.rules(),
    )
    .unwrap();
    lexicons.merge_user(&user);
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));

    let analyses = analyzer.analyze(&atom("달리다")).unwrap();

    assert_eq!(analyses.len(), 1);
    assert_eq!(analyses[0].source, AnalysisSource::UserLexicon);
    assert!(matches!(
        &analyses[0].morphology,
        Morphology::Predicate(predicate)
            if predicate.alternation == LexicalAlternation::DToL
    ));

    // The replaced full POS verb cannot license fallback after a VX-only replacement.
    let mut lexicons = Lexicons::embedded_with(Some(&binary), None).unwrap();
    let auxiliary = parse_user_lexicon_toml(
        "user.toml",
        r#"[[predicate]]
lemma = "달리다"
pos = "auxiliary-verb"
alternation = "Regular"
replace = true
"#,
        lexicons.rules(),
    )
    .unwrap();
    lexicons.merge_user(&auxiliary);
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));
    for query in ["adj:달리다", "v:달리다"] {
        let plan = compile_query(query, &CompileOptions::default(), &analyzer).unwrap();
        assert!(plan.atoms[0].programs.is_empty(), "{query}");
    }
}

#[test]
fn user_nominal_replace_prevents_forced_full_pos_fallback_union() {
    let full_data = LexiconData {
        nominals: vec![NominalRecord {
            lemma: "명".to_owned(),
            pos: DataFinePos::Nng,
            flags: BTreeSet::new(),
            overrides: Vec::new(),
        }],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let mut lexicons = Lexicons::embedded_with(Some(&binary), None).unwrap();
    let user = parse_user_lexicon_toml(
        "user.toml",
        concat!(
            "[[nominal]]\n",
            "surface = \"명\"\n",
            "pos = \"dependent-noun\"\n",
            "replace = true\n",
        ),
        lexicons.rules(),
    )
    .unwrap();
    lexicons.merge_user(&user);
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));
    let mut query = atom("명");
    query.forced_pos = Some(CoarsePos::Noun);

    let analyses = analyzer.analyze(&query).unwrap();

    assert_eq!(analyses.len(), 1);
    assert_eq!(analyses[0].fine_pos, FinePos::DependentNoun);
    assert_eq!(analyses[0].source, AnalysisSource::Forced);
}

#[test]
fn user_append_preserves_lazy_full_pos_candidate() {
    let full_data = LexiconData {
        predicates: vec![PredicateRecord {
            lemma: "달리다".to_owned(),
            pos: DataFinePos::Vv,
            alternation: DataAlternation::Regular,
            flags: BTreeSet::new(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        }],
        ..LexiconData::default()
    };
    let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
    let mut lexicons = Lexicons::embedded_with(Some(&binary), None).unwrap();
    let user = parse_user_lexicon_toml(
        "user.toml",
        concat!(
            "[[predicate]]\n",
            "lemma = \"달리다\"\n",
            "pos = \"verb\"\n",
            "alternation = \"DToL\"\n",
        ),
        lexicons.rules(),
    )
    .unwrap();
    lexicons.merge_user(&user);
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));

    let analyses = analyzer.analyze(&atom("달리다")).unwrap();

    assert_eq!(analyses.len(), 2);
    assert_eq!(analyses[0].source, AnalysisSource::FullPosLexicon);
    assert_eq!(analyses[1].source, AnalysisSource::UserLexicon);
    assert!(analyses.iter().any(|analysis| {
        analysis.source == AnalysisSource::FullPosLexicon
            && matches!(
                &analysis.morphology,
                Morphology::Predicate(predicate)
                    if predicate.alternation == LexicalAlternation::Regular
            )
    }));
    assert!(analyses.iter().any(|analysis| {
        analysis.source == AnalysisSource::UserLexicon
            && matches!(
                &analysis.morphology,
                Morphology::Predicate(predicate)
                    if predicate.alternation == LexicalAlternation::DToL
            )
    }));
}

#[test]
fn user_replace_removes_only_the_matching_morphology_category() {
    let mut lexicons = Lexicons::embedded().unwrap();
    let user = parse_user_lexicon_toml(
        "user.toml",
        concat!(
            "[[predicate]]\n",
            "lemma = \"걷다\"\n",
            "pos = \"verb\"\n",
            "alternation = \"Regular\"\n",
            "replace = true\n",
        ),
        lexicons.rules(),
    )
    .unwrap();
    lexicons.merge_user(&user);
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(lexicons));
    let analyses = analyzer.analyze(&atom("걷다")).unwrap();

    assert_eq!(analyses.len(), 1);
    assert_eq!(analyses[0].source, AnalysisSource::UserLexicon);
    assert!(matches!(
        &analyses[0].morphology,
        Morphology::Predicate(predicate)
            if predicate.alternation == LexicalAlternation::Regular
    ));
}

#[test]
fn productive_and_heuristic_fallbacks_follow_auto_priority() {
    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));

    let productive = analyzer.analyze(&atom("커스텀하다")).unwrap();
    assert_eq!(productive[0].source, AnalysisSource::ProductiveSuffix);
    assert!(matches!(
        &productive[0].morphology,
        Morphology::Predicate(predicate) if predicate.alternation == LexicalAlternation::Ha
    ));

    let unknown_da = analyzer.analyze(&atom("미등록다")).unwrap();
    assert_eq!(unknown_da.len(), 1);
    assert_eq!(unknown_da[0].coarse_pos, CoarsePos::Literal);

    let unknown_hangul = analyzer.analyze(&atom("미등록")).unwrap();
    assert_eq!(unknown_hangul.len(), 2);
    assert!(
        unknown_hangul
            .iter()
            .any(|analysis| analysis.coarse_pos == CoarsePos::Noun)
    );
    assert!(
        unknown_hangul
            .iter()
            .any(|analysis| analysis.coarse_pos == CoarsePos::Literal)
    );
}
