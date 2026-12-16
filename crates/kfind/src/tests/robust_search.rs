use super::*;
use crate::expert::{RecoveryRule, RecoverySearchStatus, RecoveryVerification, RobustMatch};

#[test]
fn two_jamo_edits_keep_attested_derivational_roots_before_the_same_suffix() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("적당", "XR"),
                component_entry("적합", "XR"),
                component_entry("적법", "XR"),
                component_entry("정중", "XR"),
                component_entry("정당", "XR"),
                component_expression_entry("한", "XSA+ETM", "하/XSA/*+ᆫ/ETM/*"),
                component_entry("하", "XSA"),
                component_entry("고", "EC"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..Default::default()
    };
    for policy in [RobustnessPolicy::Exploratory, RobustnessPolicy::HighRecall] {
        for (query, source, corrected) in [
            ("adj:적합하다", "적당한", "적합한"),
            ("adj:적합하다", "적법한", "적합한"),
            ("adj:적합하다", "적당한", "적합한"),
            ("adj:정당하다", "정중하고", "정당하고"),
        ] {
            let matcher = engine.compile_robust(query, &options, policy).unwrap();
            assert!(matcher.find_all(source).0.is_empty(), "{source}");
            let (hits, _) = matcher.find_all(corrected);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].matched.span, 0..corrected.len());
            assert!(hits[0].recovery.is_none());
        }
        let matcher = engine
            .compile_robust("adj:적합하다", &options, policy)
            .unwrap();
        let (hits, _) = matcher.find_all("적댑한");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].matched.span, 0.."적댑한".len());
        assert_eq!(
            hits[0].recovery.as_ref().unwrap().rule,
            RecoveryRule::ChangeTwoJamo
        );
    }
}

#[test]
fn canonical_recovery_keeps_both_encodings_of_predicate_branches() {
    let mut engine = test_engine();
    engine
        .load_component_resource(component_resource())
        .unwrap();
    engine
        .load_enriched_predicates(include_str!("../../../../data/enriched/predicates.tsv"))
        .unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, text, nfd) in [
        ("v:보다", "봣으나", "봣으나"),
        ("v:오다", "왓습니다", "왓습니다"),
        ("v:들다", "들엇다", "들엇다"),
        ("들다", "들엇다", "들엇다"),
        ("v:만들다", "만들엇다", "만들엇다"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        for input in [text, nfd] {
            let (hits, report) = matcher.find_all_with_report(input);
            assert_eq!(report.status, RecoverySearchStatus::Complete, "{query}");
            assert_eq!(hits.len(), 1, "{query}: {input}");
            assert_eq!(hits[0].matched.span, 0..input.len());
            assert!(hits[0].recovery.is_some());
        }
    }
}

#[test]
fn recovery_status_distinguishes_unsupported_and_incomplete_searches() {
    let mut engine = test_engine();
    engine
        .load_component_resource(component_resource())
        .unwrap();
    let options = CompileOptions::default();
    let matcher = engine
        .compile_robust("v:읽다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let (matches, report) = matcher.find_all_with_report("");
    assert!(matches.is_empty());
    assert_eq!(report.status, RecoverySearchStatus::Complete);

    let long_token = format!("읽{}", "가".repeat(90));
    let (_, report) = matcher.find_all_with_report(&long_token);
    assert!(report.diagnostics.window_rejections > 0);
    assert_eq!(report.status, RecoverySearchStatus::VerificationLimit);

    for options in [
        CompileOptions {
            boundary: BoundaryPolicy::Any,
            ..CompileOptions::default()
        },
        CompileOptions {
            expand: ExpandMode::Literal,
            ..CompileOptions::default()
        },
        CompileOptions {
            normalization: NormalizationMode::None,
            ..CompileOptions::default()
        },
    ] {
        let matcher = engine
            .compile_robust("읽다", &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (matches, report) = matcher.find_all_with_report("읽다.");
        assert_eq!(matches.len(), 1);
        assert!(matches[0].recovery.is_none());
        assert_eq!(report.status, RecoverySearchStatus::Unsupported);
    }

    let matcher = engine
        .compile_robust("v:읽다", &options, RobustnessPolicy::Off)
        .unwrap();
    let (_, report) = matcher.find_all_with_report(&long_token);
    assert_eq!(report.status, RecoverySearchStatus::Complete);

    let limited = CompileOptions {
        limits: kfind_query::PlanLimits {
            max_programs: 3,
            ..CompileOptions::default().limits
        },
        ..CompileOptions::default()
    };
    let matcher = engine
        .compile_robust("n:학교", &limited, RobustnessPolicy::Exploratory)
        .unwrap();
    let (matches, report) = matcher.find_all_with_report("학교");
    assert_eq!(matches.len(), 1);
    assert!(report.diagnostics.plan_limit_reached);
    assert_eq!(report.status, RecoverySearchStatus::VerificationLimit);
}

#[test]
fn recovers_at_a_separate_location_and_preserves_standard_provenance() {
    let mut engine = test_engine();
    engine
        .load_component_resource(component_resource())
        .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let text = "학교에서 만났다. 🙂 학 교에서 만났다.";
    let canonical = engine
        .compile_morphology("학교", &options)
        .unwrap()
        .find_all(text.as_bytes());

    let matcher = engine
        .compile_robust("학교", &options, RobustnessPolicy::Off)
        .unwrap();
    let (matches, diagnostics) = matcher.find_all(text);
    assert_eq!(matches.len(), canonical.len());
    assert_eq!(matches[0].matched, canonical[0]);
    assert!(matches[0].recovery.is_none());
    assert_eq!(diagnostics.anchor_hits, 0);

    let matcher = engine
        .compile_robust("학교", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let (matches, _) = matcher.find_all(text);
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].matched, canonical[0]);
    assert!(matches[0].recovery.is_none());
    let recovered = &matches[1];
    assert_eq!(&text[recovered.matched.span.clone()], "학 교에서");
    assert_eq!(&text[recovered.matched.atoms[0].core.clone()], "학 교");
    let evidence = recovered.recovery.as_ref().unwrap();
    assert_eq!(evidence.rule, RecoveryRule::RemoveInternalSpace);
    assert_eq!(&text[evidence.raw_edit.clone()], " ");
    assert_eq!(evidence.analysis_edit, "학".len().."학".len());
    assert_eq!(evidence.analysis_input, "학교에서");
}

#[test]
fn recovers_missing_space_before_causal_boni_and_keeps_a_compound_verb() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[component_entry("내다보", "VV")],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Verb),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let matcher = engine
        .compile_robust("읽다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for (text, predicate, canonical) in [
        ("🙂 읽다보니 알게 됐다.", "읽다", "읽다 보니"),
        ("🙂 읽다가보니 알게 됐다.", "읽다가", "읽다가 보니"),
        ("🙂 읽다보니까 알게 됐다.", "읽다", "읽다 보니까"),
        ("🙂 읽다가보니까 알게 됐다.", "읽다가", "읽다가 보니까"),
        ("🙂 읽다보니까 알게 됐다.", "읽다", "읽다 보니까"),
        ("🙂 읽다보니 알게 됐다.", "읽다", "읽다 보니"),
    ] {
        let (matches, _) = matcher.find_all(text);
        let [found] = matches.as_slice() else {
            panic!("expected one connective recovery, got {matches:?}");
        };
        let end = "🙂 ".len() + predicate.len();
        assert_eq!(found.matched.span, "🙂 ".len()..end);
        let evidence = found.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::InsertWordSpace);
        assert_eq!(evidence.raw_edit, end..end);
        assert_eq!(evidence.analysis_input, canonical);
    }
    assert!(matcher.find_all("읽다보니글").0.is_empty());
    assert!(matcher.find_all("읽다보니까글").0.is_empty());

    for verb in ["걷다", "먹다"] {
        let matcher = engine
            .compile_robust(verb, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (found, _) = matcher.find_all(&format!("{verb}보니까 알게 됐다."));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].matched.span, 0..verb.len());
    }

    let matcher = engine
        .compile_robust("내다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    assert!(matcher.find_all("창밖을 내다보니 비가 왔다.").0.is_empty());
    assert!(
        matcher
            .find_all("창밖을 내다보니까 비가 왔다.")
            .0
            .is_empty()
    );
}

#[test]
fn preserves_doubled_consonant_repairs_without_crossing_unrelated_final_clusters() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (query, standard_index) in [("v:읽다", 0), ("adj:있다", 1)] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        for surfaces in [
            ["읽습니다", "있습니다", "잇습니다"],
            ["읽습니다", "있습니다", "잇습니다"],
        ] {
            let [first, second, third] = surfaces;
            let input = format!("🙂 {first}. {second}. {third}.");
            let (found, _) = matcher.find_all(&input);
            let hits: Vec<_> = found
                .iter()
                .map(|hit| {
                    (
                        &input[hit.matched.span.clone()],
                        hit.recovery.as_ref().map(|evidence| evidence.rule),
                    )
                })
                .collect();
            let mut expected = vec![(surfaces[standard_index], None)];
            if standard_index == 1 {
                expected.push((third, Some(RecoveryRule::ReplaceJamo)));
            }
            assert_eq!(hits, expected, "{query} in {input}");
        }
    }
}

#[test]
fn recovers_dubeolsik_edits_across_syllables_and_keeps_nominal_inflection() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let matcher = engine
        .compile_robust("n:안내소", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for (observed, expected_rule) in [
        ("아낸소", RecoveryRule::DubeolsikTransposeKeys),
        ("아내소", RecoveryRule::InsertJamo),
        ("안낸소", RecoveryRule::RemoveJamo),
        ("아낸소", RecoveryRule::DubeolsikTransposeKeys),
    ] {
        let text = format!("🙂 {observed}에서 만났습니다.");
        let (found, _) = matcher.find_all(&text);
        let [matched] = found.as_slice() else {
            panic!("{text}: {found:?}");
        };
        assert_eq!(
            &text[matched.matched.span.clone()],
            format!("{observed}에서")
        );
        assert_eq!(&text[matched.matched.atoms[0].core.clone()], observed);
        let evidence = matched.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, expected_rule);
        assert_eq!(evidence.analysis_input, "안내소에서");
        assert_eq!(evidence.edit_cost, 1);
    }
    assert!(matcher.find_all("다른 가게로 갔습니다.").0.is_empty());

    let matcher = engine
        .compile_robust("v:하다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let text = "이름을 나오게 하렴녀 이 줄을 추가한다.";
    let (found, _) = matcher.find_all(text);
    let [matched] = found.as_slice() else {
        panic!("{found:?}");
    };
    let evidence = matched.recovery.as_ref().unwrap();
    assert_eq!(&text[matched.matched.span.clone()], "하렴녀");
    assert_eq!(evidence.analysis_input, "하려면");
    assert_eq!(evidence.rule, RecoveryRule::DubeolsikTransposeKeys);
}

#[test]
fn recovers_a_trailing_compatibility_consonant_only_after_a_complete_token() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let matcher = engine
        .compile_robust("학교", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for (text, core) in [
        ("🙂 학교에서ㄱ 학교ㄱㄱ 학교ㄱ행", "학교"),
        ("🙂 학교에서ㄱ 학교ㄱㄱ 학교ㄱ행", "학교"),
    ] {
        let end = text.find("ㄱ ").unwrap() + 'ㄱ'.len_utf8();
        let span = "🙂 ".len()..end;
        let (matches, _) = matcher.find_all(text);
        assert_eq!(matches.len(), 1);
        let found = &matches[0];
        assert_eq!(found.matched.span, span);
        assert_eq!(found.matched.atoms[0].token, span);
        assert_eq!(&text[found.matched.atoms[0].core.clone()], core);
        let evidence = found.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::RemoveJamo);
        assert_eq!(&text[evidence.raw_edit.clone()], "ㄱ");
        assert_eq!(evidence.analysis_input, "학교에서");
    }
}

#[test]
fn repeated_jamo_delimit_inflected_predicates() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    for (query, surface, suffix) in [
        ("v:울다", "울었네요", "ㅠㅠ"),
        ("v:먹다", "먹었다", "ㅋㅋㅋ"),
        ("v:읽다", "읽어요", "ㅜㅜ"),
    ] {
        let matcher = engine
            .compile_robust(
                query,
                &CompileOptions::default(),
                RobustnessPolicy::Exploratory,
            )
            .unwrap();
        let text = format!("{surface}{suffix}최곱니다");
        let (matches, _) = matcher.find_all(&text);
        let [found] = matches.as_slice() else {
            panic!("{text}: {matches:?}")
        };
        assert_eq!(found.matched.span, 0..surface.len());
        assert_eq!(found.matched.atoms[0].token, 0..surface.len());
        assert_eq!(
            found.recovery.as_ref().unwrap().raw_edit,
            surface.len()..surface.len() + suffix.len()
        );
        for ending in ["ㅠ", "ㅜㅠ", "ㅋ가"] {
            assert!(matcher.find_all(&format!("{surface}{ending}")).0.is_empty());
        }
    }
}

#[test]
fn preserve_attested_verb_modifiers_before_coda_deletion() {
    let resource = encode_component_resource(
        COMPONENT_RESOURCE_SOURCE_DIGEST,
        &[
            component_entry("웃", "VV"),
            component_entry("붙", "VV"),
            component_entry("짓", "VV"),
            component_entry("는", "ETM"),
        ],
    )
    .unwrap();
    let engine = Engine::with_component_resource(resource).unwrap();
    for (query, text) in [("v:울다", "웃는"), ("v:불다", "붙는"), ("v:지다", "짓는")] {
        let matcher = engine
            .compile_robust(
                query,
                &CompileOptions::default(),
                RobustnessPolicy::Exploratory,
            )
            .unwrap();
        assert!(matcher.find_all(text).0.is_empty(), "{text}");
    }
    let matcher = engine
        .compile_robust(
            "v:울다",
            &CompileOptions::default(),
            RobustnessPolicy::Exploratory,
        )
        .unwrap();
    let (matches, _) = matcher.find_all("웃는 웇는 우는");
    assert_eq!(
        matches
            .iter()
            .map(|m| m.matched.span.clone())
            .collect::<Vec<_>>(),
        [7..13, 14..20]
    );
    assert!(matches[0].recovery.is_some());
    assert!(matches[1].recovery.is_none());
}

#[test]
fn recovers_missing_particle_coda_with_the_nominal_condition() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (query, noisy, observed_ending, corrected) in [
        ("학생", "학생으", "으", &["학생은", "학생을"][..]),
        ("학교", "학교르", "르", &["학교를"][..]),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (matches, _) = matcher.find_all(noisy);
        let recovered = matches
            .iter()
            .find(|hit| hit.matched.span == (0..noisy.len()) && hit.recovery.is_some())
            .unwrap();
        let evidence = recovered.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::InsertJamo);
        assert_eq!(&noisy[evidence.raw_edit.clone()], observed_ending);
        assert!(corrected.contains(&evidence.analysis_input.as_str()));

        let standard = corrected[0];
        let (matches, _) = matcher.find_all(standard);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].matched.span, 0..standard.len());
        assert!(matches[0].recovery.is_none());
    }
}

#[test]
fn repeated_repair_keeps_each_original_coordinate_map() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let matcher = engine
        .compile_robust("학교", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let tokens = ["학 교에서", "학 교에서", "학 교에서", "학 교에서"];
    let text = tokens.join(" 🙂 ");
    let (matches, _) = matcher.find_all(&text);
    assert_eq!(matches.len(), tokens.len());
    let mut offset = 0;
    for (found, token) in matches.iter().zip(tokens) {
        assert_eq!(found.matched.span, offset..offset + token.len());
        let recovery = found.recovery.as_ref().unwrap();
        let edit = offset + token.find(' ').unwrap();
        assert_eq!(recovery.raw_edit, edit..edit + 1);
        assert_eq!(recovery.analysis_input, "학교에서");
        offset += token.len() + " 🙂 ".len();
    }
}

#[test]
fn inserts_space_at_a_predicate_boundary_in_nfc_and_nfd() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[component_entry("뒤", "NNG"), component_entry("다", "MAG")],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Verb),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let matcher = engine
        .compile_robust("걷다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for (text, expected, prefix) in [("🙂 걸은뒤", "걸은", "🙂 "), ("🙂 걸은뒤", "걸은", "🙂 ")]
    {
        let (matches, _) = matcher.find_all(text);
        let recovered = matches
            .iter()
            .find(|item| &text[item.matched.span.clone()] == expected)
            .expect("the adnominal predicate must end at the recovered boundary");
        let evidence = recovered.recovery.as_ref().unwrap();
        let cut = prefix.len() + expected.len();
        assert_eq!(evidence.rule, RecoveryRule::InsertWordSpace);
        assert_eq!(evidence.raw_edit, cut..cut);
        assert_eq!(evidence.analysis_input, "걸은 뒤");
    }
    let (matches, _) = matcher.find_all("걸은다");
    assert!(
        matches.iter().all(|item| item.recovery.is_none()),
        "{matches:?}"
    );
}

#[test]
fn recovers_separate_adnominal_endings_only_with_a_complete_nominal_head() {
    let full_pos = encode_pos_lexicon(&collect_pos_entries(&LexiconData {
        nominals: [
            ("때", DataFinePos::Nng),
            ("지", DataFinePos::Nnb),
            ("것", DataFinePos::Nnb),
        ]
        .map(|(lemma, pos)| NominalRecord {
            lemma: lemma.to_owned(),
            pos,
            flags: Default::default(),
            overrides: Vec::new(),
        })
        .into(),
        modifiers: vec![ModifierRecord {
            lemma: "때".to_owned(),
            pos: DataFinePos::Mag,
            flags: Default::default(),
        }],
        ..LexiconData::default()
    }))
    .unwrap();
    let engine = Engine::with_full_pos_and_component(
        &full_pos,
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("않", "VX"),
                component_entry("먹", "VV"),
                component_entry("깊", "VA"),
                component_entry("읽", "VV"),
                component_entry("을", "ETM"),
                component_entry("을지", "EC"),
                component_entry("때", "NNG"),
                component_entry("지", "NNB"),
                component_entry("것", "NNB"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (query, left, right, core, recovered) in [
        ("때", "않을", "때", "때", true),
        ("때", "먹을", "때는", "때", false),
        ("때", "깊을", "때", "때", true),
        ("것", "읽을", "것을", "것", false),
        ("때", "않을", "때", "때", true),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let text = format!("🙂 {left}{right}.");
        let start = "🙂 ".len() + left.len();
        let (hits, report) = matcher.find_all_with_report(&text);
        assert_eq!(report.status, RecoverySearchStatus::Complete);
        let [hit] = hits.as_slice() else {
            panic!("{text}: {hits:?}");
        };
        assert_eq!(hit.matched.span, start..start + right.len());
        assert_eq!(hit.matched.atoms[0].core, start..start + core.len());
        if !recovered {
            let standard = engine.compile_morphology(query, &options).unwrap();
            assert_eq!(
                standard.find_all(text.as_bytes()).as_slice(),
                std::slice::from_ref(&hit.matched)
            );
            assert!(hit.recovery.is_none());
            continue;
        }
        let recovery = hit
            .recovery
            .as_ref()
            .unwrap_or_else(|| panic!("{text}: {hit:?}"));
        assert_eq!(recovery.raw_edit, start..start);
        assert_eq!(recovery.rule, RecoveryRule::InsertWordSpace);
    }
    for (query, text) in [("지", "먹을지"), ("때", "먹을때쯔"), ("때", "밥을때")] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (hits, _) = matcher.find_all(text);
        assert!(hits.is_empty(), "{text}: {hits:?}");
    }
}

#[test]
fn spacing_recovery_preserves_attested_compounds_with_particles() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("날", "VV+ETM"),
                component_entry("날씨", "NNG"),
                component_entry("소", "MM"),
                component_entry("소년", "NNG"),
                component_entry("두", "MM"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (query, raw, separate) in [("씨", "날씨는", "날 씨는"), ("년", "소년은", "소 년은")]
    {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (matches, diagnostics) = matcher.find_all(raw);
        assert!(matches.is_empty(), "{query}: {matches:?}");
        assert_eq!(diagnostics.competing_surface_windows, 1, "{query}");
        let (matches, _) = matcher.find_all(separate);
        assert_eq!(matches.len(), 1, "{query}: {matches:?}");
        assert!(matches[0].recovery.is_none());
    }
    let (matches, _) = engine
        .compile_robust("번", &options, RobustnessPolicy::Exploratory)
        .unwrap()
        .find_all("두번");
    assert_eq!(
        matches[0].recovery.as_ref().unwrap().rule,
        RecoveryRule::InsertWordSpace
    );
}

#[test]
fn generic_recovery_keeps_the_observed_ending_and_lexical_competitor() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("수", "NNB"),
                component_entry("갈", "VV+ETM"),
                component_entry("구이", "NNG"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    for (query, pos, text) in [
        ("있다", CoarsePos::Verb, "갈 수 있는 길이다."),
        ("구", CoarsePos::Noun, "구이를 차려 놓았다."),
    ] {
        let options = CompileOptions::resolve(CompileOptionOverrides {
            pos: Some(pos),
            ..CompileOptionOverrides::default()
        })
        .unwrap();
        let off = engine
            .compile_morphology(query, &options)
            .unwrap()
            .find_all(text.as_bytes());
        let (matches, _) = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap()
            .find_all(text);
        assert!(
            matches.iter().all(|found| found.recovery.is_none()),
            "{query}: {matches:?}"
        );
        assert_eq!(
            matches
                .into_iter()
                .map(|found| found.matched)
                .collect::<Vec<_>>(),
            off
        );
    }
}

#[test]
fn robust_recovery_preserves_attested_nominals_with_a_copula() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("라인", "NNG"),
                component_entry("외국인", "NNG"),
                component_entry("직원", "NNG"),
                component_entry("등산", "NNG"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (query, nominal, suffix, recovery_rule) in [
        ("라인", "라인", "인", None),
        (
            "라인",
            "\u{1105}\u{1161}\u{110b}\u{1175}\u{11ab}",
            "\u{110b}\u{1175}\u{11ab}",
            None,
        ),
        ("외국인", "외국인", "인", None),
        ("직원", "직원", "인", None),
        (
            "등산",
            "등산",
            "산",
            Some(RecoveryRule::CollapseRepeatedSyllable),
        ),
        (
            "등산",
            "\u{1103}\u{1173}\u{11bc}\u{1109}\u{1161}\u{11ab}",
            "\u{1109}\u{1161}\u{11ab}",
            Some(RecoveryRule::CollapseRepeatedSyllable),
        ),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let input = format!("기본 {nominal}{suffix} 자료다.");
        let offset = "기본 ".len();
        let nominal_end = offset + nominal.len();
        let (matches, _) = matcher.find_all(&input);
        let mut expected = vec![(offset..nominal_end, None)];
        if let Some(rule) = recovery_rule {
            expected.push((offset..nominal_end + suffix.len(), Some(rule)));
        }
        assert_eq!(
            matches
                .iter()
                .map(|entry| (
                    entry.matched.span.clone(),
                    entry.recovery.as_ref().map(|evidence| evidence.rule)
                ))
                .collect::<Vec<_>>(),
            expected,
            "{input}"
        );
    }
}

#[test]
fn particle_key_recovery_preserves_short_standard_and_full_repaired_ranges() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("안내소", "NNG"),
                component_entry("과학자", "NNG"),
                component_entry("학교", "NNG"),
                component_entry("얼마", "NP"),
                component_entry("누구", "NP"),
                component_entry("에", "JKB"),
                component_entry("에게", "JKB"),
                component_entry("에서", "JKB"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, stem, suffix, corrected, short_standard) in [
        ("n:안내소", "안내소에", "거", "안내소에서", true),
        ("n:과학자", "과학자에", "께", "과학자에게", false),
        ("n:안내소", "안내소에", "셔", "안내소에서", true),
        ("n:안내소", "안내소에", "거", "안내소에서", true),
        ("n:과학자", "과학자", "데게", "과학자에게", true),
    ] {
        let text = format!("🙂 {stem}{suffix} 봤다.");
        let start = "🙂 ".len();
        let stem_end = start + stem.len();
        let token_end = stem_end + suffix.len();
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (matches, _) = matcher.find_all(&text);
        let canonical = engine
            .compile_morphology(query, &options)
            .unwrap()
            .find_all(text.as_bytes());
        assert_eq!(
            matches
                .iter()
                .filter(|hit| hit.recovery.is_none())
                .map(|hit| &hit.matched)
                .collect::<Vec<_>>(),
            canonical.iter().collect::<Vec<_>>(),
            "{text:?}"
        );
        assert_eq!(
            canonical
                .iter()
                .map(|matched| matched.span.clone())
                .collect::<Vec<_>>(),
            short_standard
                .then_some(start..stem_end)
                .into_iter()
                .collect::<Vec<_>>(),
            "{text:?}"
        );
        let repairs = matches
            .iter()
            .filter(|hit| hit.recovery.is_some())
            .collect::<Vec<_>>();
        let [repaired] = repairs.as_slice() else {
            panic!("expected one repaired range for {text:?}: {matches:?}");
        };
        assert_eq!(repaired.matched.span, start..token_end);
        let repair = repaired.recovery.as_ref().unwrap();
        assert_eq!(repair.analysis_input, corrected);
        assert_eq!(repair.raw_edit, stem_end..token_end);
        assert_eq!(repair.rule, RecoveryRule::DubeolsikSubstituteKey);
    }

    let matcher = engine
        .compile_robust("n:학교", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let (matches, _) = matcher.find_all("학교고 도서관이다.");
    let [standard] = matches.as_slice() else {
        panic!("an omitted copula should not be repaired as a particle: {matches:?}");
    };
    assert_eq!(standard.matched.span, 0.."학교".len());
    assert!(standard.recovery.is_none());

    for (query, text) in [
        ("n:얼말", "달의 지름은 얼말까?"),
        ("n:누굴", "현장에 온 사람이 누굴까?"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (matches, _) = matcher.find_all(text);
        assert!(
            matches.iter().all(|hit| hit.recovery.is_none()),
            "{text}: {matches:?}"
        );
    }
}

#[test]
fn repairs_correlated_coda_and_particle_without_changing_source_boundaries() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("쇼핑백", "NNG"),
                component_entry("도서관", "NNG"),
                component_entry("노트북", "NNG"),
                component_entry("자전거", "NNG"),
                component_entry("사진", "NNG"),
                component_entry("사지", "NNG"),
                component_entry("는", "JX"),
                component_entry("은", "JX"),
                component_entry("을", "JKO"),
                component_entry("를", "JKO"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, prefix, last, particle, expected) in [
        ("n:쇼핑백", "쇼핑", "배", "를", "쇼핑백을"),
        ("n:쇼핑백", "쇼핑", "배", "를", "쇼핑백을"),
        ("n:노트북", "노트", "부", "는", "노트북은"),
        ("n:자전거", "자전", "건", "은", "자전거는"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let input = format!("🙂 {prefix}{last}{particle}.");
        let start = "🙂 ".len();
        let core_end = start + prefix.len() + last.len();
        let end = input.len() - 1;
        let (matches, _) = matcher.find_all(&input);
        for local_standard in [true, false] {
            let ablation = kfind_matcher::robust::RecoveryAblation {
                attested_source: true,
                local_standard,
            };
            assert_eq!(matcher.find_all_ablation(&input, ablation).0, matches);
        }
        let [hit] = matches.as_slice() else {
            panic!("expected one corrected token for {input:?}: {matches:?}");
        };
        assert_eq!(hit.matched.span, start..end);
        assert_eq!(hit.matched.atoms[0].core, start..core_end);
        let evidence = hit.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::ChangeTwoJamo);
        assert_eq!(evidence.analysis_input, expected);
        assert_eq!(evidence.raw_edit.start, start + prefix.len());
        assert_eq!(evidence.raw_edit.end, end);
    }
    for (query, input) in [("n:사진", "사지는"), ("n:도서관", "도서과가")] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        assert!(matcher.find_all(input).0.is_empty(), "{input}");
    }
}

#[test]
fn repeated_ending_keys_keep_the_predicate_and_original_coordinates() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (query, raw, decomposed, canonical) in [
        ("v:먹다", "먹음으면", "먹음으면", "먹으면"),
        ("v:읽다", "읽음으면", "읽음으면", "읽으면"),
        ("adj:작다", "작음으면", "작음으면", "작으면"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        for (observed, raw_edit) in [(raw, "음"), (decomposed, "음")] {
            let text = format!("🙂 {observed}.");
            let (matches, _) = matcher.find_all(&text);
            let found = matches
                .iter()
                .find(|matched| {
                    matched.recovery.as_ref().is_some_and(|evidence| {
                        evidence.rule == RecoveryRule::DubeolsikRepeatedEndingKeys
                    })
                })
                .unwrap_or_else(|| panic!("{query} {text}: {matches:?}"));
            let evidence = found.recovery.as_ref().unwrap();
            assert_eq!(&text[found.matched.span.clone()], observed);
            assert_eq!(&text[evidence.raw_edit.clone()], raw_edit);
            assert_eq!(evidence.analysis_input, canonical);
        }
        let (matches, _) = matcher.find_all(canonical);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].recovery.is_none());
    }
}

#[test]
fn recovers_a_regional_polite_ending_on_a_verified_predicate() {
    let mut engine = test_engine();
    engine
        .load_component_resource(component_resource())
        .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Verb),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (lemma, raw, corrected, ending) in [
        ("자라다", "자라지유", "자라지요", "유"),
        ("가다", "갔대유", "갔대요", "유"),
        ("쓰다", "써유", "써요", "유"),
    ] {
        let matcher = engine
            .compile_robust(lemma, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let input = format!("🙂 {raw}.");
        let (matches, _) = matcher.find_all(&input);
        let [found] = matches.as_slice() else {
            panic!("expected one regional ending recovery for {raw}, got {matches:?}");
        };
        assert_eq!(&input[found.matched.span.clone()], raw);
        let evidence = found.recovery.as_ref().expect("regional ending recovery");
        assert_eq!(evidence.rule, RecoveryRule::RegionalPoliteEnding);
        assert_eq!(evidence.analysis_input, corrected);
        assert_eq!(&input[evidence.raw_edit.clone()], ending);
        assert!(found.matched.atoms[0].core.end <= evidence.raw_edit.start);
    }

    let matcher = engine
        .compile_robust("읽다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let text = "책을 읽어요. 밖에 나갔대유. 병에는 식용유가 들었다.";
    let (matches, _) = matcher.find_all(text);
    let [found] = matches.as_slice() else {
        panic!("expected a single standard match");
    };
    assert_eq!(&text[found.matched.span.clone()], "읽어요");
    assert!(found.recovery.is_none());
}

#[test]
fn collapses_an_adjacent_repeated_particle_and_projects_the_whole_token() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("이것", "NP"),
                component_entry("외국인", "NNG"),
                component_entry("집", "NNG"),
                component_entry("수은", "NNG"),
                component_entry("의사", "NNG"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    for (pos, lemma, surface, core, reduced, duplicated) in [
        (
            CoarsePos::Pronoun,
            "이것",
            "이것은은",
            "이것",
            "이것은",
            "은은",
        ),
        (
            CoarsePos::Pronoun,
            "이것",
            "이것은은",
            "이것",
            "이것은",
            "은은",
        ),
        (
            CoarsePos::Noun,
            "외국인",
            "외국인은은",
            "외국인",
            "외국인은",
            "은은",
        ),
        (
            CoarsePos::Noun,
            "집",
            "집에서도도",
            "집",
            "집에서도",
            "도도",
        ),
        (CoarsePos::Noun, "집", "집에에는", "집", "집에는", "에에"),
    ] {
        let options = CompileOptions::resolve(CompileOptionOverrides {
            pos: Some(pos),
            normalization: Some(NormalizationMode::Canonical),
            ..CompileOptionOverrides::default()
        })
        .unwrap();
        let matcher = engine
            .compile_robust(lemma, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let input = format!("🙂 {surface}.");
        let start = "🙂 ".len();
        let (matches, _) = matcher.find_all(&input);
        let [found] = matches.as_slice() else {
            panic!("expected one particle recovery for {surface}, got {matches:?}");
        };
        assert_eq!(found.matched.span, start..start + surface.len());
        assert_eq!(&input[found.matched.atoms[0].core.clone()], core);
        let evidence = found.recovery.as_ref().expect("particle repetition");
        assert_eq!(evidence.rule, RecoveryRule::CollapseRepeatedSyllable);
        assert_eq!(evidence.analysis_input, reduced);
        assert_eq!(&input[evidence.raw_edit.clone()], duplicated);
    }

    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (lemma, input) in [
        ("수은", "수은은 다르다."),
        ("의사", "의사에서서 난 소리다."),
    ] {
        let standard = engine.compile_morphology(lemma, &options).unwrap();
        let exploratory = engine
            .compile_robust(lemma, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (matches, _) = exploratory.find_all(input);
        assert!(matches.iter().all(|found| found.recovery.is_none()));
        assert_eq!(
            matches
                .into_iter()
                .map(|found| found.matched)
                .collect::<Vec<_>>(),
            standard.find_all(input.as_bytes()),
        );
    }
}

#[test]
fn exact_variants_report_the_full_raw_edit() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    for (query, pos, raw, canonical, rule) in [
        (
            "아니다",
            CoarsePos::Adjective,
            "아니다면",
            "아니라면",
            RecoveryRule::NegativeCopulaConditional,
        ),
        (
            "막다",
            CoarsePos::Verb,
            "막어",
            "막아",
            RecoveryRule::PredicateEndingHarmony,
        ),
        (
            "먹다",
            CoarsePos::Verb,
            "먹아서",
            "먹어서",
            RecoveryRule::PredicateEndingHarmony,
        ),
        (
            "놓다",
            CoarsePos::Verb,
            "놓었어",
            "놓았어",
            RecoveryRule::PredicateEndingHarmony,
        ),
        (
            "학교",
            CoarsePos::Noun,
            "학학교",
            "학교",
            RecoveryRule::CollapseRepeatedSyllable,
        ),
        (
            "학교",
            CoarsePos::Noun,
            "학~교",
            "학교",
            RecoveryRule::RemoveIntrusivePunctuation,
        ),
        (
            "두루미",
            CoarsePos::Noun,
            "두미루",
            "두루미",
            RecoveryRule::TransposeAdjacentSyllables,
        ),
        (
            "경험",
            CoarsePos::Noun,
            "경혐이",
            "경험이",
            RecoveryRule::ReplaceJamo,
        ),
        (
            "눈송이",
            CoarsePos::Noun,
            "눈소이에",
            "눈송이에",
            RecoveryRule::InsertJamo,
        ),
        (
            "되다",
            CoarsePos::Verb,
            "됄",
            "될",
            RecoveryRule::OeAdnominalVowelConfusion,
        ),
        (
            "되다",
            CoarsePos::Verb,
            "됬습니다",
            "됐습니다",
            RecoveryRule::ReplaceJamo,
        ),
        (
            "학교",
            CoarsePos::Noun,
            "학교은",
            "학교는",
            RecoveryRule::RepairParticleAllomorph,
        ),
        (
            "뵈다",
            CoarsePos::Verb,
            "봴",
            "뵐",
            RecoveryRule::OeAdnominalVowelConfusion,
        ),
        (
            "뵈다",
            CoarsePos::Verb,
            "뵜다",
            "뵀다",
            RecoveryRule::ReplaceJamo,
        ),
        (
            "진짜",
            CoarsePos::Adverb,
            "지이인짜",
            "진짜",
            RecoveryRule::CollapseLengthenedVowel,
        ),
    ] {
        let options = CompileOptions::resolve(CompileOptionOverrides {
            pos: Some(pos),
            ..CompileOptionOverrides::default()
        })
        .unwrap();
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (raw_matches, _) = matcher.find_all(raw);
        let recovered = raw_matches
            .iter()
            .find(|item| item.matched.span == (0..raw.len()))
            .unwrap_or_else(|| panic!("{raw}: {raw_matches:?}"));
        let evidence = recovered.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, rule);
        assert_eq!(evidence.analysis_input, canonical);
        if rule == RecoveryRule::NegativeCopulaConditional {
            assert!(
                evidence
                    .supporting_rules
                    .contains(&RecoveryRule::ReplaceJamo)
            );
        }
        let (canon_matches, _) = matcher.find_all(canonical);
        assert_eq!(canon_matches[0].matched.span, 0..canonical.len());
        assert!(canon_matches[0].recovery.is_none());
    }
}

#[test]
fn wi_past_recovery_projects_the_stem_and_checks_the_whole_token() {
    let engine = test_engine();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, raw, core, canonical) in [
        ("v:바뀌다", "바꼈다", "바꼈", "바뀌었다"),
        ("v:사귀다", "사겼다", "사겼", "사귀었다"),
        ("v:뛰다", "뗬습니다", "뗬", "뛰었습니다"),
        ("v:바뀌다", "바꼈다", "바꼈", "바뀌었다"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (standard, _) = matcher.find_all(canonical);
        assert!(
            standard
                .iter()
                .any(|hit| hit.matched.span == (0..canonical.len()) && hit.recovery.is_none()),
            "{canonical}"
        );
        let (hits, _) = matcher.find_all(raw);
        let [hit] = hits.as_slice() else {
            panic!("{raw}: {hits:?}")
        };
        assert_eq!(hit.matched.span, 0..raw.len());
        assert_eq!(hit.matched.atoms[0].core, 0..core.len());
        assert_eq!(
            hit.recovery.as_ref().unwrap().rule,
            RecoveryRule::WiPastContraction
        );
        assert_eq!(hit.recovery.as_ref().unwrap().analysis_input, canonical);
        assert!(matcher.find_all(&format!("{core}칩")).0.is_empty());
    }
}

#[test]
fn wi_past_competition_needs_the_same_predicate_and_connective() {
    // Model two independent dictionary paths: a past verb and either a
    // different POS or an isolated final ending with the same surface.
    for other in [
        component_expression_entry("져", "VA+EC", "지/VA/*+어/EC/*"),
        component_expression_entry("져", "VV+EF", "지/VV/*+어/EF/*"),
    ] {
        let mut engine = test_engine();
        engine
            .load_component_resource(
                encode_component_resource(
                    COMPONENT_RESOURCE_SOURCE_DIGEST,
                    &[
                        component_expression_entry("졌", "VV+EP", "지/VV/*+었/EP/*"),
                        other,
                        component_entry("다", "EF"),
                    ],
                )
                .unwrap(),
            )
            .unwrap();
        let matcher = engine
            .compile_robust(
                "v:쥐다",
                &CompileOptions::default(),
                RobustnessPolicy::Exploratory,
            )
            .unwrap();
        let (hits, _) = matcher.find_all("졌다");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].matched.span, 0.."졌다".len());
        assert_eq!(hits[0].recovery.as_ref().unwrap().analysis_input, "쥐었다");
    }
}

#[test]
fn wi_past_recovery_preserves_attested_source_inflections() {
    let mut engine = test_engine();
    engine
        .load_component_resource(
            encode_component_resource(
                COMPONENT_RESOURCE_SOURCE_DIGEST,
                &[
                    component_expression_entry("졌", "VV+EP", "지/VV/*+었/EP/*"),
                    component_expression_entry("져", "VV+EC", "지/VV/*+어/EC/*"),
                    component_expression_entry("바꼈", "VV+EP", "바끼/VV/*+었/EP/*"),
                    component_entry("다", "EF"),
                ],
            )
            .unwrap(),
        )
        .unwrap();
    let matcher = engine
        .compile_robust(
            "v:쥐다",
            &CompileOptions::default(),
            RobustnessPolicy::Exploratory,
        )
        .unwrap();
    assert!(matcher.find_all("졌다").0.is_empty());
    let matcher = engine
        .compile_robust(
            "v:바뀌다",
            &CompileOptions::default(),
            RobustnessPolicy::Exploratory,
        )
        .unwrap();
    let (hits, _) = matcher.find_all("바꼈다");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].matched.span, 0.."바꼈다".len());
}

#[test]
fn oe_past_recovery_requires_the_contraction_and_a_valid_ending() {
    let engine = test_engine();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matcher = engine
        .compile_robust("v:되다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for source in [
        "됬습니다",
        "\u{1103}\u{116c}\u{11bb}\u{1109}\u{1173}\u{11b8}\u{1102}\u{1175}\u{1103}\u{1161}",
    ] {
        let (hits, _) = matcher.find_all(source);
        let [hit] = hits.as_slice() else {
            panic!("expected one complete recovery in {source:?}, got {hits:?}");
        };
        assert_eq!(hit.matched.span, 0..source.len());
        assert_eq!(hit.recovery.as_ref().unwrap().analysis_input, "됐습니다");
    }
    for source in ["되었다", "됐습니다"] {
        let (hits, _) = matcher.find_all(source);
        assert!(
            hits.iter()
                .any(|hit| { hit.matched.span == (0..source.len()) && hit.recovery.is_none() }),
            "{source:?}"
        );
    }
    for source in ["됬칩", "됐칩"] {
        let (hits, _) = matcher.find_all(source);
        assert!(hits.is_empty(), "{source:?}: {hits:?}");
    }
}

#[test]
fn recovers_the_edited_nominal_before_an_intact_copula() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("포맷", "NNG"),
                component_entry("포맷", "MM"),
                component_entry("때문", "NNB"),
                component_entry("대문", "NNG"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        normalization: Some(NormalizationMode::Canonical),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let matcher = engine
        .compile_robust("포맷", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for (text, nominal, typo) in [
        ("🙂 포멧이라고 부른다.", "포멧", "멧"),
        ("🙂 포멧이라고 부른다.", "포멧", "멧"),
    ] {
        let (matches, _) = matcher.find_all(text);
        let [found] = matches.as_slice() else {
            panic!("expected one nominal recovery, got {matches:?}");
        };
        assert_eq!(found.matched.span, "🙂 ".len().."🙂 ".len() + nominal.len());
        let evidence = found.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::ReplaceJamo);
        assert_eq!(&text[evidence.raw_edit.clone()], typo);
        assert_eq!(evidence.analysis_input, "포맷이라고");
    }
    assert!(matcher.find_all("포멧이라고부").0.is_empty());

    let matcher = engine
        .compile_robust("때문", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    assert!(matcher.find_all("온전한 대문이에요.").0.is_empty());
}

#[test]
fn recovers_two_jamo_in_one_syllable_with_an_exact_remaining_anchor() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("콘서트", "NNG"),
                component_entry("박물관", "NNG"),
                component_entry("아버지", "NNG"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    for (query, typo, other) in [
        ("콘서트", "고서트", "거서트"),
        ("박물관", "파물관", "퍼물관"),
        ("아버지", "아파지", "압뿌지"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let text = format!("{typo}이어서");
        let (matches, _) = matcher.find_all(&text);
        let [found] = matches.as_slice() else {
            panic!("expected one nominal recovery, got {matches:?}");
        };
        assert_eq!(found.matched.span, 0..typo.len());
        let evidence = found.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::ChangeTwoJamo);
        assert_eq!(evidence.edit_cost, 2);
        assert!(matcher.find_all(&format!("{other}이어서")).0.is_empty());
    }
}

#[test]
fn short_jamo_recovery_checks_original_words_and_keeps_the_particle_span() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[component_entry("별", "NNG"), component_entry("불", "NNG")],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matcher = engine
        .compile_robust("n:별", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for (word, typo) in [("볠은", "볠"), ("볠은", "볠")] {
        let input = format!("🙂 {word} 보인다.");
        let (matches, _) = matcher.find_all(&input);
        let [hit] = matches.as_slice() else {
            panic!("expected one recovery for {input:?}, got {matches:?}");
        };
        assert_eq!(&input[hit.matched.span.clone()], word);
        let evidence = hit.recovery.as_ref().unwrap();
        assert_eq!(&input[evidence.raw_edit.clone()], typo);
        assert_eq!(evidence.analysis_input, "별은");
    }
    assert!(matcher.find_all("불은 뜨겁다.").0.is_empty());
}

#[test]
fn attested_negative_construction_competes_with_a_repaired_predicate() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[
                component_entry("포기", "NNG"),
                component_entry("표기", "NNG"),
                component_entry("하", "XSV"),
                component_entry("지", "EC"),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let matcher = engine
        .compile_robust(
            "v:포기하다",
            &CompileOptions::default(),
            RobustnessPolicy::Exploratory,
        )
        .unwrap();
    assert!(
        matcher
            .find_all("이름을 표기하지 말아 주세요.")
            .0
            .is_empty()
    );
    let source = "실패해도 포키하지 않겠다.";
    let (hits, _) = matcher.find_all(source);
    assert_eq!(
        hits.iter()
            .map(|hit| &source[hit.matched.span.clone()])
            .collect::<Vec<_>>(),
        ["포키하지"],
    );
}

#[test]
fn compound_surface_edits_are_verified_as_complete_words() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[component_entry("치즈덮밥", "NNG")],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matcher = engine
        .compile_robust("n:치즈덮밥", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    for (token, other) in [("치스덥밥을", "치즈밥은"), ("치스덥밥을", "치즈밥은")]
    {
        // The second dish is a valid compound absent from this component resource.
        let input = format!("{token} 먹고 {other} 남겼다.");
        let (matches, _) = matcher.find_all(&input);
        let [hit] = matches.as_slice() else {
            panic!("expected one recovery for {input:?}, got {matches:?}");
        };
        assert_eq!(&input[hit.matched.span.clone()], token);
        let evidence = hit.recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::ChangeTwoJamo);
        assert_eq!(evidence.analysis_input, "치즈덮밥을");
        assert!(matcher.find_all(&format!("준{token} 먹었다.")).0.is_empty());
    }
}

#[test]
fn dictionary_nominals_keep_their_verified_particle_chain() {
    let engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[component_entry("구두", "NNG")],
        )
        .unwrap(),
    )
    .unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Noun),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let matcher = engine
        .compile_robust("구도", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let (matches, diagnostics) = matcher.find_all("구두를 샀다");
    assert!(matches.is_empty());
    assert_ne!(diagnostics.competing_surface_windows, 0);
}

#[test]
fn two_syllable_key_transpositions_preserve_whole_ranges_and_attested_competitors() {
    let data = encode_component_resource(
        COMPONENT_RESOURCE_SOURCE_DIGEST,
        &[component_entry("보국", "NNG")],
    )
    .unwrap();
    let engine = Engine::with_component_resource(data).unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, altered, original) in [
        ("n:한국", "학눅", "한국"),
        ("n:한국", "학눅", "한국"),
        ("n:검증", "겆믕", "검증"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let text = format!("🙂 {altered} 그리고 {original}");
        let (hits, _) = matcher.find_all(&text);
        assert_eq!(hits.len(), 2, "{text}");
        assert_eq!(&text[hits[0].matched.span.clone()], altered);
        assert_eq!(
            hits[0].recovery.as_ref().unwrap().rule,
            RecoveryRule::DubeolsikTransposeKeys
        );
        assert_eq!(&text[hits[1].matched.span.clone()], original);
        assert!(hits[1].recovery.is_none());
    }
    let matcher = engine
        .compile_robust("n:복구", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    assert!(matcher.find_all("보국 작업.").0.is_empty());
}

#[test]
fn recovers_extra_keys_and_repeated_blocks_in_predicate_endings() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    for (query, original, expected, rule) in [
        (
            "v:읽다",
            "읽었슯니다",
            "읽었습니다",
            RecoveryRule::DubeolsikExtraKey,
        ),
        (
            "v:읽다",
            "읽었습닏다",
            "읽었습니다",
            RecoveryRule::DubeolsikDuplicateKey,
        ),
        (
            "v:먹다",
            "먹었덨다",
            "먹었다",
            RecoveryRule::DubeolsikRepeatedEndingKeys,
        ),
        (
            "v:닫다",
            "닫았습니니다",
            "닫았습니다",
            RecoveryRule::DubeolsikRepeatedEndingKeys,
        ),
        (
            "v:닫다",
            "닫았습니니다",
            "닫았습니다",
            RecoveryRule::DubeolsikRepeatedEndingKeys,
        ),
    ] {
        let options = CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        };
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let text = format!("🙂 {original}. {expected}.");
        let (hits, _) = matcher.find_all(&text);
        assert_eq!(hits.len(), 2, "{text}");
        assert_eq!(&text[hits[0].matched.span.clone()], original);
        let evidence = hits[0].recovery.as_ref().unwrap();
        assert_eq!(evidence.analysis_input, expected);
        assert_eq!(evidence.rule, rule);
        assert_eq!(&text[hits[1].matched.span.clone()], expected);
        assert!(hits[1].recovery.is_none());
    }
}

#[cfg(feature = "contextual-evidence")]
#[test]
fn recovers_phonetic_predicate_spellings_and_projects_each_syllable() {
    let data = encode_component_resource(
        COMPONENT_RESOURCE_SOURCE_DIGEST,
        &[component_entry("조타", "NNG")],
    )
    .unwrap();
    let engine = Engine::with_component_resource(data).unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, core, ending, standard) in [
        ("adj:노랗다", "노라", "타는", "노랗다는"),
        ("adj:노랗다", "노라", "타는", "노랗다는"),
        ("v:놓다", "노", "코", "놓고"),
        ("adj:많다", "만", "코", "많고"),
        ("v:잃다", "일", "치", "잃지"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let altered = format!("{core}{ending}");
        let text = format!("🙂 {altered}. {standard}");
        let (hits, _) = matcher.find_all(&text);
        assert_eq!(hits.len(), 2, "{query}, {text}");
        assert_eq!(&text[hits[0].matched.span.clone()], altered);
        assert_eq!(&text[hits[0].matched.atoms[0].core.clone()], core);
        let evidence = hits[0].recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::AspiratedPredicateEnding);
        assert_eq!(evidence.analysis_input, standard);
        assert!(hits[1].recovery.is_none());
        let (precise, _) = matcher.find_all_precision(&text, None).unwrap();
        assert_eq!(precise.len(), 2, "{query}, {text}");
        assert_eq!(precise[0].matched.span, hits[0].matched.span);
    }
    let matcher = engine
        .compile_robust("adj:좋다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    assert!(matcher.find_all("조타 문제를 검토한다.").0.is_empty());
}

#[test]
fn repairs_overextended_bieup_alternation_at_the_formal_ending_boundary() {
    let mut engine = Engine::with_component_resource(
        encode_component_resource(
            COMPONENT_RESOURCE_SOURCE_DIGEST,
            &[component_entry("무거웁니다", "NNP")],
        )
        .unwrap(),
    )
    .unwrap();
    engine
        .load_enriched_predicates(
            "lemma\tpos\talternation\tflags\toverrides\tderivations\n어렵다\tVA\tBToWo\t\t\t\n",
        )
        .unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, core, ending, standard) in [
        ("adj:어렵다", "어려", "웁니다", "어렵습니다"),
        ("adj:어렵다", "어려", "웁니다", "어렵습니다"),
        ("adj:가볍다", "가벼", "웁니다", "가볍습니다"),
        ("adj:춥다", "추", "웁니다", "춥습니다"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let text = format!("🙂 {core}{ending}. {standard}");
        let start = "🙂 ".len();
        let end = start + core.len() + ending.len();
        let (hits, _) = matcher.find_all(&text);
        assert_eq!(hits.len(), 2, "{query}, {text}: {hits:?}");
        assert_eq!(hits[0].matched.span, start..end);
        assert_eq!(hits[0].matched.atoms[0].core, start..start + core.len());
        let evidence = hits[0].recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, RecoveryRule::IrregularBieupEnding);
        assert_eq!(evidence.edit_cost, 2);
        assert_eq!(evidence.analysis_input, standard);
        assert_eq!(hits[1].matched.span, end + 2..text.len());
        assert!(hits[1].recovery.is_none());
        #[cfg(feature = "contextual-evidence")]
        {
            let (precise, _) = matcher.find_all_precision(&text, None).unwrap();
            assert_eq!(precise.len(), 2);
            assert_eq!(precise[0].matched, hits[0].matched);
        }
    }
    for (query, text, core, corrected, rule) in [
        (
            "adj:가볍다",
            "가벼웁니까",
            "가벼웁",
            "가벼우니까",
            RecoveryRule::RemoveJamo,
        ),
        (
            "adj:쉽다",
            "쉬웁고",
            "쉬웁",
            "쉬운고",
            RecoveryRule::ReplaceJamo,
        ),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let (hits, _) = matcher.find_all(text);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].matched.span, 0..text.len());
        assert_eq!(hits[0].matched.atoms[0].core, 0..core.len());
        let evidence = hits[0].recovery.as_ref().unwrap();
        assert_eq!(evidence.rule, rule);
        assert_eq!(evidence.edit_cost, 1);
        assert_eq!(evidence.analysis_input, corrected);
    }
    for (query, text) in [
        ("adj:무겁다", "무거웁니다"),
        ("adj:쉽다", "쉬웁니따"),
        ("adj:좁다", "조웁니다"),
        ("adj:어렵다", "덜어려웁니다"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        assert!(matcher.find_all(text).0.is_empty(), "{query}, {text}");
    }
}

#[cfg(feature = "contextual-evidence")]
#[test]
fn syntax_precision_uses_recovered_input_with_real_neighbors() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions::resolve(CompileOptionOverrides {
        pos: Some(CoarsePos::Adjective),
        ..CompileOptionOverrides::default()
    })
    .unwrap();
    let text = "답이 아니라면 고친다. 🙂 답이 아니다면 고친다.";
    let matcher = engine
        .compile_robust("아니다", &options, RobustnessPolicy::Exploratory)
        .unwrap();
    let (items, diagnostics) = matcher.find_all_precision(text, None).unwrap();
    assert_eq!(items.len(), 2);
    assert!(items[0].recovery.is_none());
    let second = &items[1];
    assert_eq!(&text[second.matched.span.clone()], "아니다면");
    let evidence = second.recovery.as_ref().unwrap();
    assert_eq!(evidence.verification, RecoveryVerification::SyntaxPrecision);
    assert_eq!(evidence.analysis_input, "답이 아니라면 고친다");
    assert_eq!(&text[evidence.raw_window.clone()], "답이 아니다면 고친다");
    assert_eq!(&text[evidence.raw_edit.clone()], "다");
    assert_eq!(diagnostics.contextual_window_rejections, 0);
}

#[cfg(feature = "contextual-evidence")]
#[test]
fn precision_keeps_verified_recovery_when_the_context_exceeds_a_window_limit() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, typo, standard) in [
        ("adj:아니다", "아니다면", "아니라면"),
        ("v:닫다", "닫았습니니다", "닫았습니다"),
        ("v:닫다", "닫았습니니다", "닫았습니다"),
        ("n:안내소", "아낸소에서", "안내소에서"),
    ] {
        let matcher = engine
            .compile_robust(query, &options, RobustnessPolicy::Exploratory)
            .unwrap();
        let long_ascii = "x".repeat(70);
        let long_hangul = "한".repeat(100);
        for source in [
            format!("🙂 {long_ascii} {typo}. {standard}."),
            format!("🙂 {typo} {long_ascii}. {standard}."),
            format!("🙂 {long_hangul} {typo}. {standard}."),
            format!("🙂 {typo} {long_hangul}. {standard}."),
        ] {
            let (morphology, _) = matcher.find_all(&source);
            let (precision, report) = matcher
                .find_all_precision_with_report(&source, None)
                .unwrap();
            let ranges = |hits: &[RobustMatch]| {
                hits.iter()
                    .map(|hit| hit.matched.span.clone())
                    .collect::<Vec<_>>()
            };
            assert_eq!(ranges(&precision), ranges(&morphology), "{source}");
            let [recovered, canonical] = precision.as_slice() else {
                panic!("expected the recovered and standard spans: {source}");
            };
            assert_eq!(&source[recovered.matched.span.clone()], typo);
            assert_eq!(&source[canonical.matched.span.clone()], standard);
            let evidence = recovered.recovery.as_ref().unwrap();
            // Incomplete precision preserves the locally verified edit and its physical position.
            let local = morphology[0].recovery.as_ref().unwrap();
            assert_eq!(evidence.raw_edit, local.raw_edit);
            assert_eq!(evidence.analysis_input, local.analysis_input);
            assert!(evidence.contextual_incomplete);
            assert_eq!(evidence.verification, RecoveryVerification::Morphology);
            assert_eq!(report.status, RecoverySearchStatus::VerificationLimit);
            assert_eq!(report.diagnostics.contextual_window_rejections, 1);
        }
    }
}
