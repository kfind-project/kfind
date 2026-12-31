use std::sync::{Arc, OnceLock};

use grep_matcher::Matcher as _;
use kfind_data::{
    COMPONENT_RESOURCE_SOURCE_DIGEST, ComponentResource, DataAlternation, DataFinePos, LexiconData,
    MecabSourceMorphologyEntry, NominalRecord, PredicateRecord, collect_pos_entries,
    decode_component_resource, encode_component_resource, encode_pos_lexicon,
};
use kfind_matcher::MorphMatcher;
use kfind_morph::CoarsePos;
use kfind_query::{
    BoundaryPolicy, CompileOptions, ExpandMode, LexiconQueryAnalyzer, Lexicons, NormalizationMode,
    compile_query,
};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy)]
struct VcpBoundaryFixture {
    case_name: &'static str,
    text: &'static str,
    gold_vcp: bool,
}

const VCP_BOUNDARY_FIXTURES: [VcpBoundaryFixture; 7] = [
    VcpBoundaryFixture {
        case_name: "ud-korean-ksl/dev/KH-B100001-32-1-8",
        text: "매일 양복이 입고 너무 비싼 장소를 돌어간다.",
        gold_vcp: false,
    },
    VcpBoundaryFixture {
        case_name: "constructed/student+VCP-ETM",
        text: "학생일 가능성이 있다.",
        gold_vcp: true,
    },
    VcpBoundaryFixture {
        case_name: "constructed/book+VCP-ETM",
        text: "책일 가능성이 있다.",
        gold_vcp: true,
    },
    VcpBoundaryFixture {
        case_name: "ud-korean-ksl/dev/KH-B200000-2-3224",
        text: "고전소설인 책에서 생각보다 심한 사회 문제가 반영했다.",
        gold_vcp: true,
    },
    VcpBoundaryFixture {
        case_name: "ud-korean-ksl/dev/KH-C100007-2-5589",
        text: "근데, 가장 의미가 있은 날은 고등학교 출업한 날이다.",
        gold_vcp: true,
    },
    VcpBoundaryFixture {
        case_name: "ud-korean-ksl/dev/KH-B200085-42-2-12",
        text: "하지만, 보고 나니까 우정에 대한 영화인 것을 알게 됐다.",
        gold_vcp: true,
    },
    VcpBoundaryFixture {
        case_name: "ud-korean-ksl/dev/KH-B100002-32-1-3",
        text: "고향은 12월부터 3월까지 겨울입니다.",
        gold_vcp: true,
    },
];

#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
#[test]
fn advanced_source_prefix_can_discard_verified_negative_candidates() {
    use kfind_matcher::structured::{InputScope, RawPrefixProgress, SearchFeatures, SearchProgram};

    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    let options = CompileOptions::default();
    let plan = compile_query("n:사용자", &options, &analyzer).unwrap();
    let features =
        SearchFeatures::validate(options.boundary, options.normalization, true, true).unwrap();
    let program =
        SearchProgram::compile(Arc::new(plan), Some(component_resource()), features, None).unwrap();
    let padding = "x사용자문서 ".repeat(9_000);
    let raw = InputScope::Raw.for_extension("");
    let Some(RawPrefixProgress::Advance {
        discard,
        next_start,
        matched: false,
        ..
    }) = program.raw_prefix_progress(&padding, 0, raw, false, false)
    else {
        panic!("the fully verified negative prefix must advance");
    };
    assert!(discard > padding.len() / 2 && discard < next_start);
    let with_match = format!("사용자가 입력을 검증했다. {padding}");
    assert!(matches!(
        program.raw_prefix_progress(&with_match, 0, raw, false, false),
        Some(RawPrefixProgress::Advance { matched: true, .. }),
    ));
}

#[test]
#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
fn precise_phrase_checks_prefixes_before_ranking() {
    use kfind_matcher::structured::{InputScope, SearchFeatures, SearchProgram};
    use kfind_matcher::{SearchDiagnostics, SearchStatus};

    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    let options = CompileOptions::default();
    let raw = InputScope::Raw.for_extension("");
    let resource = component_resource_from_entries([
        component_entry("있", "VV"),
        component_entry("마감", "NNG"),
        component_entry("되", "XSV"),
        component_entry("었", "EP"),
        component_entry("다", "EF"),
    ]);
    let cases = [
        (
            "n:평가 v:마감되다",
            "보낸 평가는 마감된 평가 목록에서 확인 가능",
            "평가는 마감된",
        ),
        (
            "n:평가 v:마감되다",
            "평가가 마감된 이후에 확인한다.",
            "평가가 마감된",
        ),
        (
            "n:평가 v:마감되다",
            "평가가 있다. 평가가 마감되었다.",
            "평가가 마감되었다",
        ),
        (
            "n:평가 v:마감되다",
            "평가가 마감되었다. 접수가 마감되었다.",
            "평가가 마감되었다",
        ),
        (
            "(n:평가 | n:접수) v:마감되다",
            "평가가 있다. 접수가 마감되었다.",
            "접수가 마감되었다",
        ),
        (
            "n:평가 n:결과 v:있다",
            "평가가 있다. 평가 결과가 있다.",
            "평가 결과가 있다",
        ),
    ];
    for (query, text, expected) in cases {
        let plan = Arc::new(compile_query(query, &options, &analyzer).unwrap());
        for fuzzy in [false, true] {
            let features =
                SearchFeatures::validate(options.boundary, options.normalization, fuzzy, true)
                    .unwrap();
            let program = SearchProgram::compile(
                Arc::clone(&plan),
                Some(Arc::clone(&resource)),
                features,
                None,
            )
            .unwrap();
            let mut found = Vec::new();
            let result = program.visit_matches(text, raw, &SearchDiagnostics::default(), |hit| {
                found.push(hit.routed.matched.span);
                true
            });
            let start = text.find(expected).unwrap();
            assert_eq!(result, (true, SearchStatus::Complete), "{text}");
            assert_eq!(
                found,
                vec![start..start + expected.len()],
                "{text}, fuzzy={fuzzy}"
            );
        }
    }
}

#[test]
#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
fn advanced_policy_separates_literal_diagnostics_from_empty_analyses() {
    use kfind_matcher::structured::{SearchFeatures, SearchPolicyError};
    use kfind_query::QueryDiagnostic;

    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    for boundary in [
        BoundaryPolicy::Smart,
        BoundaryPolicy::Token,
        BoundaryPolicy::Any,
    ] {
        let opts = CompileOptions {
            boundary,
            ..Default::default()
        };
        for (query, literal_only) in [
            ("미등록다", true),
            ("lit:미등록다", true),
            ("\"미등록다\"", true),
            ("미등록다 | lit:걷다", true),
            ("미등록다 | v:걷다", false),
            ("v:걷다 미등록다", false),
            ("adj:그러다", false),
        ] {
            let plan = compile_query(query, &opts, &analyzer).unwrap();
            if query == "미등록다" {
                assert!(
                    plan.diagnostics
                        .iter()
                        .any(|d| matches!(d, QueryDiagnostic::UnregisteredDaLiteralOnly { .. }))
                );
            }
            if query == "adj:그러다" {
                assert_eq!(
                    plan.atoms[0].analyses.is_empty(),
                    boundary == BoundaryPolicy::Smart,
                    "{boundary:?}"
                );
            }
            for (fuzzy, precise) in [(false, false), (true, false), (false, true), (true, true)] {
                let policy = SearchFeatures::validate(boundary, opts.normalization, fuzzy, precise);
                if fuzzy && boundary == BoundaryPolicy::Any {
                    assert!(matches!(policy, Err(SearchPolicyError::FuzzyBroad)));
                    continue;
                }
                let result = policy.unwrap().validate_plan(&plan);
                if literal_only && (fuzzy || precise) {
                    assert!(
                        matches!(result, Err(SearchPolicyError::RequiresMorphology)),
                        "{query}"
                    );
                } else {
                    result.unwrap();
                }
            }
        }
    }
}

#[test]
#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
fn precise_raw_count_commits_candidates_with_settled_verification_limits() {
    use kfind_matcher::SearchStatus;
    use kfind_matcher::structured::{InputScope, RawPrefixProgress, SearchFeatures, SearchProgram};

    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    let options = CompileOptions::default();
    let raw = InputScope::Raw.for_extension("");
    let source = "사용자가 검증할 입력 ".repeat(2_500);
    for query in ["v:검증하다", "n:사용자 v:검증하다"] {
        let plan = Arc::new(compile_query(query, &options, &analyzer).unwrap());
        for fuzzy in [false, true] {
            let features =
                SearchFeatures::validate(options.boundary, options.normalization, fuzzy, true)
                    .unwrap();
            let program = SearchProgram::compile(
                Arc::clone(&plan),
                Some(component_resource()),
                features,
                None,
            )
            .unwrap();
            let Some(RawPrefixProgress::Advance {
                discard,
                next_start,
                matched,
                verification,
            }) = program.raw_prefix_progress(&source, 0, raw, false, false)
            else {
                panic!("the verification limit should allow input progress for {query}");
            };
            assert!(matched, "{query}");
            assert!(discard > source.len() / 2 && discard < next_start);
            assert_eq!(verification, SearchStatus::VerificationLimit);
            assert!(matches!(
                program.raw_prefix_progress(&source, 0, raw, false, true),
                Some(RawPrefixProgress::NeedsLaterBoundary)
            ));
        }
    }
}

#[test]
#[cfg(feature = "robust")]
fn fuzzy_count_commits_window_limits_for_rejected_anchors_in_identity_prefixes() {
    use kfind_matcher::SearchStatus;
    use kfind_matcher::structured::{InputScope, RawPrefixProgress, SearchFeatures, SearchProgram};

    let analyzer = LexiconQueryAnalyzer::new(Arc::new(Lexicons::embedded().unwrap()));
    let options = CompileOptions::default();
    let features =
        SearchFeatures::validate(options.boundary, options.normalization, true, false).unwrap();
    let plan = compile_query("adj:아니다", &options, &analyzer).unwrap();
    let program =
        SearchProgram::compile(Arc::new(plan), Some(component_resource()), features, None).unwrap();
    let unit = format!("아니다면{} ", "가".repeat(256));
    let source = unit.repeat(120);
    for scope in [InputScope::Raw, InputScope::Auto, InputScope::Text] {
        let Some(RawPrefixProgress::Advance {
            discard,
            next_start,
            matched: false,
            verification: SearchStatus::VerificationLimit,
        }) = program.raw_prefix_progress(&source, 0, scope.for_extension(""), false, false)
        else {
            panic!("a settled recovery window limit should allow input progress");
        };
        assert!(discard > source.len() / 2 && discard < next_start);
    }
}

#[test]
fn a_directive_does_not_complete_an_object_and_its_adnominal_modifier() {
    let matcher = compile_embedded_with_resource(
        "v:사다",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("사과", "NNG"),
            component_entry("를", "JKO"),
            component_entry("사", "VV"),
            component_entry("는", "ETM"),
            component_entry("사는", "VV+ETM"),
            component_entry("람", "EF"),
            component_entry("사람", "NNG"),
            component_entry("나", "NP"),
            component_entry("는", "JX"),
            component_entry("나는", "VV+ETM"),
            component_entry("사고", "VV+EC"),
        ]),
    );
    for (text, expected) in [
        ("사과를 사는 사람", vec![(10, 16)]),
        ("사과를 사는, 사람", vec![(10, 16), (18, 24)]),
        ("사과를 나는 사람?", vec![(17, 23)]),
        // The connective 사고 leaves both its own verb and the final directive available.
        ("사과를 사고 사람?", vec![(10, 16), (17, 23)]),
        ("사과를 사는\n사람", vec![(10, 16), (17, 23)]),
    ] {
        assert_eq!(
            matcher
                .find_all_with_meta(text.as_bytes())
                .iter()
                .map(|hit| (hit.span.start, hit.span.end))
                .collect::<Vec<_>>(),
            expected,
            "{text}"
        );
    }
}

#[test]
fn smart_verb_keeps_an_adnominal_at_a_supported_word_boundary() {
    let matcher = compile_embedded_with_resource(
        "v:울다",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("어려", "VA+EC"),
            component_entry("어려운", "VA+ETM"),
            component_entry("서", "VV"),
            component_entry("러", "EC"),
            component_entry("서러운", "VA+ETM"),
            component_entry("운", "VV+ETM"),
        ]),
    );
    let text = "어려운 일이 생겼다. 서러운 아이가 운 흔적이 남았다.";
    assert_eq!(
        matcher
            .find_all_with_meta(text.as_bytes())
            .iter()
            .map(|found| &text[found.span.clone()])
            .collect::<Vec<_>>(),
        ["운"],
    );
}

#[test]
fn structural_present_declarative_requires_an_untensed_verb() {
    let resource = component_resource_from_entries([
        component_entry("막", "VV"),
        component_entry("접", "VV"),
        component_entry("막았", "VV+EP"),
        component_entry("막겠", "VV+EP"),
        component_entry("접었", "VV+EP"),
        component_entry("접겠", "VV+EP"),
        component_entry("았", "EP"),
        component_entry("었", "EP"),
        component_entry("겠", "EP"),
        component_entry("는다", "EF"),
        component_entry("는다고", "EC"),
        component_entry("는다며", "EC"),
        component_entry("는데", "EC"),
        component_entry("는지", "EC"),
        component_entry("는가", "EF"),
    ]);
    let mut lexicons = Lexicons::embedded().expect("embedded lexicons must be valid");
    let full_data = LexiconData {
        predicates: ["막다", "접다"]
            .into_iter()
            .map(|lemma| PredicateRecord {
                lemma: lemma.to_owned(),
                pos: DataFinePos::Vv,
                alternation: DataAlternation::Regular,
                flags: Default::default(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(
            &encode_pos_lexicon(&collect_pos_entries(&full_data)).expect("valid test POS"),
        )
        .expect("test full-POS lexicon must load");
    let lexicons = Arc::new(lexicons);
    for (lemma, negative, positive) in [
        (
            "막다",
            ["막았는다", "막겠는다", "막았는다고"],
            ["막는다", "막았는데", "막았다고"],
        ),
        (
            "접다",
            ["접었는다", "접겠는다", "접겠는다며"],
            ["접는다", "접었는지", "접었는가"],
        ),
    ] {
        for query in [format!("v:{lemma}"), lemma.to_owned()] {
            let matcher = compile_with_lexicons_and_resource(
                &query,
                CompileOptions {
                    normalization: NormalizationMode::Canonical,
                    ..CompileOptions::default()
                },
                Arc::clone(&lexicons),
                Arc::clone(&resource),
            );
            for (surface, expected) in negative
                .into_iter()
                .map(|surface| (surface, false))
                .chain(positive.into_iter().map(|surface| (surface, true)))
            {
                let input = format!("먼저 ({surface}).");
                for (text, token) in [
                    (input.clone(), surface.to_owned()),
                    (input.nfd().collect(), surface.nfd().collect()),
                ] {
                    let start = text.find(&token).expect("expected source token");
                    let span = start..start + token.len();
                    let actual: Vec<_> = matcher
                        .find_all_with_meta(text.as_bytes())
                        .into_iter()
                        .map(|matched| matched.span)
                        .collect();
                    let expected: Vec<_> = expected.then_some(span).into_iter().collect();
                    assert_eq!(actual, expected, "{query}: {text}");
                }
            }
        }
    }
}

#[test]
fn nominal_components_keep_declared_boundaries_and_independent_matches() {
    let compound = |surface, expression| {
        let mut entry = component_expression_entry(surface, "NNG", expression);
        entry.analysis_type = "Compound".to_owned();
        entry.start_pos = "NNG".to_owned();
        entry.end_pos = "NNG".to_owned();
        entry
    };
    let resource = component_resource_from_entries([
        component_entry("중", "NNG"),
        component_entry("태", "NNG"),
        component_entry("국어", "NNG"),
        component_entry("중국", "NNG"),
        component_entry("태국", "NNG"),
        component_entry("표준", "NNG"),
        component_entry("어", "NNG"),
        component_entry("를", "JKO"),
        compound("중국어", "중국/NNG/*+어/NNG/*"),
        compound("태국어", "태국/NNG/*+어/NNG/*"),
        compound("표준국어", "표준/NNG/*+국어/NNG/*"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "n:국어",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    let input = "중국어를 배웠다. 태국어를 배웠다. 국어를 읽었다. 표준국어를 익혔다.";
    for (text, token) in [
        (input.to_owned(), "국어를".to_owned()),
        (input.nfd().collect(), "국어를".nfd().collect()),
    ] {
        let expected: Vec<_> = text
            .match_indices(&token)
            .skip(2)
            .map(|(start, surface)| start..start + surface.len())
            .collect();
        let actual: Vec<_> = matcher
            .find_all_with_meta(text.as_bytes())
            .into_iter()
            .map(|matched| matched.span)
            .collect();
        assert_eq!(actual, expected, "{text}");
    }
}

#[test]
fn an_additive_particle_parse_keeps_the_aligned_compound_prefix() {
    for root in ["만족", "선호"] {
        let mut compound = component_expression_entry(
            &format!("{root}도"),
            "NNG",
            &format!("{root}/NNG/*+도/NNG/*"),
        );
        compound.analysis_type = "Compound".to_owned();
        compound.start_pos = "NNG".to_owned();
        compound.end_pos = "NNG".to_owned();
        let resource = component_resource_from_entries([
            component_entry(root, "NNG"),
            compound,
            component_entry("도", "JX"),
            component_entry("도", "NNG"),
            component_entry("를", "JKO"),
            component_entry("는", "JX"),
            component_entry("입니다", "VCP+EF"),
        ]);
        let matcher = compile_embedded_with_resource(
            &format!("n:{root}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        for suffix in ["도를", "도는", "도입니다", "도"] {
            for (stem, tail) in [
                (root.to_owned(), suffix.to_owned()),
                (root.nfd().collect(), suffix.nfd().collect()),
                (root.to_owned(), suffix.nfd().collect()),
            ] {
                let text = format!("{stem}{tail}");
                let hits = matcher.find_all_with_meta(text.as_bytes());
                assert_eq!(hits.len(), 1, "{text}");
                assert_eq!(
                    hits[0].span,
                    0..if suffix == "도" {
                        text.len()
                    } else {
                        stem.len()
                    },
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn a_numeral_prefix_does_not_make_the_final_particle_a_dependent_noun() {
    for (first, second) in [("시", "원"), ("이", "사"), ("시", "공")] {
        let root = format!("{first}{second}");
        let resource = component_resource_from_entries([
            component_entry(&root, "NNG"),
            component_entry(first, "NR"),
            component_entry(second, "NR"),
            component_entry("합", "NNBC"),
            component_entry("합", "NNG"),
            component_entry("니", "JC"),
            component_entry("니", "NNG"),
            component_entry("다", "JX"),
            component_entry("다", "NNG"),
            component_entry("합니다", "XSV+EF"),
        ]);
        let matcher = compile_embedded_with_resource(
            "n:다",
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        let word = format!("{root}합니다");
        for text in [word.clone(), word.nfd().collect(), format!("{root}합니다")] {
            assert!(
                matcher.find_all_with_meta(text.as_bytes()).is_empty(),
                "{text}"
            );
        }
        let hits = matcher.find_all_with_meta("다".as_bytes());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].span, 0.."다".len());
    }
}

#[test]
fn separate_endings_after_a_connective_keep_the_compound_noun() {
    for (prefix, noun, first) in [("오간수", "다리", "다"), ("연결", "고리", "고")] {
        let resource = component_resource_from_entries([
            component_entry(prefix, "NNG"),
            component_entry(noun, "NNG"),
            component_entry(first, "XSV+EC"),
            component_entry("리", "EP"),
            component_entry("에", "JKB"),
            component_entry("는", "JX"),
            component_entry("에는", "ETM"),
            component_entry("는", "ETM"),
            component_entry("물", "NNG"),
        ]);
        let matcher = compile_embedded_with_resource(
            &format!("n:{noun}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        for tail in ["에는", "는", "에"] {
            let host = format!("{prefix}{noun}{tail}");
            for (word, start) in [
                (host.clone(), prefix.len()),
                (host.nfd().collect(), prefix.nfd().collect::<String>().len()),
                (
                    format!("{prefix}{}{tail}", noun.nfd().collect::<String>()),
                    prefix.len(),
                ),
            ] {
                let text = format!("{word} 물");
                let hits = matcher.find_all_with_meta(text.as_bytes());
                assert_eq!(hits.len(), 1, "{text}");
                assert_eq!(hits[0].span, start..word.len(), "{text}");
            }
        }
    }
}

#[test]
fn derived_base_before_adverb() {
    for (root, pos, expected) in [
        ("밀접", "NNG", true),
        ("완벽", "NNG", true),
        ("정확", "NNG", true),
        ("편안", "NNG", true),
        ("불필요", "NNG", true),
        ("유연", "NNG", true),
        ("이상", "NNG", true),
        ("산만", "NNG", false),
        ("늘씬", "XR", false),
    ] {
        let word = format!("{root}하게");
        let resource = component_resource_from_entries([
            component_entry(root, pos),
            component_entry("하", "JKV"),
            component_entry("게", "JKB"),
            component_entry("하", "XSA"),
            component_entry("게", "EC"),
            component_entry(&word, "MAG"),
        ]);
        let matcher = compile_embedded_with_resource(
            &format!("n:{root}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        for (text, core) in [
            (word.clone(), root.to_owned()),
            (word.nfd().collect(), root.nfd().collect()),
            (format!("{root}하게"), root.to_owned()),
        ] {
            let hits = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(
                hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
                expected.then_some(0..core.len()).as_slice(),
                "{text}"
            );
        }
    }
}

#[test]
fn attested_nominal_suffix_with_copula_survives_a_proper_name() {
    for (root, expected) in [
        ("지속", true),
        ("효과", true),
        ("보편", true),
        ("이상", true),
        ("황", false),
    ] {
        let phrase = format!("{root}적인");
        let resource = component_resource_from_entries([
            component_entry(root, "NNG"),
            component_entry("적", "XSN"),
            component_entry("인", "VCP+ETM"),
            component_entry(&phrase, "NNP"),
        ]);
        let matcher = compile_embedded_with_resource(
            &format!("n:{root}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        for (text, core) in [
            (phrase.clone(), root.to_owned()),
            (phrase.nfd().collect(), root.nfd().collect()),
            (format!("{root}적인"), root.to_owned()),
        ] {
            let hits = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(
                hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
                expected.then_some(0..core.len()).as_slice(),
                "{text}"
            );
        }
    }
}

#[test]
fn degree_suffix_preserves_nouns_and_requires_a_complete_tail() {
    let resource = component_resource_from_entries([
        component_entry("것", "NNB"),
        component_entry("일", "NNG"),
        component_entry("쯤", "XSN"),
        component_entry("은", "JX"),
    ]);
    for (noun, phrase) in [("것", "이런 것쯤"), ("일", "그까짓 일쯤")] {
        let matcher = compile_embedded_with_resource(
            &format!("n:{noun}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for (ending, valid) in [
            ("", true),
            ("은", true),
            ("이야", true),
            ("는", false),
            ("으", false),
        ] {
            let input = format!("{phrase}{ending}");
            for (text, core) in [
                (input.clone(), noun.to_owned()),
                (input.nfd().collect(), noun.nfd().collect()),
                (
                    format!("{}{ending}", phrase.nfd().collect::<String>()),
                    noun.nfd().collect(),
                ),
            ] {
                let start = text.find(&core).unwrap();
                let expected = valid.then_some(start..start + core.len());
                let hits = matcher.find_all_with_meta(text.as_bytes());
                assert_eq!(
                    hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
                    expected.as_slice(),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn counted_approximation_suffixes_keep_the_unit_and_independent_noun() {
    let resource = component_resource_from_entries([
        component_entry("병", "NNBC"),
        component_entry("권", "NNBC"),
        component_entry("쯤", "XSN"),
        component_entry("쯤", "NNG"),
        component_entry("가량", "XSN"),
        component_entry("가량", "NNG"),
        component_entry("도", "JX"),
        component_entry("은", "JX"),
        component_entry("이", "JKS"),
    ]);
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (unit, count) in [("병", "세 "), ("권", "7")] {
        for (suffix, particle, separate_noun) in [("쯤", "도", ""), ("가량", "은", "가량이")]
        {
            let independent = if separate_noun.is_empty() {
                ""
            } else {
                " 남은 양에 대한 가량이 틀렸다."
            };
            let input =
                format!("먼저 {count}{unit}{suffix}{particle} 감당할 수 있다.{independent}");
            for (query, expected) in [(suffix, separate_noun), (unit, unit)] {
                let matcher = compile_embedded_with_resource(
                    &format!("n:{query}"),
                    options.clone(),
                    Arc::clone(&resource),
                );
                let decomposed: String = input.nfd().collect();
                for (text, target) in [
                    (input.as_str(), expected.to_owned()),
                    (decomposed.as_str(), expected.nfd().collect()),
                ] {
                    let expected_span = (!target.is_empty()).then(|| {
                        let start = text.find(&target).expect("expected open-class word");
                        start..start + target.len()
                    });
                    let matches = matcher.find_all_with_meta(text.as_bytes());
                    assert_eq!(
                        matches
                            .iter()
                            .map(|matched| matched.span.clone())
                            .collect::<Vec<_>>(),
                        expected_span.as_slice(),
                        "{query}: {text}",
                    );
                }
            }
        }
    }
}

#[test]
fn percentage_approximation_preserves_the_surface_search_contract() {
    for boundary in [
        BoundaryPolicy::Smart,
        BoundaryPolicy::Token,
        BoundaryPolicy::Any,
    ] {
        let matcher = compile_embedded_with_component(
            "n:가량",
            CompileOptions {
                boundary,
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
        );
        for sign in ['%', '％'] {
            let input = format!("목표의 30{sign}가량을 남겼다.");
            let decomposed: String = input.nfd().collect();
            for (text, target) in [
                (input.as_str(), "가량을".to_owned()),
                (decomposed.as_str(), "가량을".nfd().collect()),
            ] {
                let expected = (boundary != BoundaryPolicy::Smart).then(|| {
                    let start = text.find(&target).expect("suffix after the percentage");
                    start..start + target.len()
                });
                let matches = matcher.find_all_with_meta(text.as_bytes());
                assert_eq!(
                    matches
                        .iter()
                        .map(|matched| matched.span.clone())
                        .collect::<Vec<_>>(),
                    expected.as_slice(),
                    "{boundary:?}: {text}",
                );
            }
        }
    }
}

#[test]
fn compiled_predicate_plan_matches_irregular_and_homonymous_surfaces() {
    let matcher = compile("걷다", CompileOptions::default());

    for text in [
        "길을 걸어 갔다.",
        "손님이 오래 걸었습니다.",
        "천천히 걸으셨다.",
        "천천히 걸으시겠습니다.",
        "전화를 걸어 봤다.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "compiled 걷다 plan rejected {text}"
        );
    }
}

#[test]
fn dictionary_voice_uses_target_verb_endings_only_in_the_forward_direction() {
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_enriched_predicates(
            "voice.tsv",
            include_str!("../../../data/enriched/predicates.tsv"),
        )
        .unwrap();
    let lexicons = Arc::new(lexicons);
    for (query, surface, expected) in [
        ("adj:높다", "높인다", true),
        ("낮다", "낮췄다", true),
        ("자다", "재웠다", true),
        ("v:가두다", "갇혔다", true),
        ("v:끝나다", "끝냈다", true),
        ("v:나다", "내세요", true),
        ("v:가로물다", "가로물렸다", true),
        ("v:곱씹다", "곱씹혔다", true),
        ("v:구기지르다", "구기질렸다", true),
        ("v:구기질리다", "구기질렸다", true),
        ("v:구기질리다", "구기질렀다", false),
        ("v:꺼두르다", "꺼둘린", true),
        ("v:휘주무르다", "휘주물리니", true),
        ("v:뒤바르다", "뒤발려", true),
        ("v:주무르다", "주물렸다", true),
        ("v:아우르다", "아울린", true),
        ("v:막거르다", "막걸렸다", false),
        ("v:설마르다", "설말렸다", true),
        ("v:덧놓다", "덧놓였다", true),
        ("v:내리쌓다", "내리쌓인", true),
        ("v:곱꺾다", "곱꺾여", true),
        ("v:엇깎다", "엇깎였다", true),
        ("v:내리먹다", "내리먹였다", true),
        ("v:내리먹다", "내리먹혔다", false),
        ("v:불붙다", "불붙였고", true),
        ("v:불붙이다", "불붙었다", false),
        ("v:뒤엎다", "뒤엎였다", true),
        ("v:엎다", "엎였다", true),
        ("v:부레끓다", "부레끓였다", true),
        ("v:어녹다", "어녹였다", true),
        ("v:녹다", "녹혔다", false),
        ("v:헛짚다", "헛짚였다", true),
        ("v:꺄울다", "꺄울였다", true),
        ("adj:꺄울다", "꺄울였다", false),
        ("v:늘줄다", "늘줄이고", true),
        ("v:모아들다", "모아들여", true),
        ("v:모아들이다", "모아들었다", false),
        ("v:움츠러들다", "움츠러들인", true),
        ("v:깃들다", "깃들였다", false),
        ("v:잡아들다", "잡아들였다", false),
        ("v:헝클다", "헝클렸다", true),
        ("v:헝클다", "헝클였다", true),
        ("v:되박다", "되박였다", true),
        ("v:덮싸다", "덮싸였다", true),
        ("v:옹다물다", "옹다물렸다", true),
        ("v:옹다물리다", "옹다물었다", false),
        ("v:짓깔다", "짓깔리고", true),
        ("v:뒤돌다", "뒤돌려", true),
        ("v:여물다", "여물렸다", true),
        ("adj:여물다", "여물렸다", false),
        ("v:엇물다", "엇물린", true),
        ("v:휘날다", "휘날렸다", true),
        ("v:흩날다", "흩날리고", true),
        ("v:엇갈다", "엇갈렸다", false),
        ("v:드날다", "드날렸다", false),
        ("v:내앉다", "내앉혔다", true),
        ("v:끼얹다", "끼얹힌", true),
        ("v:여닫다", "여닫히고", true),
        ("v:되읽다", "되읽혀", true),
        ("v:뒤밟다", "뒤밟히니", true),
        ("v:들이꽂다", "들이꽂혔다", true),
        ("v:내부딪다", "내부딪힌", true),
        ("v:헛맞다", "헛맞혔다", true),
        ("v:헛맞다", "헛맞췄다", false),
        ("v:되읽히다", "되읽었다", false),
        ("v:데삶다", "데삶겼다", true),
        ("v:다가서다", "다가세웠다", true),
        ("v:늘어서다", "늘어세워", true),
        ("v:패차다", "패채우고", true),
        ("v:넘겨쓰다", "넘겨씌웠다", true),
        ("v:되쓰다", "되씌우니", true),
        ("v:돌려쓰다", "돌려씌웠다", false),
        ("v:맞서다", "맞세웠다", true),
        ("v:트다", "틔웠다", true),
        ("v:트다", "틔었다", true),
        ("v:싸다", "쌘", true),
        ("v:쌓다", "쌔었다", true),
        ("v:휩싸다", "휩쌔었다", true),
        ("v:차다", "채었다", true),
        ("v:파다", "팬", true),
        ("adj:싸다", "쌘", false),
        ("v:쌓다", "싸였다", false),
        ("v:싸다", "쌓였다", false),
        ("v:둘러싸다", "둘러쌔었다", false),
        ("v:뜨다", "띄었다", true),
        ("adj:뜨다", "띄어서", true),
        ("v:노느다", "노늰", true),
        ("v:쓰다", "씌었다", true),
        ("adj:쓰다", "씌었다", false),
        ("v:들뜨다", "들띄었다", false),
        ("v:띄다", "떴다", false),
        ("v:띄다", "띄웠다", false),
        ("v:다가세우다", "다가섰다", false),
        ("v:얼보다", "얼보였다", true),
        ("v:헛보다", "헛보인", true),
        ("v:선보다", "선보이면", true),
        ("v:뒤꼬다", "뒤꼬여", true),
        ("v:배꼬다", "배꼬였다", true),
        ("v:비꼬다", "비꼬이고", true),
        ("v:맞쪼다", "맞쪼였다", true),
        ("v:쪼다", "쪼이면", true),
        ("v:돋보다", "돋보였다", true),
        ("v:엇꼬다", "엇꼬였다", false),
        ("v:뒤꼬이다", "뒤꼬았다", false),
        ("v:짊어지다", "짊어지웠다", true),
        ("v:덧끼다", "덧끼였다", true),
        ("v:들이끼다", "들이끼이면", true),
        ("v:꽃피다", "꽃피웠다", true),
        ("v:꽃피우다", "꽃폈다", false),
        ("v:지지다", "지지웠다", false),
        ("v:덮치다", "덮치웠다", false),
        ("adj:뒤늦다", "뒤늦췄다", true),
        ("v:볼맞다", "볼맞추면", true),
        ("v:볼맞추다", "볼맞았다", false),
        ("adj:잦다", "잦췄다", false),
        ("v:빗맞다", "빗맞췄다", false),
        ("v:설맞다", "설맞혔다", true),
        ("v:설익다", "설익혔다", true),
        ("v:퍼먹다", "퍼먹였다", true),
        ("v:설맞히다", "설맞았다", false),
        ("v:퍼먹이다", "퍼먹었다", false),
        ("adj:설맞다", "설맞혔다", false),
        ("v:노느다", "노느였다", true),
        ("v:되쓰다", "되쓰였다", true),
        ("v:되쓰다", "되씌웠다", true),
        ("v:들뜨다", "들뜨였다", false),
        ("v:들뜨다", "들띄웠다", true),
        ("v:쉬다", "쉬웠다", true),
        ("v:쉬다", "쉬였다", true),
        ("v:쥐다", "쥐여", true),
        ("v:할퀴다", "할퀴였다", true),
        ("v:뉘다", "뉘였다", false),
        ("v:할퀴다", "할퀴웠다", false),
        ("v:쥐이다", "쥐었다", false),
        ("v:꾸다", "꾸였다", true),
        ("v:꾸다", "뀌니", true),
        ("v:꾸다", "꾸렸다", false),
        ("v:바꾸다", "바꾸였다", true),
        ("v:바꾸다", "바뀌었다", true),
        ("v:뒤바꾸다", "뒤바꾸였다", true),
        ("v:엇바꾸다", "엇바꾸였다", true),
        ("v:섞바꾸다", "섞바뀌었다", true),
        ("v:섞바꾸다", "섞바꾸였다", false),
        ("v:추다", "추였다", true),
        ("v:비추다", "비추였다", true),
        ("adj:휘둥글다", "휘둥글렸다", true),
        ("adj:둥글다", "둥글렸다", false),
        ("v:둥글다", "둥글렸다", true),
        ("v:바꾸이다", "바꾸었다", false),
        ("v:보채다", "보채였다", true),
        ("v:에다", "에이는", true),
        ("v:에다", "에웠다", false),
        ("v:엇베다", "엇베였다", true),
        ("v:떼다", "떼였다", true),
        ("v:떼다", "떼웠다", false),
        ("v:떼이다", "뗐다", false),
        ("v:죄다", "죄였다", true),
        ("v:죄다", "죄겼다", false),
        ("v:윽죄다", "윽죄여", true),
        ("v:욱죄다", "욱죄였다", true),
        // 굽죄다는 굽죄이다의 준말이다. 죄다의 피동을 상속하지 않는다.
        ("v:굽죄다", "굽죄였다", false),
        ("v:쬐다", "쬐였다", true),
        ("v:쬐다", "쬐웠다", false),
        ("v:쬐다", "쬈다", true),
        ("v:쬐이다", "쬈다", false),
        ("v:베다", "베웠다", true),
        ("adj:베다", "베웠다", false),
        ("v:일깨다", "일깨웠다", true),
        ("v:메다", "메웠다", true),
        ("v:새다", "새웠다", true),
        ("v:지새다", "지새웠다", true),
        ("v:밤새다", "밤새웠다", false),
        ("v:몰아세다", "몰아세웠다", false),
        ("v:시새다", "시새웠다", false),
        ("v:베우다", "벴다", false),
        ("v:일깨우다", "일깼다", false),
        ("v:물어뜯다", "물어뜯겼다", true),
        ("v:싹트다", "싹틔웠다", true),
        ("v:물어뜯기다", "물어뜯었다", false),
        ("v:싹틔우다", "싹텄다", false),
        ("v:물어뜯다", "뜯겼다", false),
        ("v:싹트다", "틔웠다", false),
        ("v:오라지다", "오라지웠다", true),
        ("v:오라지우다", "오라졌다", false),
        ("v:오라지다", "지웠다", false),
        ("adj:오라지다", "오라지웠다", false),
        ("adj:낯익다", "낯익혔다", true),
        ("v:낯익히다", "낯익었다", false),
        ("adj:낯익다", "익혔다", false),
        ("adj:적다", "적혔다", false),
        ("v:적다", "적혔다", true),
        ("adj:눅다", "눅였다", false),
        ("v:눅다", "눅였다", true),
        ("v:설삶다", "설삶긴", true),
        ("v:들쫓다", "들쫓겨", true),
        ("v:짓찢다", "짓찢기고", true),
        ("v:덧신다", "덧신겼다", true),
        ("v:덧신다", "덧신기다", true),
        ("v:덧신다", "덧신기", true),
        ("v:그러안다", "그러안긴", true),
        ("v:뻘거벗다", "뻘거벗겼다", true),
        ("v:줴뜯다", "줴뜯겼다", true),
        ("v:줴뜯기다", "줴뜯었다", false),
        ("v:헐뜯다", "헐뜯겼다", true),
        ("v:헐뜯기다", "헐뜯었다", false),
        ("v:떠넘다", "떠넘겼다", false),
        ("v:여닫다", "여닫겼다", false),
        ("v:거스르다", "거슬렸다", true),
        ("v:까불다", "까불렸다", true),
        ("v:들까불다", "들까불렸다", true),
        ("v:꺼둘다", "꺼둘렸다", true),
        ("v:꺼둘다", "꺼두니", true),
        ("v:꺼두르다", "꺼둘렸다", true),
        ("v:꺼둘리다", "꺼두니", false),
        ("v:굴다", "굴렸다", true),
        ("v:굴다", "굴리니", true),
        ("v:구르다", "굴렸다", true),
        ("v:띠다", "띠웠다", true),
        ("v:띠다", "띄웠다", false),
        ("v:물먹다", "물먹였다", true),
        ("v:물먹이다", "물먹었다", false),
        ("v:사다", "사였다", true),
        ("v:사다", "사이다를", false),
        ("v:사이다", "샀다", false),
        ("v:까부르다", "까불렸다", true),
        ("v:들까부르다", "들까불렸다", true),
        ("v:까불리다", "까불었다", false),
        ("v:까불다", "들까불렸다", false),
        ("adj:까불다", "까불렸다", false),
        ("v:거스르다", "거슬렀다", true),
        ("v:거슬리다", "거슬렀다", false),
        ("adj:너르다", "널렸다", true),
        ("v:널다", "널렸다", true),
        ("adj:부르다", "불렸다", true),
        ("v:차오르다", "차올렸다", false),
        ("v:고르다", "골렸다", false),
        ("v:기르다", "길렸다", false),
        ("v:뺏다", "뺏겼다", true),
        ("v:뺏다", "뺏기다", true),
        ("v:뺏다", "뺏기", true),
        ("v:뺏다", "뺏겨", true),
        ("v:빼앗다", "빼앗겼다", true),
        ("v:뺏다", "빼앗겼다", false),
        ("v:뺏다", "벗겼다", false),
        ("v:뺏기다", "뺏었다", false),
        ("adj:뺏다", "뺏겼다", false),
        // 기초사전 활용란의 오기와 예문의 표준형을 구별한다.
        ("v:뺏다", "뺃겨", false),
        ("v:글다", "글렸다", true),
        ("v:글다", "글리니", true),
        ("v:그을다", "그을렸다", true),
        ("adj:글다", "글렸다", false),
        ("v:글리다", "글었다", false),
        ("v:글다", "그을렸다", false),
        ("adj:깊다", "깊였다", true),
        ("adj:옥다", "옥였다", true),
        ("adj:욱다", "욱였다", true),
        ("v:짚다", "짚이는", true),
        ("v:짚다", "짚이지", true),
        ("adj:높다", "높였다", true),
        ("v:옥다", "옥였다", false),
        ("v:욱다", "욱였다", false),
        ("adj:짚다", "짚이는", false),
        ("adj:적다", "적혔다", false),
        ("v:짚이다", "짚었다", false),
        ("v:깊이다", "깊었다", false),
        ("v:박다", "박였다", true),
        ("v:박다", "박혔다", true),
        ("v:석다", "석였다", true),
        ("v:숙다", "숙였다", true),
        ("adj:숙다", "숙였다", false),
        ("v:박이다", "박혔다", false),
        ("v:엎다", "엎였다", true),
        ("v:땋다", "땋였다", true),
        ("v:맡다", "맡였다", true),
        ("v:맡다", "맡겼다", true),
        ("v:밭다", "밭인", true),
        ("v:핥다", "핥였다", true),
        ("v:홅다", "홅였다", true),
        ("v:훑다", "훑였다", true),
        ("v:흩다", "흩였다", true),
        ("adj:밭다", "밭였다", false),
        ("v:맡기다", "맡였다", false),
        ("v:맡이다", "맡겼다", false),
        ("v:홅다", "훑였다", false),
        ("v:훑다", "홅였다", false),
        ("v:핥이다", "핥았다", false),
        ("adj:괄다", "괄렸다", true),
        ("adj:몽글다", "몽글렸다", true),
        ("v:굻다", "굻렸다", true),
        ("v:닳다", "닳렸다", true),
        ("v:내뚫다", "내뚫렸다", true),
        ("v:맞뚫다", "맞뚫렸다", true),
        ("v:꿰뚫다", "꿰뚫렸다", true),
        ("adj:닳다", "닳렸다", false),
        ("adj:궁굴다", "궁굴렸다", false),
        ("adj:잘다", "잘렸다", false),
        ("v:골다", "골렸다", false),
        ("v:내뚫다", "뚫렸다", false),
        ("v:내뚫리다", "내뚫었다", false),
        ("v:늙다", "늙혔다", true),
        ("v:젖다", "젖혔다", true),
        ("v:잦다", "잦혔다", true),
        ("adj:잦다", "잦혔다", false),
        ("v:잦다", "젖혔다", false),
        ("v:젖히다", "젖었다", false),
        ("v:갖다", "갖췄다", false),
        ("adj:높다", "높였다", true),
        ("adj:높다", "높혔다", false),
        ("v:설굳다", "설굳혔다", true),
        ("adj:설굳다", "설굳혔다", false),
        ("v:내리구르다", "내리굴렸다", true),
        ("v:뒤구르다", "뒤굴렸다", false),
        ("v:뒤따르다", "뒤딸린", true),
        ("v:지르다", "질렸다", true),
        ("v:대지르다", "대질려", true),
        ("v:줴지르다", "줴질렸다", true),
        ("v:줴질리다", "줴질렀다", false),
        ("v:어우르다", "어울린", true),
        ("v:짓지르다", "짓질렸다", false),
        ("v:드나르다", "드날렸다", false),
        ("v:거르다", "걸렸다", false),
        ("v:곱씹히다", "곱씹혔다", true),
        ("v:곱씹히다", "곱씹었다", false),
        ("v:둘러막다", "둘러막힌", true),
        ("v:설잡다", "설잡히니", true),
        ("v:되먹다", "되먹혔다", false),
        ("v:붙박다", "붙박였다", true),
        ("v:치먹다", "치먹였다", true),
        ("v:치먹다", "치먹혔다", false),
        ("v:가로눕다", "가로누였다", true),
        ("v:가로눕다", "가로눕혔다", true),
        ("v:가로누이다", "가로누였다", true),
        ("v:가로물리다", "가로물었다", false),
        ("v:가로눕히다", "가로누웠다", false),
        ("v:드러눕다", "드러눕혔다", true),
        ("v:드러눕히다", "드러눕혔다", true),
        ("v:드러눕히다", "드러누웠다", false),
        ("v:드러눕다", "드러누였다", false),
        ("v:엇눕다", "엇눕혔다", true),
        ("v:엇눕다", "엇누였다", true),
        ("v:엇누이다", "엇누였다", true),
        ("v:엇눕히다", "엇누웠다", false),
        ("v:되눕다", "되눕혔다", false),
        ("adj:노엽다", "노엽혔다", true),
        ("v:노엽히다", "노엽혔다", true),
        ("v:노엽히다", "노여웠다", false),
        ("adj:다랍다", "다랍혔다", true),
        ("adj:다랍다", "다라워", true),
        ("adj:다랍다", "다라우니", true),
        ("adj:다랍다", "다랍으니", false),
        ("v:다랍히다", "다랍혔다", true),
        ("v:다랍히다", "다라웠다", false),
        ("adj:잔조롭다", "잔조롭혔다", false),
        ("adj:꼽다", "꼬우면", true),
        ("adj:꼽다", "꼽으니", false),
        ("adj:꼽다", "꼽혔다", false),
        ("v:꼽다", "꼽아", true),
        ("v:꼽다", "꼽으니", true),
        ("v:꼽다", "꼽혔다", true),
        ("v:꼽다", "꼬우면", false),
        ("adj:남부럽다", "남부러울", true),
        ("adj:가볍디가볍다", "가볍디가벼워", true),
        ("adj:가볍디가볍다", "가볍디가볍고", true),
        ("adj:가볍디가볍다", "가볍디가볍어", false),
        ("v:갸울다", "갸울였다", true),
        ("adj:갸울다", "갸울였다", false),
        ("v:걷어차다", "걷어챘다", true),
        ("v:걷어차다", "걷어차였다", true),
        ("v:걷어채다", "걷어찼다", false),
        ("v:솟다", "솟구었다", true),
        ("v:솟다", "솎았다", false),
        ("v:나타나다", "나타냈다", true),
        ("v:들어앉다", "들여앉혔다", true),
        ("v:까뒤집다", "까뒤집혔다", true),
        ("v:내두르다", "내둘렸다", true),
        ("v:내둘리다", "내둘렀다", false),
        ("v:떠받들다", "떠받들렸다", true),
        ("adj:묽다", "묽혔다", true),
        ("v:묽히다", "묽었다", false),
        ("adj:크다", "키웠다", true),
        ("adj:크다", "키우는", true),
        ("v:크다", "키웠다", true),
        ("크다", "키운", true),
        ("v:키우다", "컸다", false),
        ("adj:작다", "키웠다", false),
        ("adj:차다", "채웠다", true),
        ("adj:차다", "채우는", true),
        ("v:차다", "채웠다", true),
        ("차다", "채운", true),
        ("v:채우다", "찼다", false),
        ("adj:차다", "차였다", false),
        ("adj:차갑다", "채웠다", false),
        ("들다", "들췄다", true),
        ("v:들다", "들추어", true),
        ("v:들다", "들추는", true),
        ("v:들추다", "들췄다", true),
        ("v:들추다", "들었다", false),
        ("aux:들다", "들췄다", false),
        ("v:맞다", "들췄다", false),
        ("adj:검다", "검겼다", true),
        ("검다", "검기니", true),
        ("adj:검다", "검겨", true),
        ("v:검기다", "검겼다", true),
        ("v:검다", "검겼다", false),
        ("v:검기다", "검었다", false),
        ("adj:껌다", "검겼다", false),
        ("v:되감다", "되감겼다", true),
        ("v:되감기다", "되감았다", false),
        ("v:메다", "메였다", true),
        ("v:메다", "메웠다", true),
        ("v:메우다", "멨다", false),
        ("adj:맑다", "맑혔다", true),
        ("v:내놓다", "내놓였다", true),
        ("v:곱다", "곱혔다", true),
        ("adj:곱다", "곱혔다", false),
        ("v:두르다", "둘렸다", true),
        ("v:부르다", "불렸다", true),
        ("adj:부르다", "불렸다", true),
        ("v:불다", "불렸다", true),
        ("v:붇다", "불렸다", true),
        ("v:겯다", "결렸다", true),
        ("v:곧이듣다", "곧이들렸다", true),
        ("v:닫다", "달렸다", true),
        ("v:닫다", "닫혔다", true),
        ("v:덧싣다", "덧실렸다", true),
        ("v:떠싣다", "떠실렸다", true),
        ("v:맞겯다", "맞결렸다", true),
        ("v:엇겯다", "엇결렸다", true),
        ("v:일컫다", "일컬렸다", true),
        ("v:헛듣다", "헛들렸다", true),
        ("v:헛들리다", "헛들었다", false),
        ("v:맞결리다", "맞결었다", false),
        ("v:불리다", "불렀다", false),
        ("v:갇히다", "가두었다", false),
        ("v:끝내다", "끝났다", false),
        ("내리눌리다", "내리눌렸다", true),
        ("재우다", "잤다", false),
        ("높이다", "높다", false),
    ] {
        let matcher = compile_with_lexicons_and_resource(
            query,
            CompileOptions::default(),
            Arc::clone(&lexicons),
            component_resource_from_entries([component_entry(surface, "VV+EF")]),
        );
        assert_eq!(
            matcher
                .find_at_with_meta(surface.as_bytes(), 0)
                .map(|m| m.span),
            expected.then_some(0..surface.len()),
            "{query} {surface}"
        );
    }
}

#[test]
fn shared_headword_conjugations_preserve_adjective_and_verb_roles() {
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_enriched_predicates(
            "shared.tsv",
            include_str!("../../../data/enriched/predicates.tsv"),
        )
        .unwrap();
    let lexicons = Arc::new(lexicons);
    for (query, surface, expected) in [
        ("adj:굳다", "굳는", false),
        ("v:굳다", "굳는", true),
        ("adj:굳다", "굳은", true),
        ("adj:굳다", "굳혔다", true),
        ("v:굳다", "굳혔다", true),
        ("v:굳히다", "굳었다", false),
        ("adj:밝다", "밝는", false),
        ("v:밝다", "밝는", true),
        ("adj:있다", "있는", true),
        ("adj:재밌다", "재밌는", true),
    ] {
        let matcher = compile_with_lexicons_and_resource(
            query,
            CompileOptions::default(),
            Arc::clone(&lexicons),
            component_resource_from_entries([component_entry(surface, "VV+ETM")]),
        );
        assert_eq!(
            matcher
                .find_at_with_meta(surface.as_bytes(), 0)
                .map(|m| m.span),
            expected.then_some(0..surface.len()),
            "{query} {surface}"
        );
    }
}

#[test]
fn reviewed_bieup_verbs_preserve_the_stem_only_before_consonants() {
    for (lemma, vowel, connective, consonant, invalid) in [
        (
            "거저줍다",
            "거저주워",
            "거저주우니",
            "거저줍는",
            "거저줍으니",
        ),
        (
            "걸터눕다",
            "걸터누워",
            "걸터누우니",
            "걸터눕는",
            "걸터눕으니",
        ),
        ("덧깁다", "덧기워", "덧기우니", "덧깁는", "덧깁으니"),
        ("되눕다", "되누워", "되누우니", "되눕는", "되눕으니"),
        ("뒤눕다", "뒤누워", "뒤누우니", "뒤눕는", "뒤눕으니"),
        ("묻잡다", "묻자와", "묻자오니", "묻잡는", "묻잡으니"),
        ("설굽다", "설구워", "설구우니", "설굽는", "설굽으니"),
        ("엇눕다", "엇누워", "엇누우니", "엇눕는", "엇눕으니"),
        ("저쑵다", "저쑤워", "저쑤우니", "저쑵는", "저쑵으니"),
        ("좇잡다", "좇자와", "좇자오니", "좇잡는", "좇잡으니"),
        ("청쫍다", "청쪼워", "청쪼우니", "청쫍는", "청쫍으니"),
        (
            "한금줍다",
            "한금주워",
            "한금주우니",
            "한금줍는",
            "한금줍으니",
        ),
    ] {
        let matcher = compile(lemma, CompileOptions::default());
        for word in [vowel, connective, consonant] {
            assert_eq!(
                matcher
                    .find_at_with_meta(word.as_bytes(), 0)
                    .map(|m| m.span),
                Some(0..word.len()),
                "{lemma} {word}"
            );
        }
        // 모음 앞에 ㅂ을 남긴 규칙 활용은 이 동사의 사전 활용과 충돌한다.
        assert!(
            matcher.find_at_with_meta(invalid.as_bytes(), 0).is_none(),
            "{lemma} {invalid}"
        );
    }
}

#[test]
fn dictionary_homonyms_keep_distinct_stems_before_particles() {
    for (lemma, past, connective, consonant) in [
        ("되묻다", "되묻었", "되묻으니", "되묻고"),
        ("치걷다", "치걸었", "치걸으니", "치걷는"),
        ("치걷다", "치걷었", "치걷으니", "치걷고"),
        ("잡숫다", "잡수었", "잡수니", "잡숫는"),
        ("헛짓다", "헛지었", "헛지으니", "헛짓는"),
    ] {
        let matcher = compile(lemma, CompileOptions::default());
        for word in [connective.to_owned(), consonant.to_owned()]
            .into_iter()
            .chain(
                ["더라면야", "다고까지", "다고까지는", "다고까지도"]
                    .map(|end| format!("{past}{end}")),
            )
        {
            assert_eq!(
                matcher
                    .find_at_with_meta(word.as_bytes(), 0)
                    .map(|m| m.span),
                Some(0..word.len()),
                "{lemma} {word}"
            );
        }
    }
    // 사전에 없는 이중 교체와 잘못된 모음 결합은 일치하지 않는다.
    for (lemma, word) in [
        ("되묻다", "되물렀다"),
        ("치걷다", "치걸렀다"),
        ("잡숫다", "잡수으니"),
        ("잡숫다", "잡숫었다"),
        ("헛짓다", "헛짓었다"),
        ("헛짓다", "헛졌다"),
        ("헛짓다", "헛지었다고까지도1"),
    ] {
        assert!(
            compile(lemma, CompileOptions::default())
                .find_at_with_meta(word.as_bytes(), 0)
                .is_none(),
            "{lemma} {word}"
        );
    }
}

#[test]
fn reviewed_predicates_keep_the_stem_before_consonants_only() {
    for (lemma, vowel, connective) in [
        ("가로닫다", "가로달아", "가로달으니"),
        ("갈래짓다", "갈래지어", "갈래지으니"),
        ("건너긋다", "건너그어", "건너그으니"),
        ("겯다", "결어", "결으니"),
        ("결말짓다", "결말지어", "결말지으니"),
        ("곧듣다", "곧들어", "곧들으니"),
        ("굴러듣다", "굴러들어", "굴러들으니"),
        ("귀넘어듣다", "귀넘어들어", "귀넘어들으니"),
        ("귀여겨듣다", "귀여겨들어", "귀여겨들으니"),
        ("끗다", "끄어", "끄으니"),
        ("내걷다", "내걸어", "내걸으니"),
        ("내긋다", "내그어", "내그으니"),
        ("내리닫다", "내리달아", "내리달으니"),
        ("내퍼붓다", "내퍼부어", "내퍼부으니"),
        ("눌러듣다", "눌러들어", "눌러들으니"),
        ("덧긋다", "덧그어", "덧그으니"),
        ("뒤내려긋다", "뒤내려그어", "뒤내려그으니"),
        ("뒤닫다", "뒤달아", "뒤달으니"),
        ("뒤젓다", "뒤저어", "뒤저으니"),
        ("들붓다", "들부어", "들부으니"),
        ("들이긋다", "들이그어", "들이그으니"),
        ("들이닫다", "들이달아", "들이달으니"),
        ("들이퍼붓다", "들이퍼부어", "들이퍼부으니"),
        ("떠싣다", "떠실어", "떠실으니"),
        ("맞겯다", "맞결어", "맞결으니"),
        ("멧집짓다", "멧집지어", "멧집지으니"),
        ("뭇다", "무어", "무으니"),
        ("반짓다", "반지어", "반지으니"),
        ("비긋다", "비그어", "비그으니"),
        ("빗듣다", "빗들어", "빗들으니"),
        ("설듣다", "설들어", "설들으니"),
        ("알겯다", "알결어", "알결으니"),
        ("엇겯다", "엇결어", "엇결으니"),
        ("엇듣다", "엇들어", "엇들으니"),
        ("올리닫다", "올리달아", "올리달으니"),
        ("외긋다", "외그어", "외그으니"),
        ("욱걷다", "욱걸어", "욱걸으니"),
        ("웃비걷다", "웃비걸어", "웃비걸으니"),
        ("일짓다", "일지어", "일지으니"),
        ("잇닫다", "잇달아", "잇달으니"),
        ("지내듣다", "지내들어", "지내들으니"),
        ("처싣다", "처실어", "처실으니"),
        ("척짓다", "척지어", "척지으니"),
        ("축짓다", "축지어", "축지으니"),
        ("치긋다", "치그어", "치그으니"),
        ("편짓다", "편지어", "편지으니"),
        ("헛듣다", "헛들어", "헛들으니"),
        ("헤젓다", "헤저어", "헤저으니"),
        ("환짓다", "환지어", "환지으니"),
        ("횡듣다", "횡들어", "횡들으니"),
        ("흘리젓다", "흘리저어", "흘리저으니"),
        ("희짓다", "희지어", "희지으니"),
    ] {
        let matcher = compile(lemma, CompileOptions::default());
        let stem = lemma.strip_suffix('다').unwrap();
        let consonant = format!("{stem}고");
        for text in [vowel, connective, &consonant] {
            assert_eq!(
                matcher
                    .find_at_with_meta(text.as_bytes(), 0)
                    .map(|m| m.span),
                Some(0..text.len()),
                "{lemma} {text}"
            );
        }
        // 모음 앞에서 종성을 그대로 쓴 오활용은 검색되지 않아야 한다.
        for text in [
            format!("{stem}으니"),
            format!("{stem}{}", vowel.chars().last().unwrap()),
        ] {
            assert!(
                matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
                "{lemma} {text}"
            );
        }
    }
}

#[test]
fn compound_it_stems_drop_s_only_before_vowels() {
    for prefix in ["맞", "연", "제겨"] {
        let lemma = format!("{prefix}잇다");
        let matcher = compile(&lemma, CompileOptions::default());
        for form in ["이어", "이으니", "이은", "이었다", "잇는", "잇고"] {
            let text = format!("{prefix}{form}");
            assert_eq!(
                matcher
                    .find_at_with_meta(text.as_bytes(), 0)
                    .map(|m| m.span),
                Some(0..text.len()),
                "{text}"
            );
        }
        for form in ["잇어", "잇으니", "잇은"] {
            let text = format!("{prefix}{form}");
            assert!(
                matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
                "{text}"
            );
        }
    }
}

#[test]
fn redirected_adverb_does_not_replace_a_verified_stem() {
    let mut lexicons = Lexicons::embedded().unwrap();
    let data = LexiconData {
        predicates: vec![PredicateRecord {
            lemma: "있다".to_owned(),
            pos: DataFinePos::Va,
            alternation: DataAlternation::Regular,
            flags: Default::default(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        }],
        modifiers: ["있다", "고추", "보다"]
            .into_iter()
            .map(|word| kfind_data::ModifierRecord {
                lemma: word.to_owned(),
                pos: DataFinePos::Mag,
                flags: Default::default(),
            })
            .collect(),
        nominals: vec![NominalRecord {
            lemma: "고추".to_owned(),
            pos: DataFinePos::Nng,
            flags: Default::default(),
            overrides: Vec::new(),
        }],
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let lexicons = Arc::new(lexicons);
    let resource = component_resource_from_entries([
        component_entry("있다", "MAG"),
        component_entry("고추", "MAG"),
        component_entry("고추", "NNG"),
        component_entry("보다", "MAG"),
        component_entry("보", "VV"),
        component_entry("있", "VA"),
        component_entry("다", "EF"),
        component_expression_entry("있다", "VA+EF", "있/VA/*+다/EF/*"),
    ]);
    for (query, text, core) in [
        ("있다", "있다", 0..3),
        ("adv:있다", "있다", 0..6),
        ("있다 있다", "있다 있다", 0..3),
        ("보다", "보다", 0..6),
        ("고추", "고추", 0..6),
    ] {
        let matcher = compile_with_lexicons_and_resource(
            query,
            CompileOptions::default(),
            Arc::clone(&lexicons),
            Arc::clone(&resource),
        );
        let hit = matcher.find_at_with_meta(text.as_bytes(), 0).unwrap();
        assert_eq!(hit.atoms[0].core, core, "{query}");
        assert_eq!(hit.atoms[0].token, 0..6);
        if query == "고추" {
            // 명사와 같은 범위에 겹치는 비표준 부사 출처만 사라진다.
            assert_eq!(hit.atoms[0].origins.len(), 1);
        }
    }
}

#[test]
fn automatic_nominal_origins_follow_the_declared_component_pos() {
    let mut lexicons = Lexicons::embedded().unwrap();
    let data = LexiconData {
        nominals: [DataFinePos::Nng, DataFinePos::Np]
            .into_iter()
            .map(|pos| NominalRecord {
                lemma: "우리".to_owned(),
                pos,
                flags: Default::default(),
                overrides: Vec::new(),
            })
            .collect(),
        ..Default::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let matcher = compile_with_lexicons_and_resource(
        "우리",
        CompileOptions::default(),
        Arc::new(lexicons),
        component_resource_from_entries([
            component_entry("우리", "NNG"),
            component_entry("우리", "NP"),
            component_entry("의", "JKG"),
            component_expression_entry("우리나라", "NNG", "우리/NP/*+나라/NNG/*"),
            component_expression_entry("돼지우리", "NNG", "돼지/NNG/*+우리/NNG/*"),
        ]),
    );
    for (text, span, expected) in [
        ("우리나라의", 0..6, CoarsePos::Pronoun),
        ("돼지우리의", 6..15, CoarsePos::Noun),
    ] {
        let hit = matcher.find_at_with_meta(text.as_bytes(), 0).unwrap();
        assert_eq!(hit.span, span);
        let origins = &hit.atoms[0].origins;
        assert!(!origins.is_empty());
        for origin in origins {
            assert_eq!(
                matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)].coarse_pos,
                expected,
                "{text}"
            );
        }
    }
}

#[test]
fn lexical_head_does_not_license_a_longer_voice_stem() {
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_enriched_predicates(
            "voice.tsv",
            include_str!("../../../data/enriched/predicates.tsv"),
        )
        .unwrap();
    let data = LexiconData {
        predicates: vec![PredicateRecord {
            lemma: "살다".to_owned(),
            pos: DataFinePos::Vv,
            alternation: DataAlternation::Regular,
            flags: Default::default(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        }],
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let matcher = compile_with_lexicons_and_resource(
        "v:살다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        Arc::new(lexicons),
        component_resource_from_entries([
            component_entry("못", "MAG"),
            component_entry("살", "VV"),
            component_entry("리다", "EF"),
            component_entry("살리", "VV"),
            component_entry("다", "EF"),
        ]),
    );
    for text in ["못살리다".to_owned(), "못살리다".nfd().collect()] {
        let mut count = 0;
        matcher.visit_with_provenance(
            text.as_bytes(),
            &Default::default(),
            true,
            |hit, _, others| {
                count += 1;
                assert_eq!(text[hit.span.clone()].nfc().collect::<String>(), "살리다");
                for matched in
                    std::iter::once(&hit).chain(others.iter().map(|route| &route.matched))
                {
                    assert_eq!(
                        text[matched.atoms[0].core.clone()]
                            .nfc()
                            .collect::<String>(),
                        "살"
                    );
                }
                true
            },
        );
        assert_eq!(count, 1);
    }
}

#[test]
fn dictionary_voice_keeps_the_source_stem_on_the_same_token() {
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_enriched_predicates(
            "voice.tsv",
            include_str!("../../../data/enriched/predicates.tsv"),
        )
        .unwrap();
    let lexicons = Arc::new(lexicons);
    for (query, stem, derived) in [("v:걸다", "걸", "걸리"), ("v:밀다", "밀", "밀리")] {
        let matcher = compile_with_lexicons_and_resource(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&lexicons),
            component_resource_from_entries([
                component_entry("걸리다", "VV+EF"),
                component_entry("밀리다", "VV+EF"),
            ]),
        );
        for text in [
            format!("{derived}다"),
            format!("{derived}다").nfd().collect(),
            format!("{stem}{}", "리다".nfd().collect::<String>()),
        ] {
            let mut count = 0;
            matcher.visit_with_provenance(
                text.as_bytes(),
                &Default::default(),
                true,
                |hit, _, others| {
                    count += 1;
                    assert_eq!(hit.span, 0..text.len());
                    assert_eq!(
                        text[hit.atoms[0].core.clone()].nfc().collect::<String>(),
                        derived
                    );
                    assert!(hit.atoms[0].origins.iter().any(|o| {
                        o.rule_path
                            .iter()
                            .any(|r| r.as_str() == "lexical.dictionary-voice")
                    }));
                    assert!(
                        others.iter().any(|route| {
                            let atom = &route.matched.atoms[0];
                            route.query_atom_indices == [0]
                                && atom.token == hit.span
                                && text[atom.core.clone()].nfc().collect::<String>() == stem
                                && atom.origins.iter().any(|o| {
                                    o.rule_path
                                        .iter()
                                        .any(|r| r.as_str() == "ending.prospective-final")
                                })
                        }),
                        "{text}: {others:?}"
                    );
                    true
                },
            );
            assert_eq!(count, 1, "{query} {text}");
        }
    }
}

#[test]
fn dictionary_voice_derivation_matches_the_complete_passive_predicate() {
    let mut lexicons = Lexicons::embedded().expect("embedded lexicons must be valid");
    lexicons
        .load_enriched_predicates(
            "fixture.tsv",
            concat!(
                "lemma\tpos\talternation\tflags\toverrides\tderivations\n",
                "밀다\tVV\tSurfaceOnly\t\t\tlexical.dictionary-voice=밀리다\n",
            ),
        )
        .unwrap();
    let full_data = LexiconData {
        predicates: vec![PredicateRecord {
            lemma: "밀다".to_owned(),
            pos: DataFinePos::Vv,
            alternation: DataAlternation::Regular,
            flags: Default::default(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        }],
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap())
        .unwrap();
    let matcher = compile_with_lexicons_and_resource(
        "밀다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        Arc::new(lexicons),
        component_resource_from_entries([component_entry("밀려", "VV+EC")]),
    );

    let text = "강대국의 압력에 밀려 시장을 열었다.";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("dictionary-backed passive surface must match");
    assert_eq!(&text[matched.span], "밀려");
}

#[test]
fn derived_nominal_prefix_matches_before_a_complete_predicate_nominalization() {
    let matcher = compile_embedded_with_resource(
        "잠식당",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("잠식", "NNG"),
            component_entry("당", "XSN"),
            component_entry("당하", "XSV"),
            component_entry("하", "XSV"),
            component_entry("기", "ETN"),
        ]),
    );
    let text = "시장이 잠식당하기 시작했다.";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("derived nominal prefix must match");

    assert_eq!(&text[matched.span], "잠식당");

    let internal = compile_embedded_with_resource(
        "식당",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("잠식", "NNG"),
            component_entry("당", "XSN"),
            component_entry("하", "XSV"),
            component_entry("기", "ETN"),
        ]),
    );
    assert!(internal.find_at_with_meta(text.as_bytes(), 0).is_none());
}

#[test]
fn attached_nominal_suffix_matches_only_the_complete_particle_path() {
    let resource = component_resource_from_entries([
        component_entry("책임", "NNG"),
        component_entry("하", "NNG"),
        component_entry("하", "JKV"),
        component_entry("에서", "JKB"),
        component_entry("날", "NNG"),
        component_entry("씨", "NNG"),
        component_entry("날씨", "NNG"),
        component_entry("는", "JX"),
        component_entry("빙원", "NNG"),
        component_entry("옆", "NNG"),
        component_entry("에", "JKB"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Noun),
        ..CompileOptions::default()
    };
    let matcher = compile_with_full_pos_and_resource("하", options.clone(), Arc::clone(&resource));
    let text = "기업도 자신의 책임하에서 자유롭게 업종을 선택했다.";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("the terminal source noun and its particle must match");
    assert_eq!(&text[matched.span], "하에서");
    assert_eq!(&text[matched.atoms[0].core.clone()], "하");

    let lexicalized =
        compile_with_full_pos_and_resource("씨", options.clone(), Arc::clone(&resource));
    assert!(
        lexicalized
            .find_at_with_meta("날씨는 맑다.".as_bytes(), 0)
            .is_none(),
        "a syllable inside a lexicalized whole noun must remain rejected"
    );

    let independent = compile_with_full_pos_and_resource("옆", options, resource);
    assert!(
        independent
            .find_at_with_meta("빙원옆에".as_bytes(), 0)
            .is_none(),
        "an independent noun must not inherit the suffix-only exception"
    );
}

#[test]
fn compiled_predicate_plan_matches_a_prospective_final() {
    let matcher = compile(
        "않다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );

    assert!(
        matcher
            .find_at_with_meta("투명하지는 않으리라 생각된다.".as_bytes(), 0)
            .is_some(),
        "compiled 않다 plan rejected the prospective final"
    );
}

#[test]
fn nikl_attested_endings_require_complete_source_paths() {
    let resource = component_resource_from_entries([
        component_entry("섬나라", "NNG"),
        component_entry("이", "VCP"),
        component_entry("므로", "EC"),
        component_expression_entry("아닐세", "VCN+EF", "아니/VCN/*+ᆯ세/EF/*"),
    ]);
    let copula =
        compile_embedded_with_resource("이다", CompileOptions::default(), Arc::clone(&resource));
    let negative_copula =
        compile_embedded_with_resource("아니다", CompileOptions::default(), resource);

    assert!(
        copula
            .find_at_with_meta("섬나라이므로".as_bytes(), 0)
            .is_some()
    );
    assert!(
        copula
            .find_at_with_meta("섬나라므로".as_bytes(), 0)
            .is_none()
    );
    for (text, expected) in [
        ("이건 내 것이 아닐세.", "아닐세"),
        ("약속한 날이 아닐새 문을 닫았다.", "아닐새"),
        ("참새가 아닐 새를 골랐다.", "아닐"),
    ] {
        let matches = negative_copula.find_all_with_meta(text.as_bytes());
        assert_eq!(
            matches
                .iter()
                .map(|matched| &text[matched.span.clone()])
                .collect::<Vec<_>>(),
            [expected],
            "{text}"
        );
    }
}

#[test]
fn automatic_queries_keep_verbs_alongside_whole_non_predicate_entries() {
    let rows = concat!(
        "가루다,1,1,0,NNG,*,F,가루다,*,*,*,*\n",
        "강본복하다,1,1,0,NNG,*,F,강본복하다,*,*,*,*\n",
        "딸카당거리다,1,1,0,MAG,*,F,딸카당거리다,*,*,*,*\n",
        "무수다,1,1,0,NNG,*,F,무수다,*,*,*,*\n",
        "완파되다,1,1,0,NNG,*,F,완파되다,*,*,*,*\n",
        "젓수다,1,1,0,NNG,*,F,젓수다,*,*,*,*\n",
        "풀꺾다,1,1,0,NNG,*,F,풀꺾다,*,*,*,*\n",
    );
    let data = kfind_data::extract_mecab_ko_dic("verbs.csv", std::io::Cursor::new(rows)).unwrap();
    let mut lexicons = Lexicons::embedded().unwrap();
    lexicons
        .load_full_pos(&encode_pos_lexicon(&data.into_pos_lexicon()).unwrap())
        .unwrap();
    let lexicons = Arc::new(lexicons);
    for (lemma, tag, forms, malformed) in [
        ("가루다", "n", ["가루어", "가루니"], "가루으니"),
        (
            "강본복하다",
            "n",
            ["강본복하여", "강본복하니"],
            "강본복하으니",
        ),
        (
            "딸카당거리다",
            "adv",
            ["딸카당거리어", "딸카당거리니"],
            "딸카당거리으니",
        ),
        ("무수다", "n", ["무수어", "무수니"], "무수으니"),
        ("완파되다", "n", ["완파되어", "완파된"], "완파되으니"),
        ("젓수다", "n", ["젓수어", "젓수니"], "젓수으니"),
        ("풀꺾다", "n", ["풀꺾어", "풀꺾으니"], "풀꺾으으니"),
    ] {
        for query in [
            lemma.to_owned(),
            format!("v:{lemma}"),
            format!("{tag}:{lemma}"),
        ] {
            let matcher =
                compile_with_lexicons(&query, CompileOptions::default(), Arc::clone(&lexicons));
            let spans = |text: &str| {
                matcher
                    .find_all_with_meta(text.as_bytes())
                    .iter()
                    .map(|m| m.span.clone())
                    .collect::<Vec<_>>()
            };
            assert_eq!(spans(lemma), vec![0..lemma.len()], "{query}");
            for form in forms {
                if query.starts_with(tag) {
                    assert!(spans(form).is_empty(), "{query} {form}");
                } else {
                    assert_eq!(spans(form), vec![0..form.len()], "{query} {form}");
                }
            }
            // 불필요한 으를 삽입한 형태를 활용으로 반환하지 않는다.
            assert!(spans(malformed).is_empty(), "{query} {malformed}");
        }
    }
}

#[test]
fn full_pos_smart_predicate_plan_preserves_a_same_pos_homograph_union() {
    for query in ["걷다", "걸다"] {
        let matcher = compile_with_full_pos(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                ..CompileOptions::default()
            },
        );

        assert!(
            matcher
                .find_at_with_meta("전화를 걸었어.".as_bytes(), 0)
                .is_some(),
            "compiled {query} plan rejected the shared homographic form"
        );
    }
}

#[test]
fn contracted_aoeo_program_consumes_a_proven_auxiliary_sequence() {
    let matcher = compile_with_full_pos(
        "빼다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );

    assert!(
        matcher
            .find_at_with_meta("빼놓을 수 없다.".as_bytes(), 0)
            .is_some()
    );
    assert!(
        matcher
            .find_at_with_meta("빼문서는 없다.".as_bytes(), 0)
            .is_none()
    );

    let contracted = compile_with_full_pos(
        "비추다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    assert!(
        contracted
            .find_at_with_meta("매출액에 비춰볼 때.".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn contracted_negative_preserves_the_derivational_boundary() {
    let matcher = compile_with_full_pos_and_resource(
        "하다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("얘기", "NNG"),
            component_entry("연구", "NNG"),
            component_entry("했", "XSV+EP"),
            component_entry("했", "VV+EP"),
            component_entry("잖아요", "EF"),
        ]),
    );
    for noun in ["얘기", "연구"] {
        let left = format!("{noun}했잖아요. {noun}를 ");
        let right = "했잖아요";
        for (prefix, verb) in [
            (left.clone(), right.to_owned()),
            (left.nfd().collect(), right.nfd().collect()),
        ] {
            let text = format!("{prefix}{verb}");
            let hits = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(
                hits.iter().map(|m| m.span.clone()).collect::<Vec<_>>(),
                vec![prefix.len()..text.len()],
                "{text}"
            );
        }
    }
}

fn check_predicate_words(cases: &[(&str, &str)]) {
    for &(lemma, form) in cases {
        let matcher = compile_with_full_pos(
            lemma,
            CompileOptions {
                boundary: BoundaryPolicy::Smart,
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
        );
        let first = form.chars().next().unwrap().len_utf8();
        let mixed = format!(
            "{}{}",
            &form[..first],
            form[first..].nfd().collect::<String>()
        );
        for word in [form.to_owned(), form.nfd().collect(), mixed] {
            let text = format!("😀 {word}.😀");
            let hits = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(
                hits.into_iter().map(|m| m.span).collect::<Vec<_>>(),
                vec!["😀 ".len()..text.len() - ".😀".len()],
                "{lemma} {text}"
            );
        }
    }
}

#[test]
fn concessive_and_nominalizer_particles_require_a_verified_right_boundary() {
    for (lemma, word) in [
        ("먹다", "먹더라도"),
        ("읽다", "읽더라도"),
        ("듣다", "듣기만으로도"),
        ("v:잡다", "잡기로도"),
    ] {
        let matcher = compile_with_full_pos(
            lemma,
            CompileOptions {
                boundary: BoundaryPolicy::Smart,
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
        );
        for tail in ["지갑", "A", "1", "_"] {
            let text = format!("{word}{tail}");
            assert!(
                matcher.find_all_with_meta(text.as_bytes()).is_empty(),
                "{text}"
            );
        }
        for tail in ["", "요"] {
            let text = format!("{word}{tail}");
            assert_eq!(
                matcher
                    .find_at_with_meta(text.as_bytes(), 0)
                    .map(|m| m.span),
                Some(0..word.len()),
                "{text}"
            );
        }
    }
}

#[test]
fn copula_preserves_a_compound_final_noun() {
    let resource = component_resource_from_entries([
        component_entry("시민", "NNG"),
        component_entry("지배", "NNG"),
        component_entry("계급", "NNG"),
        component_entry("이", "JKS"),
        component_entry("이", "VCP"),
        component_entry("었", "EP"),
        component_entry("다", "EF"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "n:계급",
        CompileOptions {
            boundary: BoundaryPolicy::Smart,
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        },
        resource,
    );
    for text in [
        "시민계급이었다",
        "시민계급이었었다",
        "시민계급이다",
        "지배계급이다",
        "지배계급이고",
        "지배계급이므로",
        "지배계급이랬자",
    ] {
        for (input, noun) in [
            (text.to_owned(), "계급".to_owned()),
            (text.nfd().collect(), "계급".nfd().collect()),
        ] {
            let start = input.find(&noun).unwrap();
            let hits = matcher.find_all_with_meta(input.as_bytes());
            assert_eq!(
                hits.into_iter().map(|hit| hit.span).collect::<Vec<_>>(),
                vec![start..start + noun.len()],
                "{input}"
            );
        }
    }
    for (text, expected) in [
        ("시민계급뿐이었다", "계급뿐"),
        ("지배계급뿐이다", "계급뿐"),
        ("시민계급까지다", "계급까지"),
        ("지배계급들이다", "계급들"),
        ("시민계급만이었다", "계급만"),
        ("지배계급뿐만이다", "계급뿐만"),
    ] {
        for (input, returned) in [
            (text.to_owned(), expected.to_owned()),
            (text.nfd().collect(), expected.nfd().collect()),
        ] {
            let start = input.find(&returned).unwrap();
            let hits = matcher.find_all_with_meta(input.as_bytes());
            assert_eq!(
                hits.into_iter().map(|hit| hit.span).collect::<Vec<_>>(),
                vec![start..start + returned.len()],
                "{input}"
            );
        }
    }
    let input = "지배계급이";
    let hits = matcher.find_all_with_meta(input.as_bytes());
    assert_eq!(
        hits.into_iter().map(|hit| hit.span).collect::<Vec<_>>(),
        vec!["지배".len()..input.len()]
    );
    // 미완성 과거와 조사 이형태 오류는 명사 뒤를 완성하지 않는다.
    for input in [
        "지배계급이었",
        "지배계급가",
        "시민계급뿐이었",
        "시민계급뿐였다",
    ] {
        assert!(
            matcher.find_all_with_meta(input.as_bytes()).is_empty(),
            "{input}"
        );
    }
}

#[test]
fn past_prefinal_requires_a_stem_after_nominals() {
    for (query, noun) in [("n:학생", "학생"), ("n:사람", "사람"), ("n:것", "것")] {
        let matcher = compile_with_full_pos(
            query,
            CompileOptions {
                boundary: BoundaryPolicy::Smart,
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
        );
        for (tail, expected) in [
            ("이었는데도", Some(noun)),
            ("이었었다", Some(noun)),
            ("이었는대에도", None),
            ("이였었다", None),
            ("이었는데도지갑", None),
            ("이었다A", None),
        ] {
            for (host, suffix) in [
                (noun.to_string(), tail.to_string()),
                (noun.nfd().collect(), tail.nfd().collect()),
                (noun.to_string(), tail.nfd().collect()),
            ] {
                let text = format!("{host}{suffix}");
                let hits = matcher
                    .find_all_with_meta(text.as_bytes())
                    .into_iter()
                    .map(|m| m.span)
                    .collect::<Vec<_>>();
                assert_eq!(
                    hits,
                    expected
                        .map(|_| 0..host.len())
                        .into_iter()
                        .collect::<Vec<_>>(),
                    "{query} {text}"
                );
            }
        }
        for tail in ["이", "이만", "이까지"] {
            let text = format!("{noun}{tail}");
            assert_eq!(
                matcher
                    .find_at_with_meta(text.as_bytes(), 0)
                    .map(|m| m.span),
                Some(0..text.len()),
                "{query} {text}"
            );
        }
    }
}

#[test]
fn necessity_licenses_final_emphasis_outside_the_predicate() {
    for (query, predicate) in [
        ("v:올라가다", "올라가야만"),
        ("v:읽다", "읽어야만"),
        ("듣다", "들어야만"),
        ("가다", "가셔야만"),
    ] {
        let matcher = compile_with_full_pos(
            query,
            CompileOptions {
                boundary: BoundaryPolicy::Smart,
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
        );
        for (form, particle) in [
            (predicate.to_owned(), "이"),
            (predicate.nfd().collect(), "이"),
            (predicate.to_owned(), "이"),
        ] {
            let text = format!("😀 {form}{particle}.");
            assert_eq!(
                matcher
                    .find_all_with_meta(text.as_bytes())
                    .into_iter()
                    .map(|m| m.span)
                    .collect::<Vec<_>>(),
                vec!["😀 ".len().."😀 ".len() + form.len()],
                "{query} {text}"
            );
        }
        for tail in ["이름", "가", "이1", "만"] {
            let word = format!("{predicate}{tail}");
            assert!(
                matcher.find_all_with_meta(word.as_bytes()).is_empty(),
                "{query} {word}"
            );
        }
    }
}

#[test]
fn honorific_necessity_and_contracted_negative() {
    check_predicate_words(&[
        ("가다", "가셔야"),
        ("먹다", "먹으시어야"),
        ("듣다", "들으셔야"),
        ("만들다", "만드셔야"),
        ("가다", "가셨잖아요"),
        ("먹다", "먹으셨잖아"),
        ("가다", "가시었잖아요"),
        ("좋다", "좋으셨겠잖아요"),
        ("만들다", "만드셨잖아요"),
        ("가다", "가셔야지"),
        ("가다", "가셔야죠"),
        ("가다", "가셔야겠어요"),
    ]);
}

#[test]
fn contracted_declarative_adnominals_follow_the_predicate_class() {
    check_predicate_words(&[
        ("v:만들다", "만든단"),
        ("aux:지다", "진단"),
        ("가다", "간단"),
        ("먹다", "먹는단"),
        ("읽다", "읽는단"),
        ("좋다", "좋단"),
        ("v:있다", "있단"),
        // The connective contraction of 다가는 is valid even without 는.
        ("먹다", "먹단"),
        ("먹다", "먹으신단"),
        ("좋다", "좋으시단"),
        ("가다", "갔단"),
        ("가다", "가겠단"),
        ("가다", "간단다"),
        ("먹다", "먹는단다"),
        ("좋다", "좋단다"),
    ]);
    // Wrong allomorphs and a continued token must not yield partial hits.
    for (query, invalid) in [
        ("v:만들다", "만들는단"),
        ("좋다", "좋는단"),
        ("v:만들다", "만드단"),
        ("v:만들다", "만든단어"),
    ] {
        let matcher = compile_with_full_pos(query, CompileOptions::default());
        assert!(
            matcher.find_all_with_meta(invalid.as_bytes()).is_empty(),
            "{query} {invalid}"
        );
    }
    // The independent present adnominal 먹는 can precede the noun 단어.
    let matcher = compile_with_full_pos("먹다", CompileOptions::default());
    let hits = matcher.find_all_with_meta("먹는단어".as_bytes());
    assert_eq!(
        hits.into_iter().map(|hit| hit.span).collect::<Vec<_>>(),
        vec![0.."먹는".len()]
    );
}

#[test]
fn declarative_following_endings() {
    check_predicate_words(&[
        ("가다", "간다든지"),
        ("만들다", "만든다든가"),
        ("먹다", "먹으신다든지"),
        ("가다", "갔다지만"),
        ("먹다", "먹었다는지"),
        ("가다", "갔다는데"),
        ("먹다", "먹겠다더니"),
        ("가다", "갔다는데도"),
        ("먹다", "먹는다는데야"),
        ("가다", "갔다는데요"),
        ("v:안다", "안고서까지"),
        ("먹다", "먹고서까지"),
        ("먹다", "먹으시고서까지"),
        ("두다", "두고서만"),
        ("먹다", "먹고서만"),
        ("읽다", "읽으시고서만"),
        ("두다", "두고서라도"),
        ("읽다", "읽으시고서라도"),
        ("먹다", "먹고서부터"),
        ("가다", "가시고서부터"),
        ("두다", "두고서만은"),
        ("먹다", "먹고서만도"),
        ("가다", "가시고서부터는"),
        ("읽다", "읽으시고서부터도"),
        ("두다", "두고서까지는"),
        ("먹다", "먹고서까지도"),
        ("먹다", "먹던가는"),
        ("읽다", "읽으시던가를"),
        ("먹다", "먹었던가에"),
        ("먹다", "먹었던가에도"),
        ("v:있다", "있었던가는"),
    ]);
}

#[test]
fn connective_before_a_particle_checks_the_normalized_tail() {
    let resource = component_resource_from_entries([
        component_entry("두", "VV"),
        component_entry("먹", "VV"),
        component_entry("고", "EC"),
        component_entry("고서", "EC"),
        component_entry("라도", "JX"),
        component_entry("부터", "JX"),
        component_entry("만", "JX"),
        component_entry("도", "JX"),
        component_entry("까지", "JX"),
    ]);
    for lemma in ["두다", "먹다"] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                boundary: BoundaryPolicy::Smart,
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let stem = lemma.strip_suffix('다').unwrap();
        for tail in [
            "서만A",
            "서만_1",
            "서도2",
            "서까지가방",
            "서라도A",
            "서부터_1",
        ] {
            let text = format!("{stem}고{tail}");
            let mixed = format!("{stem}고{}", tail.nfd().collect::<String>());
            for word in [text.clone(), text.nfd().collect(), mixed] {
                assert!(
                    matcher.find_all_with_meta(word.as_bytes()).is_empty(),
                    "{word}"
                );
            }
        }
    }
}

#[test]
fn declarative_link_requires_a_boundary() {
    let matcher = compile_with_full_pos("가다", CompileOptions::default());
    for base in ["간다든지", "가신다지만", "갔다기에"] {
        for tail in ["A", "_1", "1", "가방"] {
            let text = format!("{base}{tail}");
            for word in [text.clone(), text.nfd().collect()] {
                assert!(
                    matcher.find_all_with_meta(word.as_bytes()).is_empty(),
                    "{word}"
                );
            }
        }
    }
}

#[test]
fn honorific_ending_requires_a_boundary() {
    for (lemma, base) in [("만들다", "만드"), ("가다", "가"), ("먹다", "먹으")] {
        let matcher = compile_with_full_pos(lemma, CompileOptions::default());
        for tail in [
            "셔야A",
            "셔야_1",
            "셔야지갑",
            "셨잖아요A",
            "셨잖아_1",
            "셨잖",
            "셨잖잖아",
        ] {
            let word = format!("{base}{tail}");
            for text in [word.clone(), word.nfd().collect()] {
                assert!(
                    matcher.find_all_with_meta(text.as_bytes()).is_empty(),
                    "{lemma} {text}"
                );
            }
        }
    }
}

#[test]
fn contracted_negative_and_additive_consume_the_complete_ending() {
    for (lemma, form, valid) in [
        ("가다", "가시어", true),
        ("가다", "가셔", true),
        ("먹다", "먹으셔", true),
        ("먹다", "먹으시어", true),
        ("듣다", "들으셔", true),
        ("먹다", "먹셔", false),
        ("먹다", "먹으셔가방", false),
        ("먹다", "먹잖아요", true),
        ("걷다", "걷잖아", true),
        ("듣다", "듣잖아요", true),
        ("가다", "가시잖아요", true),
        ("먹다", "먹으시잖아", true),
        ("먹다", "먹겠잖아요", true),
        ("좋다", "좋잖아", true),
        ("먹다", "먹고서도", true),
        ("가다", "가시고서도", true),
        ("먹다", "먹잖", false),
        ("먹다", "먹잖가방", false),
        ("좋다", "좋고서도", false),
    ] {
        let matcher = compile_with_full_pos(
            lemma,
            CompileOptions {
                boundary: BoundaryPolicy::Smart,
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
        );
        for word in [form.to_owned(), form.nfd().collect()] {
            let text = format!("😀 {word}.");
            let spans = matcher
                .find_all_with_meta(text.as_bytes())
                .into_iter()
                .map(|m| m.span)
                .collect::<Vec<_>>();
            let expected = "😀 ".len()..text.len() - 1;
            if valid {
                assert_eq!(spans, vec![expected], "{lemma} {text}");
            } else {
                assert!(!spans.contains(&expected), "{lemma} {text}");
            }
        }
    }
}

#[test]
fn past_contracted_negative_requires_a_complete_inflection() {
    for (lemma, stem, tail) in [
        ("드리다", "드렸", "잖아요"),
        ("걷다", "걸었", "잖소"),
        ("걸다", "걸었", "잖소"),
        ("먹다", "먹었", "잖아"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                boundary: BoundaryPolicy::Smart,
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            component_resource_from_entries([
                component_entry(stem, "VV+EP"),
                component_entry(tail, "EF"),
            ]),
        );
        for (ending, valid) in [(tail, true), ("잖가방", false), ("잖", false)] {
            let word = format!("{stem}{ending}");
            for text in [word.clone(), word.nfd().collect()] {
                let hit = matcher.find_at_with_meta(text.as_bytes(), 0);
                assert_eq!(
                    hit.map(|m| m.span),
                    valid.then_some(0..text.len()),
                    "{lemma} {text}"
                );
            }
        }
    }
}

#[test]
fn attached_auxiliary_span_survives_an_independent_nominal_analysis() {
    let mut differences = Vec::new();
    for (lemma, host, tail, tail_pos, token) in [
        ("빼다", "빼", "놓을", "VX+ETM", "빼놓을"),
        ("보다", "봐", "버렸던", "VX+EP+ETM", "봐버렸던"),
        ("쓰다", "써", "두었겠다", "VX+EP+EP+EF", "써두었겠다"),
        ("하다", "해", "보세요", "VX+EP+EF", "해보세요"),
        ("보다", "봐", "줬다", "VX+EP+EF", "봐줬다"),
        ("쓰다", "써", "두었다", "VX+EP+EF", "써두었다"),
    ] {
        for boundary in [BoundaryPolicy::Any, BoundaryPolicy::Smart] {
            let options = CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                boundary,
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            };
            for nominal in [false, true] {
                let entries = [
                    Some(component_entry(host, "VV+EC")),
                    Some(component_entry(tail, tail_pos)),
                    nominal.then(|| component_entry(token, "NNG")),
                ];
                let resource = component_resource_from_entries(entries.into_iter().flatten());
                let matcher = if boundary == BoundaryPolicy::Any {
                    compile_embedded_with_resource(lemma, options.clone(), resource)
                } else {
                    compile_with_full_pos_and_resource(lemma, options.clone(), resource)
                };
                let decomposed: String = token.nfd().collect();
                for surface in [token, decomposed.as_str()] {
                    let span = matcher
                        .find_at_with_meta(surface.as_bytes(), 0)
                        .map(|m| m.span);
                    if span != Some(0..surface.len()) {
                        differences.push((lemma, token, boundary, nominal, span));
                    }
                }
            }
        }
    }
    assert!(differences.is_empty(), "{differences:?}");
}

#[test]
fn generated_predicate_branch_consumes_a_complete_source_ending_path() {
    let matcher = compile_with_full_pos(
        "오다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );

    for text in [
        "눈이 왔으니까.",
        "오래전부터 왔었다.",
        "그가 왔다는 말이다.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "complete source ending path was rejected for {text}"
        );
    }
    assert!(
        matcher
            .find_at_with_meta("문서에는 왔다를 적었다.".as_bytes(), 0)
            .is_none()
    );
    assert!(
        matcher
            .find_at_with_meta("친구가 먼저 들어왔었다.".as_bytes(), 0)
            .is_none()
    );

    let prefix = compile_with_full_pos(
        "말다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    assert!(
        prefix
            .find_at_with_meta("만들려 한다.".as_bytes(), 0)
            .is_none()
    );

    let other_pos = compile_with_full_pos(
        "하다",
        CompileOptions {
            global_pos: Some(CoarsePos::Adjective),
            ..CompileOptions::default()
        },
    );
    assert!(
        other_pos
            .find_at_with_meta("겨울이 없을 거라고 한다.".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn geon_connective_keeps_its_range_when_a_whole_nominal_competes() {
    let resource = component_resource_from_entries([
        component_entry("물건", "NNG"),
        component_entry("비싼", "VA+ETM"),
        component_entry("사건", "NNG"),
        component_entry("말", "VV"),
        component_entry("말", "NNG"),
        component_entry("건", "JX"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Verb),
        ..CompileOptions::default()
    };
    let bite = compile_with_full_pos_and_resource("물다", options.clone(), Arc::clone(&resource));
    for (text, span) in [
        ("비싼 물건 하나를 샀다.", 7..13),
        ("개가 물건 말건 상관없다.", 7..13),
    ] {
        assert_eq!(
            bite.find_at_with_meta(text.as_bytes(), 0).unwrap().span,
            span,
            "{text}"
        );
    }
    let buy = compile_with_full_pos_and_resource("사다", options, resource);
    assert!(
        buy.find_at_with_meta("네가 사건 말건 상관없어.".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn automatic_adverb_preserves_lexical_and_grammatical_boundaries() {
    for (query, text) in [
        ("무던", "무던한"),
        ("벙실", "벙실거리며"),
        ("벙싯", "벙싯대는"),
        ("볼그레", "볼그레하니"),
        ("볼그스레", "볼그스레하면"),
        ("몽클몽클", "몽클몽클한"),
        ("반송반송", "반송반송하니"),
        ("배주룩", "배주룩한"),
        ("배쭈룩", "배쭈룩하니"),
        ("뚜렛뚜렛", "뚜렛뚜렛했다"),
        ("뜰먹뜰먹", "뜰먹뜰먹했다"),
        ("그릇", "그릇된"),
        ("삐삐", "삐삐대는"),
        ("삐걱", "삐걱거렸다"),
        ("산들", "산들거렸다"),
        ("삼박", "삼박였다"),
        ("삼빡", "삼빡였다"),
        ("깜박", "깜박이는"),
        ("깜빡", "깜빡였다"),
        ("딸싹", "딸싹여서"),
        ("뒤뚱", "뒤뚱였다"),
        ("섬뜩", "섬뜩한"),
        ("서걱", "서걱거렸다"),
        ("샤방샤방", "샤방샤방한"),
        ("성글", "성글거렸다"),
        ("성글", "성글댔다"),
        ("숙덕숙덕", "숙덕숙덕했다"),
        ("스르렁", "스르렁거렸다"),
        ("스르륵", "스르륵거렸다"),
        ("시끌벅적", "시끌벅적댔다"),
        ("시큼시큼", "시큼시큼한"),
        ("실룩", "실룩거렸다"),
        ("싱글벙글", "싱글벙글거리며"),
        ("쌈박", "쌈박이는"),
        ("쌈빡", "쌈빡였다"),
        ("쌕쌕", "쌕쌕거리며"),
        ("쌜기죽", "쌜기죽대더니"),
        ("쑤군쑤군", "쑤군쑤군하며"),
        ("쑥덕쑥덕", "쑥덕쑥덕해서"),
        ("쓰르륵", "쓰르륵거렸다"),
        ("안", "안되는"),
        ("앙앙", "앙앙거렸다"),
        ("앵앵", "앵앵대며"),
        ("어찌", "어찌할"),
        ("어물쩍", "어물쩍거렸다"),
        ("어석", "어석거리며"),
        ("어둑어둑", "어둑어둑한"),
        ("어슴푸레", "어슴푸레한"),
        ("얼씬", "얼씬거렸다"),
        ("엄벙덤벙", "엄벙덤벙해서"),
        ("와당탕", "와당탕거렸다"),
        ("와삭", "와삭이는"),
        ("왁달박달", "왁달박달한"),
        ("왈왈", "왈왈하는"),
        ("왈칵", "왈칵거렸다"),
        ("왱그랑", "왱그랑거림을"),
        ("우두둑", "우두둑이는"),
        ("우둘투둘", "우둘투둘한"),
        ("우렁우렁", "우렁우렁하는"),
        ("우지끈", "우지끈거렸다"),
        ("우묵", "우묵한"),
        ("울근불근", "울근불근하는"),
        ("울뚝울뚝", "울뚝울뚝한"),
        ("울컥", "울컥댔다"),
        ("움실움실", "움실움실했다"),
        ("움죽", "움죽거렸다"),
        ("움푹", "움푹한"),
        ("웍저그르르", "웍저그르르하는"),
        ("웽그렁", "웽그렁댔다"),
        ("윙윙", "윙윙거렸다"),
        ("으쓱", "으쓱하는"),
        ("으슴푸레", "으슴푸레한"),
        ("으스스", "으스스한"),
        ("우중충", "우중충한"),
        ("아르렁", "아르렁거리는"),
        ("왈카당", "왈카당댔다"),
        ("움씰", "움씰거렸다"),
        ("잘팍잘팍", "잘팍잘팍하는"),
        ("시물시물", "시물시물하는"),
        ("싱둥싱둥", "싱둥싱둥한"),
        ("쏘삭쏘삭", "쏘삭쏘삭하는"),
        ("잘팍", "잘팍였다"),
        ("철떡", "철떡였다"),
        ("참방", "참방였다"),
        ("일렁일렁", "일렁일렁한다"),
        ("고리", "고리되는"),
        ("고리", "고리하면서"),
        ("다", "다했다"),
        ("더", "더하면"),
        ("덜", "덜하다"),
        ("깍", "깍했다"),
        ("끽", "끽했다"),
        ("띵", "띵하다"),
    ] {
        let matcher = compile_embedded_with_component(query, CompileOptions::default());
        let hit = matcher.find_at_with_meta(text.as_bytes(), 0).expect(text);
        assert_eq!(hit.span, 0..query.len(), "{text}");
    }
    // 동사 이다와 서술격 조사 이-가 겹치면 긴 어절을 반환하고 부사 핵심을 보존한다.
    for base in ["잘팍", "철떡"] {
        let matcher = compile_embedded_with_component(base, CompileOptions::default());
        for ending in ["이다", "이고"] {
            let text = format!("{base}{ending}");
            let hit = matcher.find_at_with_meta(text.as_bytes(), 0).unwrap();
            assert_eq!(hit.span, 0..text.len(), "{text}");
            assert_eq!(hit.atoms[0].core, 0..base.len(), "{text}");
        }
    }
    let pager = compile_embedded_with_component("삐삐", CompileOptions::default());
    for text in ["삐삐를", "삐삐가", "삐삐하고"] {
        let hit = pager.find_at_with_meta(text.as_bytes(), 0).expect(text);
        assert_eq!(hit.span, 0..text.len(), "{text}");
        assert_eq!(hit.atoms[0].core, 0.."삐삐".len(), "{text}");
    }
    for (query, text) in [
        ("다", "먹었다"),
        ("다", "간다"),
        ("다", "예쁘다"),
        ("이", "사람이"),
        ("은", "오늘은"),
        ("가", "학교가"),
        ("무던", "무던거리며"),
        ("무던", "무던한뒤엉킴"),
        ("아르렁", "아르렁거렸"),
        ("왈카당", "왈카당댔"),
        ("으스스", "으스스한사람"),
        ("잘팍", "잘팍였"),
        ("철떡", "철떡였"),
        ("쏘삭쏘삭", "쏘삭쏘삭하는사람"),
    ] {
        let matcher = compile_embedded_with_component(query, CompileOptions::default());
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "{query} {text}"
        );
    }
}

#[test]
fn attested_adverb_starts_a_complete_derived_predicate() {
    for (base, suffix, ending) in [
        ("개웃", "거리", "거리며"),
        ("갸우뚱", "거리", "거렸다"),
        ("갸웃", "거리", "거린다"),
        ("갸웃", "대", "댔다"),
        ("갸웃", "대", "대"),
        ("갸웃", "하", "하고"),
        ("갸웃", "거리", "거리기도"),
        ("겅둥", "대", "댐을"),
        ("걸걸", "거리", "거렸다"),
        ("겅중", "거리", "거리는"),
        ("계속", "하", "하는"),
        ("고리", "되", "됐다"),
        ("고리", "하", "하면서"),
        ("고만", "하", "하고"),
        ("골골", "거리", "거리는"),
        ("골골", "대", "댔다"),
        ("골골", "하", "하더니"),
        ("곤드레", "하", "하고"),
        ("곱실", "하", "하는"),
        ("구구", "거리", "거리며"),
        ("구구", "대", "대고"),
        ("구물구물", "하", "하고"),
        ("가동가동", "하", "하고"),
        ("거듭", "하", "하고"),
        ("군실군실", "하", "하고"),
        ("굼틀", "거리", "거리는"),
        ("굽신", "거리", "거려"),
        ("굽신", "대", "댔다"),
        ("굽실", "하", "하고"),
        ("그르렁", "거리", "거리는"),
        ("그릇", "되", "된"),
        ("그리", "하", "했다"),
        ("그만", "하", "하고"),
        ("글썽", "거리", "거리며"),
        ("글썽", "대", "댔다"),
        ("긁적긁적", "하", "하고"),
        ("기우뚱", "거리", "거리는"),
        ("기웃", "대", "댔다"),
        ("기연가미연가", "하", "하고"),
        ("까닥", "거리", "거리며"),
        ("까딱", "하", "하면"),
        ("까들까들", "하", "하고"),
        ("까르륵", "거리", "거리며"),
        ("까르륵", "대", "댔다"),
        ("깍", "하", "하고"),
        ("깍둑깍둑", "하", "하고"),
        ("깔깔", "거리", "거리며"),
        ("깜박", "대", "댔다"),
        ("깜박", "이", "이는"),
        ("깜빡", "이", "였다"),
        ("갈쌍", "이", "여"),
        ("떨걱", "이", "이는"),
        ("뜰썩", "이", "여서"),
        ("깜빡", "하", "하고"),
        ("깜짝", "거리", "거리고"),
        ("스르렁", "대", "댔다"),
        ("시큰시큰", "하", "하는"),
        ("시큼시큼", "하", "한"),
        ("식식", "대", "댔다"),
        ("실룩", "거리", "거렸다"),
        ("싱글", "하", "하고"),
        ("싱숭생숭", "하", "한"),
        ("쌈박", "이", "였다"),
        ("쌈빡", "이", "이는"),
        ("쌕쌕", "대", "댔다"),
        ("쌜기죽", "하", "한"),
        ("쌩", "하", "하게"),
        ("쑤군쑤군", "하", "했다"),
        ("쓰렁쓰렁", "하", "한"),
        ("안", "되", "됐다"),
        ("알록달록", "하", "한"),
        ("암만", "하", "해도"),
        ("앙가조촘", "하", "하는"),
        ("앙가조촘", "하", "한"),
        ("애지중지", "하", "하며"),
        ("앵앵", "거리", "거리며"),
        ("언뜻", "대", "댔다"),
        ("얼씬", "거리", "거렸다"),
        ("얼씬", "대", "대며"),
        ("얼씬", "하", "하는"),
        ("얼룩덜룩", "하", "한"),
        ("얼쩡얼쩡", "하", "하며"),
        ("와사삭", "대", "댔다"),
        ("와삭", "이", "이는"),
        ("와삭", "이", "여서"),
        ("왁자지껄", "하", "하는"),
        ("왈왈", "거리", "거렸다"),
        ("왜그르르", "하", "하는"),
        ("요리요리", "되", "되는"),
        ("우글우글", "하", "하는"),
        ("우두둑", "이", "이는"),
        ("우두둑", "이", "여서"),
        ("우르릉", "거리", "거림을"),
        ("우물쩍", "대", "댔다"),
        ("욱", "하", "하는"),
        ("울긋불긋", "하", "한"),
        ("울렁울렁", "하", "하는"),
        ("움찔", "대", "댔다"),
        ("워그르르", "하", "한"),
        ("월등", "하", "한"),
        ("월컥", "거리", "거린다고"),
        ("으드득", "거리", "거림을"),
        ("으쓱으쓱", "하", "한"),
        ("응얼응얼", "하", "하는"),
        ("잉잉", "대", "댔다"),
        ("자끈", "거리", "거렸다"),
        ("잘강", "이", "여서"),
        ("잘록", "하", "한"),
        ("잘못", "되", "됐다"),
        ("잘랑", "이", "이는"),
        ("잘박", "이", "이는"),
        ("잘카닥잘카닥", "하", "한"),
        ("잘방", "대", "댔다"),
        ("저벅", "이", "이는"),
        ("재깍", "거리", "거렸다"),
        ("쟁그랑", "대", "댔다"),
        ("저렁저렁", "하", "한"),
        ("저르렁", "하", "하는"),
        ("절뚝절뚝", "하", "하는"),
        ("절커덕", "거리", "거렸다"),
        ("절절", "대", "댔다"),
        ("절퍽", "이", "이는"),
        ("점벙", "이", "여서"),
        ("주억", "이", "이는"),
        ("젱그렁", "거리", "거렸다"),
        ("조리", "되", "되는"),
        ("좀", "하", "한"),
        ("준득준득", "하", "하는"),
        ("줄깃줄깃", "하", "한"),
        ("줄줄", "대", "댔다"),
        ("지끈", "거리", "거렸다"),
        ("지분지분", "하", "하는"),
        ("지저지저", "하", "하는"),
        ("직직", "대", "댔다"),
        ("지척지척", "하", "하는"),
        ("진둥한둥", "하", "하는"),
        ("진득진득", "하", "하는"),
        ("질금", "거리", "거렸다"),
        ("질룩질룩", "하", "한"),
        ("질질", "대", "댔다"),
        ("질척질척", "하", "하는"),
        ("징글징글", "하", "한"),
        ("짤깡", "거리", "거렸다"),
        ("짜랑", "대", "댔다"),
        ("짝자글", "하", "한"),
        ("짤깍", "하", "하는"),
        ("짤각", "이", "이는"),
        ("짤깍", "이", "였다"),
        ("짜박", "이", "이어"),
        ("짤강", "이", "여서"),
        ("짤깡", "이", "이는"),
        ("짤끔", "거리", "거렸다"),
        ("짤록", "하", "한"),
        ("짤칵", "이", "였다"),
        ("짤캉", "이", "이는"),
        ("짹짹", "대", "댔다"),
        ("쨍쨍", "하", "하는"),
        ("쩌릿쩌릿", "하", "한"),
        ("쩌벅", "이", "여서"),
        ("쩍쩍", "거리", "거렸다"),
        ("쩔거덕", "거리", "거렸다"),
        ("쩔걱", "이", "이는"),
        ("쩔그럭", "대", "댔다"),
        ("쩔꺽", "이", "였다"),
        ("쩔뚝쩔뚝", "하", "하는"),
        ("쩔렁", "이", "여서"),
        ("쩔쩔", "대", "댔다"),
        ("쩔컹", "이", "이어"),
        ("쩝쩝", "거리", "거렸다"),
        ("쩡쩡", "하", "한"),
        ("쪼르륵", "대", "댔다"),
        ("쫄깃쫄깃", "하", "한"),
        ("쫑쫑", "하", "하는"),
        ("쫘르륵", "거리", "거렸다"),
        ("쭈글쭈글", "하", "한"),
        ("쭈뼛쭈뼛", "하", "하는"),
        ("쭈절쭈절", "하", "하는"),
        ("쭉쭉", "거리", "거렸다"),
        ("쭐쭐", "대", "댔다"),
        ("쯧쯧", "대", "댔다"),
        ("찌걱", "거리", "거렸다"),
        ("찌르르", "하", "한"),
        ("찔뚝찔뚝", "하", "하는"),
        ("찝쩍찝쩍", "하", "하는"),
        ("찡찡", "하", "하는"),
        ("차곡차곡", "하", "한"),
        ("차근차근", "하", "하는"),
        ("차랑", "거리", "거렸다"),
        ("찰각", "이", "이는"),
        ("찰딱", "이", "였다"),
        ("찰랑", "하", "한"),
        ("찰랑", "하", "하는"),
        ("찰싹", "대", "댔다"),
        ("찰칵", "이", "이는"),
        ("찰캉", "이", "였다"),
        ("찰팍", "이", "여서"),
        ("참방참방", "하", "하는"),
        ("처렁", "거리", "거렸다"),
        ("철거덕", "대", "댔다"),
        ("철걱", "이", "이는"),
        ("철럼철럼", "하", "하는"),
        ("철렁", "하", "하는"),
        ("철벅", "하", "하는"),
        ("철썩", "거리", "거렸다"),
        ("철커덕", "거리", "거렸다"),
        ("철컥", "이", "였다"),
        ("철컹", "이", "이는"),
        ("철퍼덕", "거리", "거렸다"),
        ("출렁", "대", "댔다"),
        ("치근치근", "하", "하는"),
        ("치렁치렁", "하", "하는"),
        ("칠렁칠렁", "하", "하는"),
        ("캴캴", "대", "댔다"),
        ("컁컁", "하", "하는"),
        ("컥컥", "거리", "거렸다"),
        ("컹컹", "하", "하는"),
        ("코랑코랑", "하", "하는"),
        ("콜랑", "이", "였다"),
        ("쾅쾅", "대", "댔다"),
        ("쿨렁", "하", "하는"),
        ("쿵적적", "거리", "거렸다"),
        ("탈칵", "이", "이는"),
        ("쿵적쿵", "거리", "거렸다"),
        ("타닥타닥", "하", "하는"),
        ("탈락", "대", "댔다"),
        ("탈박탈박", "하", "하는"),
        ("털벅", "이", "였다"),
        ("털컹", "이", "이는"),
        ("탈방", "거리", "거렸다"),
        ("탐방", "대", "댔다"),
        ("터벅터벅", "하", "하는"),
        ("털썩털썩", "하", "하는"),
        ("파닥", "이", "였다"),
        ("팔락", "이", "이는"),
        ("털커덩", "거리", "거렸다"),
        ("털털", "하", "하는"),
        ("토닥토닥", "하", "하는"),
        ("톡톡", "대", "댔다"),
        ("퉤", "하", "하고"),
        ("퍼떡", "이", "였다"),
        ("폴락", "이", "이는"),
        ("티격태격", "하", "하는"),
        ("파사삭", "거리", "거렸다"),
        ("팔랑", "대", "댔다"),
        ("팔딱", "이", "였다"),
        ("풀떡", "이", "였다"),
        ("휘적", "이", "여서"),
        ("팡팡", "거리", "거렸다"),
        ("퍼떡", "대", "댔다"),
        ("펄럭", "하", "하는"),
        ("펄떡", "이", "였다"),
        ("꼴짝", "이", "여서"),
        ("희뜩", "이", "이는"),
        ("포닥", "거리", "거렸다"),
        ("폴락", "대", "댔다"),
        ("퐁퐁", "하", "하는"),
        ("폴짝", "이", "였다"),
        ("출렁", "이", "여서"),
        ("끔벅", "이", "이는"),
        ("푸다닥", "거리", "거렸다"),
        ("풀렁", "대", "댔다"),
        ("풀썩", "하", "하는"),
        ("펄럭", "이", "였다"),
        ("홀짝", "이", "여서"),
        ("헐레벌떡", "이", "이는"),
        ("한갓", "되", "된"),
        ("한갓", "되", "되게"),
        ("허겁지겁", "하", "하는"),
        ("호리호리", "하", "한"),
        ("호로록", "거리", "거렸다"),
        ("홀깍", "대", "댔다"),
        ("홀딱", "거리", "거렸다"),
        ("화들짝", "하", "하는"),
        ("후리후리", "하", "한"),
        ("후룩", "대", "댔다"),
        ("흐지부지", "되", "됐다"),
        ("흠칫", "하", "하는"),
        ("희끗", "하", "한"),
        ("힐끔", "거리", "거렸다"),
        ("힝힝", "대", "댔다"),
        ("살랑", "이", "였다"),
        ("어물쩍", "이", "였다"),
        ("사각", "이", "였다"),
        ("쌔근팔딱", "이", "였다"),
        ("쓰륵", "거리", "거렸다"),
        ("아기작아기작", "하", "하는"),
        ("슴벅", "이", "였다"),
        ("곰작", "이", "였다"),
        ("엉기적엉기적", "하", "하는"),
        ("오도당", "대", "댔다"),
        ("와당와당", "하", "하는"),
        ("번쩍", "이", "였다"),
        ("풍성풍성", "하", "한"),
        ("하늘하늘", "하", "하는"),
        ("할긋", "거리", "거렸다"),
        ("할기족", "대", "댔다"),
        ("깜짝", "이", "였다"),
        ("달랑", "이", "이는"),
        ("함께", "하", "했다"),
        ("해발쪽", "하", "하는"),
        ("핼끔", "거리", "거렸다"),
        ("깡충", "거리", "거리며"),
        ("깽깽", "대", "대고"),
        ("꺼벅", "대", "대며"),
        ("꼬꼬댁", "거리", "거리고"),
        ("꼬르륵", "하", "하고"),
        ("꼼지락", "거리", "거리며"),
        ("꽥꽥", "대", "대고"),
        ("꾸벅", "하", "하고"),
        ("꿀꺽", "거리", "거리고"),
        ("끄덕", "거리", "거렸다"),
        ("끔뻑", "대", "댔다"),
        ("끙끙", "거리", "거림을"),
        ("낄낄", "하", "하고"),
        ("날름", "대", "댔다"),
        ("냠냠", "거리", "거리는"),
        ("널름", "거리", "거려"),
        ("넙죽넙죽", "하", "하고"),
        ("누르락붉으락", "하", "하는"),
        ("눌눌", "하", "하고"),
        ("다", "하", "하고"),
        ("달그락", "거리", "거렸다"),
        ("달리", "하", "했다"),
        ("달싹", "대", "댔다"),
        ("더", "하", "하는"),
        ("덜렁", "거리", "거렸다"),
        ("덜컹", "대", "댔다"),
        ("덤벙", "거리", "거려"),
        ("데굴", "대", "댔다"),
        ("동동", "거리", "거리는"),
        ("두근두근", "하", "하고"),
        ("둥실", "거리", "거리며"),
        ("뒤뚱", "거리", "거려"),
        ("들썩", "하", "하고"),
        ("딱딱", "대", "댔다"),
        ("딸각", "이", "이는"),
        ("딸깍", "이", "여"),
        ("딸카당", "거리", "거려"),
        ("딸랑", "대", "댔다"),
        ("떨꺽", "이", "여서"),
        ("떨렁", "이", "이는"),
        ("똑딱", "이", "여"),
        ("뚝딱", "거리", "거려"),
        ("마주", "하", "하고"),
        ("멍멍", "거리", "거려"),
        ("몽클", "대", "댔다"),
        ("문칮문칮", "하", "하고"),
        ("뭉글", "거리", "거린다"),
        ("미끄덩미끄덩", "하", "하다가"),
        ("바스락", "대", "댔다"),
        ("반짝", "거리", "거려"),
        ("발끈", "하", "하고"),
        ("발발", "거리", "거리는"),
        ("방긋", "하", "하며"),
        ("방실", "거리", "거려"),
        ("배틀", "하", "하고"),
        ("뱅뱅", "하", "하며"),
        ("버석", "거리", "거리는"),
        ("벅적", "대", "댔다"),
        ("번득", "거리", "거렸다"),
        ("번쩍", "거리", "거려"),
        ("벌름", "거리", "거렸다"),
        ("벌벌", "대", "댔다"),
        ("벌쭉", "이", "였다"),
        ("벌쭉", "이", "이는"),
        ("벙긋", "하", "하고"),
        ("보글보글", "하", "하면서"),
        ("복작", "거리", "거려"),
        ("볼록", "이", "였다"),
        ("볼록", "이", "이는"),
        ("부득", "대", "댔다"),
        ("부르릉", "거리", "거리는"),
        ("부스럭", "거리", "거렸다"),
        ("부지지", "하", "하고"),
        ("부직", "하", "하며"),
        ("북적", "거리", "거려"),
        ("북적", "대", "댔다"),
        ("분명", "하", "한"),
        ("불룩", "하", "하는"),
        ("붕붕", "거리", "거렸다"),
        ("비걱", "하", "하고"),
        ("비죽", "대", "대며"),
        ("비쭉", "거리", "거린다"),
        ("비틀", "거리", "거려"),
        ("비틀", "대", "댔다"),
        ("빠끔", "하", "하는"),
        ("빠드등", "거리", "거렸다"),
        ("빠삭", "하", "한"),
        ("빤질빤질", "하", "하고"),
        ("빤짝", "이", "였다"),
        ("빤짝", "이", "이는"),
        ("빨끈", "거리", "거려"),
        ("빨리", "하", "하고"),
        ("빨빨", "대", "댔다"),
        ("빵빵", "거리", "거렸다"),
        ("빼곡", "하", "한"),
        ("빼빼", "하", "하는"),
        ("빽빽", "거리", "거리는"),
        ("뻐금", "하", "한"),
        ("뻐끔", "거리", "거려"),
        ("뻔드르르", "하", "한"),
        ("뻘떡", "대", "댔다"),
        ("뻥긋", "하", "하는"),
        ("뽀글뽀글", "하", "하고"),
        ("뽀송뽀송", "하", "한"),
        ("뽈록", "하", "하는"),
        ("뽕뽕", "하", "하고"),
        ("뿌득", "거리", "거려"),
        ("뿌직", "대", "댔다"),
        ("삐걱", "거리", "거렸다"),
        ("삐꺽", "하", "하고"),
        ("삐뚤삐뚤", "하", "하는"),
        ("삐삐", "대", "대는"),
        ("삐죽", "거리", "거렸다"),
        ("삐쭉", "하", "한"),
        ("사뿐", "하", "한"),
        ("산들", "거리", "거렸다"),
        ("살랑", "대", "댔다"),
        ("살살", "거리", "거리는"),
        ("삼박", "이", "였다"),
        ("삼빡", "이", "였다"),
        ("상긋", "하", "하고"),
        ("샤방샤방", "하", "한"),
        ("서걱", "거리", "거렸다"),
        ("서걱", "대", "댔다"),
        ("설렁", "거리", "거려서"),
        ("설컹설컹", "하", "한다"),
        ("섬뜩", "하", "한"),
        ("섬찟섬찟", "하", "한"),
        ("성글", "거리", "거렸다"),
        ("성글", "대", "댔다"),
        ("소곳소곳", "하", "하는"),
        ("수북수북", "하", "한"),
        ("숙설숙설", "하", "한다"),
        ("꼼짝", "이", "여"),
        ("끄떡", "이", "였다"),
        ("꿈쩍", "이", "이는"),
    ] {
        let stem = format!("{base}{suffix}");
        let resource = component_resource_from_entries([
            component_entry(base, "MAG"),
            component_entry(&stem, "VV"),
            component_entry(suffix, "XSV"),
            component_entry("다", "EF"),
            component_entry("며", "EC"),
            component_entry("고", "EC"),
            component_entry("앞", "NNG"),
        ]);
        let matcher = compile_with_full_pos_and_resource(
            &format!("adv:{base}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        for text in [format!("{stem}다"), format!("{base}{ending}")] {
            for (word, root) in [
                (text.clone(), base.to_owned()),
                (text.nfd().collect(), base.nfd().collect()),
            ] {
                let input = format!("그는 {word}.");
                let start = "그는 ".len();
                let spans = matcher
                    .find_all_with_meta(input.as_bytes())
                    .iter()
                    .map(|m| (m.span.start, m.span.end))
                    .collect::<Vec<_>>();
                // 기본형이 서술격 조사와 겹치면 조사까지 포함한 전체 범위가 유지된다.
                let expected_len = if suffix == "이" && text == format!("{stem}다") {
                    word.len()
                } else {
                    root.len()
                };
                assert_eq!(spans, [(start, start + expected_len)], "{input}");
            }
        }
        if suffix == "이" {
            // 동사와 서술격 조사로 모두 읽히는 연결형은 조사까지 반환한다.
            let linked = format!("{stem}며");
            for word in [linked.clone(), linked.nfd().collect()] {
                let spans = matcher
                    .find_all_with_meta(word.as_bytes())
                    .iter()
                    .map(|m| (m.span.start, m.span.end))
                    .collect::<Vec<_>>();
                assert_eq!(spans, [(0, word.len())], "{word}");
            }
            // 주격 조사가 허용되지 않는 부사 뒤에서 이-만으로 동사 활용을 완성할 수 없다.
            for word in [stem.clone(), stem.nfd().collect(), format!("{base}이")] {
                for input in [word.clone(), format!("그는 {word}.")] {
                    assert!(
                        matcher.find_all_with_meta(input.as_bytes()).is_empty(),
                        "{input}"
                    );
                }
            }
        }
        // 대+어는 대로 줄어 종결할 수 있다. 경계 대조에는 어미가 빠진 과거형을 쓴다.
        for text in [format!("앞{stem}다"), format!("{base}거렸")] {
            assert!(
                matcher.find_all_with_meta(text.as_bytes()).is_empty(),
                "{text}"
            );
        }
    }
}

#[test]
fn derived_determiner_requires_a_complete_modifier() {
    for (base, pos, head, modifier) in [
        ("개괄", "NNG", "설명", true),
        ("강압", "NNG", "수단", true),
        ("개별", "NNG", "면접", true),
        ("즉각", "MAG", "조치", true),
        ("매우", "MAG", "조치", false),
    ] {
        let resource = component_resource_from_entries([
            component_entry(base, pos),
            component_entry("적", "XSN"),
            component_entry("적", "NNB"),
            component_entry("으로", "JKB"),
            component_entry("인", "VCP+ETM"),
            component_entry(head, "NNG"),
        ]);
        let word = format!("{base}적");
        if pos == "MAG" {
            let nominal = compile_with_full_pos_and_resource(
                &format!("n:{base}"),
                CompileOptions::default(),
                Arc::clone(&resource),
            );
            assert!(
                nominal.find_all_with_meta(word.as_bytes()).is_empty(),
                "{word}"
            );
        }
        let matcher = compile_with_full_pos_and_resource(
            &format!("det:{word}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        for text in [word.clone(), word.nfd().collect()] {
            for (tail, expected) in [("", modifier), ("으로", false), ("인", false)] {
                let input = format!("{text}{tail} {head}");
                let spans = matcher
                    .find_all_with_meta(input.as_bytes())
                    .iter()
                    .map(|m| (m.span.start, m.span.end))
                    .collect::<Vec<_>>();
                assert_eq!(
                    spans,
                    if expected {
                        vec![(0, text.len())]
                    } else {
                        vec![]
                    },
                    "{input}"
                );
            }
        }
    }
}

#[test]
fn derived_predicate_checks_the_noun_boundary_before_the_suffix() {
    for (root, left, right, suffix) in [
        ("강본복", "강", "본복", "하"),
        ("재검토", "재", "검토", "하"),
        ("완파", "완", "파", "되"),
    ] {
        let lemma = format!("{root}{suffix}다");
        let resource = component_resource_from_entries([
            component_entry(root, "NNG"),
            component_entry(left, "NNG"),
            component_entry(right, "NNG"),
            component_entry(suffix, "XSV"),
            component_entry("다", "EF"),
            component_entry("니", "EC"),
            MecabSourceMorphologyEntry {
                analysis_type: "Compound".to_owned(),
                ..component_expression_entry(
                    &lemma,
                    "NNG",
                    &format!("{left}/NNG/*+{right}/NNG/*+{suffix}다/NNG/*"),
                )
            },
        ]);
        for derived in [false, true] {
            let mut options = CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            };
            if derived {
                options.expand = ExpandMode::Derivation;
            }
            let matcher = compile_with_full_pos_and_resource(
                &format!("n:{root}"),
                options,
                Arc::clone(&resource),
            );
            for text in [lemma.clone(), format!("{root}{suffix}니")] {
                for (input, base) in [
                    (text.clone(), root.len()),
                    (text.nfd().collect(), root.nfd().collect::<String>().len()),
                ] {
                    let end = if derived { input.len() } else { base };
                    let spans: Vec<_> = matcher
                        .find_all_with_meta(input.as_bytes())
                        .iter()
                        .map(|m| (m.span.start, m.span.end))
                        .collect();
                    assert_eq!(spans, [(0, end)], "{input} derived={derived}");
                }
            }
        }
    }
}

#[test]
fn derived_predicate_root_requires_its_own_nominal_evidence() {
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Noun),
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let resource = component_resource_from_entries([
        component_entry("튼튼", "XR"),
        component_entry("깨끗", "XR"),
        component_entry("진실", "XR"),
        component_entry("진실", "NNG"),
        component_entry("시작", "NNG"),
        component_entry("한", "XSA+ETM"),
        component_entry("한다", "XSV+EF"),
    ]);
    for (query, text, expected) in [
        ("튼튼", "튼튼한", None),
        ("깨끗", "깨끗한", None),
        ("진실", "진실한", Some("진실")),
        ("시작", "시작한다", Some("시작")),
    ] {
        let matcher =
            compile_with_full_pos_and_resource(query, options.clone(), Arc::clone(&resource));
        for (input, expected) in [
            (text.to_owned(), expected.map(|value| value.len())),
            (
                text.nfd().collect(),
                expected.map(|value| value.nfd().collect::<String>().len()),
            ),
        ] {
            assert_eq!(
                matcher
                    .find_at_with_meta(input.as_bytes(), 0)
                    .map(|found| found.span),
                expected.map(|end| 0..end),
                "{query}: {input}"
            );
        }
    }
}

#[test]
fn source_ending_path_composes_split_prefinal_and_nominalizer_particle_edges() {
    let split_prefinal = compile_with_full_pos_and_resource(
        "오다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("왔", "VV+EP"),
            component_entry("었", "EP"),
            component_entry("다", "EF"),
        ]),
    );
    assert!(
        split_prefinal
            .find_at_with_meta("왔었다".as_bytes(), 0)
            .is_some()
    );

    let nominalized = compile_with_full_pos_and_resource(
        "바꾸다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("바꾸", "VV"),
            component_entry("었", "EP"),
            component_entry("음", "ETN"),
            component_entry("을", "JKO"),
        ]),
    );
    assert!(
        nominalized
            .find_at_with_meta("바꾸었음을".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn past_after_gess_uses_eoss_in_a_source_ending_path() {
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Verb),
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let resource = component_resource_from_entries([
        component_entry("닫았", "VV+EP"),
        component_entry("보냈", "VV+EP"),
        component_entry("읽겠", "VV+EP"),
        component_entry("겠", "EP"),
        component_entry("았", "EP"),
        component_entry("였", "EP"),
        component_entry("었", "EP"),
        component_entry("다", "EF"),
    ]);
    for (query, invalid_a, invalid_yeo, valid) in [
        ("닫다", "닫았겠았다", "닫았겠였다", "닫았겠다"),
        ("보내다", "보냈겠았다", "보냈겠였다", "보냈겠다"),
        ("읽다", "읽겠았다", "읽겠였다", "읽겠다"),
    ] {
        let matcher =
            compile_with_full_pos_and_resource(query, options.clone(), Arc::clone(&resource));
        for text in [invalid_a, invalid_yeo, valid] {
            for input in [text.to_owned(), text.nfd().collect()] {
                assert_eq!(
                    matcher
                        .find_at_with_meta(input.as_bytes(), 0)
                        .map(|found| found.span),
                    (text == valid).then_some(0..input.len()),
                    "{query}: {input}"
                );
            }
        }
    }
}

#[test]
fn source_prefinal_tail_checks_the_same_syllable_in_nfc_and_nfd() {
    let resource = component_resource_from_entries([
        component_entry("접", "VV"),
        component_entry("접었", "VV+EP"),
        component_entry("가", "VV"),
        component_entry("갔", "VV+EP"),
        component_entry("었", "EP"),
        component_entry("으시", "EP"),
        component_entry("겠", "EP"),
        component_entry("니", "EF"),
        component_entry("으니까", "EC"),
    ]);
    for (lemma, invalid, valid) in [
        ("접다", "접었으시겠니", "접었으니까"),
        ("가다", "갔으시겠니", "갔으니까"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let text = format!("먼저 ({invalid}). 이미 ({valid}) 확인하자.");
        for (form, expected) in [
            (text.clone(), valid.to_owned()),
            (text.nfd().collect(), valid.nfd().collect()),
        ] {
            let start = form.find(&expected).expect("expected source token");
            let expected = start..start + expected.len();
            let matches: Vec<_> = matcher
                .find_all_with_meta(form.as_bytes())
                .into_iter()
                .map(|matched| matched.span)
                .collect();
            assert_eq!(
                matches.as_slice(),
                std::slice::from_ref(&expected),
                "{form}"
            );
        }
    }
}

#[test]
fn contracted_and_visible_auxiliary_paths_keep_complete_resultative_sources() {
    let visible = compile_with_full_pos_and_resource(
        "생기다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("생겨", "VV+EC"),
            component_entry("생겨났", "VV+EC+VX+EP"),
            component_entry("던", "ETM"),
        ]),
    );
    assert!(
        visible
            .find_at_with_meta("생겨났던".as_bytes(), 0)
            .is_some()
    );

    let resultative = compile_with_full_pos_and_resource(
        "극심하다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("극심해", "VV+EC"),
            component_entry("지", "VX"),
            component_entry("겠지만", "EP+EC"),
        ]),
    );
    assert!(
        resultative
            .find_at_with_meta("극심해지겠지만".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn derived_predicate_requires_an_aligned_source_before_ending_and_topic() {
    for (root, tag, suffix) in [
        ("공부", "NNG", "하"),
        ("완성", "NNG", "되"),
        ("단단", "XR", "하"),
    ] {
        let adjective = tag == "XR";
        let query = format!("{}:{root}{suffix}다", if adjective { "adj" } else { "v" });
        let predicate = format!("{root}{suffix}리라고");
        for (derivation, expected) in [("XSV", !adjective), ("XSA", adjective)] {
            let matcher = compile_with_full_pos_and_resource(
                &query,
                CompileOptions {
                    boundary: BoundaryPolicy::Smart,
                    normalization: NormalizationMode::Canonical,
                    ..Default::default()
                },
                component_resource_from_entries([
                    component_entry(root, tag),
                    component_entry(suffix, derivation),
                    component_entry("리라고", "EC"),
                    component_entry("는", "JX"),
                    component_entry("도", "JX"),
                ]),
            );
            for (head, particle) in [
                (predicate.clone(), "는"),
                (predicate.nfd().collect(), "는"),
                (predicate.clone(), "는"),
            ] {
                let word = format!("{head}{particle}");
                assert_eq!(
                    matcher
                        .find_at_with_meta(word.as_bytes(), 0)
                        .map(|m| m.span),
                    expected.then_some(0..head.len()),
                    "{word} {derivation}"
                );
            }
            assert!(
                matcher
                    .find_at_with_meta(format!("{predicate}도").as_bytes(), 0)
                    .is_none()
            );
        }
    }
}

#[test]
fn irregular_quotative_topic_keeps_the_lexical_stem_and_surface_ending_separate() {
    for (lemma, stem, core, ending) in [
        ("헛듣다", "헛듣", "헛들", "으리라고"),
        ("알겯다", "알겯", "알결", "으리라고"),
        ("내긋다", "내긋", "내그", "으리라고"),
        ("짜깁다", "짜깁", "짜기우", "리라고"),
    ] {
        for (tag, ending_tag, topic_tag, expected) in [
            ("VV", "EC", "JX", true),
            ("VA", "EC", "JX", false),
            ("VV", "NNG", "JX", false),
            ("VV", "EC", "ETM", false),
        ] {
            let matcher = compile_with_full_pos_and_resource(
                &format!("v:{lemma}"),
                CompileOptions {
                    boundary: BoundaryPolicy::Smart,
                    normalization: NormalizationMode::Canonical,
                    ..Default::default()
                },
                component_resource_from_entries([
                    component_entry(stem, tag),
                    component_entry(ending, ending_tag),
                    component_entry("는", topic_tag),
                    component_entry("도", "JX"),
                ]),
            );
            let head = format!("{core}{ending}");
            for (prefix, topic) in [
                (head.clone(), "는"),
                (head.nfd().collect(), "는"),
                (head.clone(), "는"),
            ] {
                let word = format!("{prefix}{topic}");
                assert_eq!(
                    matcher
                        .find_at_with_meta(word.as_bytes(), 0)
                        .map(|m| m.span),
                    expected.then_some(0..prefix.len()),
                    "{word} {tag} {ending_tag} {topic_tag}"
                );
            }
            assert!(
                matcher
                    .find_at_with_meta(format!("{head}도").as_bytes(), 0)
                    .is_none()
            );
        }
    }
}

#[test]
fn enriched_wa_verb_uses_o_in_quotative_and_dictionary_forms() {
    let mut lexicons = full_pos_test_lexicons();
    lexicons
        .load_enriched_predicates(
            "predicates.tsv",
            include_str!("../../../data/enriched/predicates.tsv"),
        )
        .unwrap();
    let matcher = compile_with_lexicons_and_resource(
        "v:받잡다",
        CompileOptions {
            boundary: BoundaryPolicy::Smart,
            ..Default::default()
        },
        Arc::new(lexicons),
        component_resource_from_entries([
            component_entry("받잡", "VV"),
            component_entry("리라고", "EC"),
            component_entry("는", "JX"),
        ]),
    );
    for (word, expected) in [
        ("받자오니", Some("받자오니")),
        ("받자와", Some("받자와")),
        ("받자오리라고는", Some("받자오리라고")),
        ("받자우리라고는", None),
        ("받자우니", None),
    ] {
        assert_eq!(
            matcher
                .find_at_with_meta(word.as_bytes(), 0)
                .map(|m| m.span),
            expected.map(|s| 0..s.len()),
            "{word}"
        );
    }
}

#[test]
fn prospective_topic_checks_the_reviewed_compound_and_final_verb() {
    let resource = component_resource_from_entries([
        component_entry("뵈", "VV"),
        component_entry("보내", "VV"),
        component_entry("열", "VV"),
        component_entry("잡", "VV"),
        component_entry("긋", "VV"),
        component_entry("듣", "VV"),
        component_entry("리라고", "EC"),
        component_entry("으리라고", "EC"),
        component_entry("는", "JX"),
        component_entry("도", "JX"),
    ]);
    for (lemma, form, allowed) in [
        ("몰라뵈다", "몰라뵈리라고", true),
        ("건너보내다", "건너보내리라고", true),
        ("가려잡다", "가려잡으리라고", true),
        ("여겨듣다", "여겨들으리라고", true),
        ("건너긋다", "건너그으리라고", true),
        ("열어젖트리다", "열어젖트리리라고", true),
        // 후행 동사만 같거나 등록한 후행 어간이 자원에 없으면 승인하지 않는다.
        ("다시뵈다", "다시뵈리라고", false),
        ("밀어젖트리다", "밀어젖트리리라고", false),
        ("갈겨쓰다", "갈겨쓰리라고", false),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            &format!("v:{lemma}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource.clone(),
        );
        for (particle, expected) in [("는", allowed), ("도", false), ("은", false)] {
            for surface in [form.to_owned(), form.nfd().collect()] {
                let text = format!("{surface}{particle}");
                let spans: Vec<_> = matcher
                    .find_all_with_meta(text.as_bytes())
                    .into_iter()
                    .map(|m| m.span)
                    .collect();
                assert_eq!(
                    spans,
                    expected
                        .then_some(0..surface.len())
                        .into_iter()
                        .collect::<Vec<_>>(),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn prospective_quotative_accepts_only_a_topic_particle_source_tail() {
    let matcher = compile_with_full_pos_and_resource(
        "이기다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("이기", "VV"),
            component_entry("리라고", "EC"),
            component_entry("는", "JX"),
            component_entry("도", "JX"),
        ]),
    );

    assert!(
        matcher
            .find_at_with_meta("이기리라고는".as_bytes(), 0)
            .is_some()
    );
    assert!(
        matcher
            .find_at_with_meta("이기리라고도".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn declarative_adnominal_uses_a_complete_source_ending_path() {
    for (query, text) in [
        ("오다", "그가 왔다는 말이다."),
        ("있다", "문제가 있다는 뜻이다."),
        ("않다", "쉽지 않다는 결론이다."),
    ] {
        let matcher = compile_with_full_pos(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                ..CompileOptions::default()
            },
        );

        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "declarative adnominal source path was rejected for {query} in {text}"
        );
    }
}

#[test]
fn formal_concessive_keeps_the_verified_particle() {
    let matcher = compile_with_full_pos_and_resource(
        "먹다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("먹", "VV"),
            component_entry("었", "EP"),
            component_entry("습니다", "EF"),
            component_entry("만", "JX"),
            component_entry("마는", "JX"),
        ]),
    );
    for word in ["먹었습니다마는", "먹었습니다만"] {
        for text in [word.to_owned(), word.nfd().collect()] {
            let hit = matcher.find_at_with_meta(text.as_bytes(), 0).unwrap();
            assert_eq!(hit.span, 0..text.len());
        }
    }
}

#[test]
fn particle_chains_and_connective_topics_reach_the_token_end() {
    for (query, pos, text, surface) in [
        (
            "친구",
            CoarsePos::Noun,
            "어느 친구에게서든지 배울 수 있다.",
            "친구에게서든지",
        ),
        (
            "친구",
            CoarsePos::Noun,
            "어느 친구한테서든 받을 수 있다.",
            "친구한테서든",
        ),
        (
            "학생",
            CoarsePos::Noun,
            "어느 학생에게서든 받을 수 있다.",
            "학생에게서든",
        ),
        (
            "내일",
            CoarsePos::Noun,
            "오늘부터든지 내일부터든지 시작하자.",
            "내일부터든지",
        ),
        ("대박", CoarsePos::Noun, "대박까진 아니다.", "대박까진"),
        ("오늘", CoarsePos::Noun, "오늘까진 쉰다.", "오늘까진"),
        ("내일", CoarsePos::Noun, "내일부턴 걷는다.", "내일부턴"),
        (
            "학교",
            CoarsePos::Noun,
            "학교에서부턴 걸었다.",
            "학교에서부턴",
        ),
        ("먹다", CoarsePos::Verb, "이것만 먹고선 부족하다.", "먹고선"),
        (
            "드시다",
            CoarsePos::Verb,
            "약을 드시고선 쉬셨다.",
            "드시고선",
        ),
        (
            "읽다",
            CoarsePos::Verb,
            "편지를 읽으시고선 우셨다.",
            "읽으시고선",
        ),
        ("듣다", CoarsePos::Verb, "말만 듣고선 모른다.", "듣고선"),
        ("보다", CoarsePos::Verb, "보고선 돌아섰다.", "보고선"),
        ("보고서", CoarsePos::Noun, "보고서는 내일 낸다.", "보고서는"),
        ("보다", CoarsePos::Verb, "보고서는 내일 낸다.", "보고서는"),
        (
            "위하다",
            CoarsePos::Verb,
            "성공하기 위해선 준비해야 한다.",
            "위해선",
        ),
        (
            "관하다",
            CoarsePos::Verb,
            "그 일에 관해선 모른다.",
            "관해선",
        ),
        ("걷다", CoarsePos::Verb, "차도로 걸어선 안 된다.", "걸어선"),
        ("가다", CoarsePos::Verb, "지금 가셔선 안 됩니다.", "가셔선"),
        (
            "먹다",
            CoarsePos::Verb,
            "드신 뒤에 또 먹으시어선 안 됩니다.",
            "먹으시어선",
        ),
        ("가다", CoarsePos::Verb, "가셔서는 안 됩니다.", "가셔서는"),
        (
            "먹다",
            CoarsePos::Verb,
            "먹으시어서도 좋습니다.",
            "먹으시어서도",
        ),
        (
            "위하다",
            CoarsePos::Verb,
            "취업하기 위해서는 준비가 필요하다.",
            "위해서는",
        ),
        (
            "대하다",
            CoarsePos::Verb,
            "그 문제에 대해서는 의견이 다르다.",
            "대해서는",
        ),
        (
            "걷다",
            CoarsePos::Verb,
            "도로로 걸어서는 안 된다.",
            "걸어서는",
        ),
    ] {
        for (normalization, input, expected) in [
            (
                NormalizationMode::default(),
                text.to_owned(),
                surface.to_owned(),
            ),
            (
                NormalizationMode::Canonical,
                text.nfd().collect(),
                surface.nfd().collect(),
            ),
        ] {
            let matcher = compile_with_full_pos(
                query,
                CompileOptions {
                    global_pos: Some(pos),
                    normalization,
                    ..CompileOptions::default()
                },
            );
            let matched = matcher
                .find_at_with_meta(input.as_bytes(), 0)
                .unwrap_or_else(|| panic!("{query}: {input}"));
            assert_eq!(&input[matched.span], expected);
        }
    }

    let negative_connective = compile_with_full_pos(
        "없다",
        CompileOptions {
            global_pos: Some(CoarsePos::Adjective),
            ..CompileOptions::default()
        },
    );
    assert!(
        negative_connective
            .find_at_with_meta("문제가 없지는 않다.".as_bytes(), 0)
            .is_some()
    );

    for (query, pos, text) in [
        ("위하다", CoarsePos::Verb, "문서에 위해서를 적었다."),
        ("없다", CoarsePos::Adjective, "문서에 없지를 적었다."),
    ] {
        let matcher = compile_with_full_pos(
            query,
            CompileOptions {
                global_pos: Some(pos),
                ..CompileOptions::default()
            },
        );

        assert!(matcher.find_at_with_meta(text.as_bytes(), 0).is_none());
    }

    // 띄어쓰기가 빠진 입력에서도 선반의 첫 글자를 보조사로 소비하지 않는다.
    let matcher = compile_with_full_pos(
        "먹다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    let text = "먹고선반을 옮겼다.";
    let spans: Vec<_> = matcher
        .find_all_with_meta(text.as_bytes())
        .into_iter()
        .map(|hit| hit.span)
        .collect();
    assert_eq!(spans, vec![0.."먹고".len()]);
}

#[test]
fn predicate_endings_accept_only_source_backed_auxiliary_particle_chains() {
    let resource = component_resource_from_entries([
        component_entry("먹", "VV"),
        component_entry("고", "EC"),
        component_entry("는", "JX"),
        component_entry("도", "JX"),
        component_entry("만", "JX"),
        component_entry("조차", "JX"),
        component_entry("커녕", "JX"),
        component_entry("뿐", "JX"),
        component_entry("를", "JKO"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "먹다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        resource,
    );

    for text in ["먹고는", "먹고도", "먹고만", "먹고조차", "먹고는커녕"] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "source-backed auxiliary particle chain was rejected in {text}"
        );
    }
    for text in ["먹고를", "먹고뿐", "먹고도는"] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "unlicensed predicate-ending particle chain was accepted in {text}"
        );
    }

    let without_particle_source = compile_with_full_pos_and_resource(
        "먹다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        component_resource_from_entries([component_entry("먹", "VV"), component_entry("고", "EC")]),
    );
    assert!(
        without_particle_source
            .find_at_with_meta("먹고도".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn adverbial_ge_uses_an_ending_then_auxiliary_particle_source_path() {
    let matcher = compile_with_full_pos(
        "이렇다",
        CompileOptions {
            global_pos: Some(CoarsePos::Adjective),
            ..CompileOptions::default()
        },
    );

    for text in ["또 이렇게도 비판하고 있다.", "또 이렇게는 비판하지 않는다."]
    {
        let matched = matcher
            .find_at_with_meta(text.as_bytes(), 0)
            .expect("adverbial -게 plus auxiliary particle source path was rejected");
        assert_eq!(&text[matched.atoms[0].core.clone()], "이렇");
        assert_eq!(&text[matched.atoms[0].token.clone()], "이렇게");
    }

    assert!(
        matcher
            .find_at_with_meta("문서에 이렇게를 적었다.".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn complete_ending_particle_path_survives_a_whole_modifier_analysis() {
    let resource = component_resource_from_entries([
        component_entry("이렇", "VA"),
        component_entry("먹", "VV"),
        component_entry("게", "EC"),
        component_entry("도", "JX"),
        component_entry("만", "JX"),
        component_entry("를", "JKO"),
        // Competing whole entries exercise the same tokens as the split paths.
        component_entry("이렇게도", "MAG"),
        component_entry("먹게만", "MAG"),
        component_entry("이렇게를", "MAG"),
    ]);
    for (query, pos, text, expected) in [
        (
            "이렇다",
            CoarsePos::Adjective,
            "또 이렇게도 바꿔 봤다.",
            Some("이렇게"),
        ),
        ("먹다", CoarsePos::Verb, "아이가 먹게만 했다.", Some("먹게")),
        (
            "이렇다",
            CoarsePos::Adjective,
            "문서에 이렇게를 적었다.",
            None,
        ),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions {
                global_pos: Some(pos),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for decomposed in [false, true] {
            let text = if decomposed {
                text.nfd().collect()
            } else {
                text.to_owned()
            };
            let expected = expected.map(|word| {
                if decomposed {
                    word.nfd().collect::<String>()
                } else {
                    word.to_owned()
                }
            });
            let matches = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(
                matches
                    .iter()
                    .map(|matched| &text[matched.span.clone()])
                    .collect::<Vec<_>>(),
                expected.as_deref().into_iter().collect::<Vec<_>>(),
                "{text}",
            );
        }
    }
}

#[test]
fn object_pronoun_contraction_does_not_require_an_adjacent_predicate() {
    let resource = component_resource_from_entries([
        component_expression_entry("날", "NP+JKO", "나/NP/*+ᆯ/JKO/*"),
        component_expression_entry("널", "NP+JKO", "너/NP/*+ᆯ/JKO/*"),
        component_entry("기다렸다", "VV+EP+EF"),
        component_entry("믿는다", "VV+EF"),
    ]);
    for (query, input, expected) in [
        ("나", "날 기다렸다.", Some("날")),
        ("나", "날 오래 기다렸다.", Some("날")),
        ("나", "아버지는 날 결코 좋아하지 않아.", Some("날")),
        ("너", "널 아이들이 진심으로 믿는다.", Some("널")),
        ("너", "네가 만든 터널을 걸었다.", Some("네가")),
        ("나", "그는 이날 오래 기다렸다.", None),
    ] {
        for boundary in [BoundaryPolicy::Smart, BoundaryPolicy::Any] {
            let matcher = compile_embedded_with_resource(
                query,
                CompileOptions {
                    global_pos: Some(CoarsePos::Pronoun),
                    normalization: NormalizationMode::Canonical,
                    boundary,
                    ..CompileOptions::default()
                },
                Arc::clone(&resource),
            );
            let decomposed: String = input.nfd().collect();
            for source in [input, &decomposed] {
                let spans = matcher.find_all_with_meta(source.as_bytes());
                let surfaces: Vec<String> = spans
                    .iter()
                    .map(|matched| source[matched.span.clone()].nfc().collect())
                    .collect();
                assert_eq!(
                    surfaces,
                    expected.into_iter().collect::<Vec<_>>(),
                    "{boundary:?} {source}"
                );
            }
        }
    }
}

#[test]
fn purpose_and_intent_do_not_supply_a_fused_vowel_connective() {
    let resource = component_resource_from_entries([
        component_entry("받", "VV"),
        component_entry("물려받", "VV"),
        component_entry("고", "EC"),
    ]);
    for (query, word, valid) in [
        ("불다", "불러오는", "불러"),
        ("물다", "물러간다", "물러"),
        ("내다", "내려받고", "내려"),
        ("물다", "물려받고", "물려"),
        ("추다", "추려서", "추려"),
        ("불다", "불러서", "불러"),
        ("빌다", "빌려주었다", "빌려"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource.clone(),
        );
        let text = format!("{word} {valid} ");
        for (input, tail) in [
            (text.clone(), valid.to_owned()),
            (text.nfd().collect(), valid.nfd().collect()),
        ] {
            let hits = matcher.find_all_with_meta(input.as_bytes());
            let end = input.len() - 1;
            assert_eq!(hits.len(), 1, "{query} {input}");
            assert_eq!(hits[0].span, end - tail.len()..end);
        }
    }
}

#[test]
fn counted_suffix_and_topic_are_not_an_attached_modifier() {
    let resource = component_resource_from_entries([
        component_entry("첫", "MM"),
        component_entry("두", "MM"),
        component_entry("번", "NNBC"),
        component_entry("장", "NNBC"),
        component_entry("시간", "NNBC"),
        component_entry("시", "VV"),
        component_entry("간", "EC"),
        component_entry("간", "XSN"),
        component_entry("째", "XSN"),
        component_entry("째", "VV"),
        component_entry("는", "JX"),
        component_entry("는", "ETM"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "째다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for text in [
        "첫 번째는 상처를 째는",
        "두 장째는 천을 째는",
        "두 시간째는 가죽을 째는",
        "첫\u{2028}번째는",
        "첫\u{2029}번째는",
        "첫, 번째는",
        "첫 번 째는",
    ] {
        for (input, tail) in [
            (text.to_owned(), "째는".to_owned()),
            (text.nfd().collect(), "째는".nfd().collect()),
        ] {
            let hits = matcher.find_all_with_meta(input.as_bytes());
            assert_eq!(hits.len(), 1, "{input}");
            assert_eq!(hits[0].span, input.len() - tail.len()..input.len());
        }
    }
}

#[test]
fn past_modifier_inside_a_prefixed_noun_needs_a_host() {
    let resource = component_resource_from_entries([
        component_entry("불", "XPN"),
        component_entry("가산", "NNG"),
        component_entry("불가", "NNG"),
        component_entry("불", "VV"),
        component_entry("가", "EC"),
        component_entry("저", "VV"),
        component_entry("수", "EC"),
        component_entry("저", "XPN"),
        component_entry("수준", "NNG"),
        component_entry("저수", "NNG"),
        component_entry("산", "VV"),
        component_entry("준", "VX"),
        component_entry("산", "VV+ETM"),
        component_entry("준", "VV+ETM"),
        component_entry("사", "VV"),
        component_entry("살", "VV"),
        component_entry("주", "VV"),
        component_entry("줄", "VV"),
    ]);
    for (lemma, noun, surface) in [
        ("사다", "불가산", "산"),
        ("살다", "불가산", "산"),
        ("주다", "저수준", "준"),
        ("줄다", "저수준", "준"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let text = format!("{noun} {surface}");
        for (text, tail) in [
            (text.clone(), surface.to_owned()),
            (text.nfd().collect(), surface.nfd().collect()),
        ] {
            let hits = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(hits.len(), 1, "{text} {lemma}");
            assert_eq!(hits[0].span, text.len() - tail.len()..text.len());
        }
    }
}

#[test]
fn past_modifier_needs_a_head_before_an_independent_sentence_end() {
    let resource = component_resource_from_entries([
        component_entry("안", "MAG"),
        component_entry("안", "VV+ETM"),
        component_entry("돈", "MAG"),
        component_entry("돈", "VV+ETM"),
        component_entry("주", "NNG"),
        component_entry("주였어", "VV+EP+EF"),
        component_entry("거", "NNB"),
        component_entry("거잖아요", "VV+EF"),
        component_entry("잖아요", "EF"),
        component_entry("바", "NNB"),
        component_entry("바꿨습니까", "VV+EP+EF"),
        component_entry("걸까요", "NNB+VCP+EF"),
        component_entry("걸까요", "VV+EF"),
        component_entry("됩니다", "VV+EF"),
        component_entry("웃었다", "VV+EP+EF"),
        component_entry("사람", "NNG"),
        component_entry("준비", "NNG"),
        component_entry("했다", "XSV+EP+EF"),
        component_entry("준비했다", "VV+EP+EF"),
        component_entry("듯하다", "VX+EF"),
    ]);
    for (lemma, surface) in [("알다", "안"), ("돌다", "돈")] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for (tail, valid) in [
            (" 됩니다.", false),
            (" 웃었다!", false),
            (" 바꿨습니까?", false),
            (" 사람", true),
            (" 듯하다.", true),
            (" 준비했다.", true),
            (" 주였어.", true),
            (" 거잖아요.", true),
            (" 걸까요?", true),
            (" 됩니다 다음", true),
            (" 다음말.", true),
            ("\n됩니다.", true),
            (", 됩니다.", true),
        ] {
            for (head, rest) in [
                (surface.to_owned(), tail.to_owned()),
                (surface.nfd().collect(), tail.nfd().collect()),
            ] {
                let text = format!("{head}{rest}");
                let hits = matcher.find_all_with_meta(text.as_bytes());
                assert_eq!(hits.len(), usize::from(valid), "{text}");
                if valid {
                    assert_eq!(hits[0].span, 0..head.len(), "{text}");
                }
            }
        }
    }
}

#[test]
fn independent_adverb_survives_a_competing_nominal_and_adnominal() {
    let resource = component_resource_from_entries([
        component_entry("나는", "NP+JX"),
        component_entry("나는", "VV+ETM"),
        component_entry("우리는", "NP+JX"),
        component_entry("실제로", "MAG"),
        component_entry("실제", "NNG"),
        component_entry("제대로", "MAG"),
        component_entry("제대", "NNG"),
        component_entry("로", "JKB"),
        component_entry("보고", "VV+EC"),
        component_entry("보", "VV"),
        component_entry("고", "EC"),
    ]);
    for (query, input) in [
        ("실제로", "나는 실제로 보고 싶었다."),
        ("실제로", "우리는 실제로 보고 싶었다."),
        ("제대로", "나는 제대로 보고 싶었다."),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Adverb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let hits = matcher.find_all_with_meta(source.as_bytes());
            assert_eq!(
                hits.iter()
                    .map(|hit| source[hit.span.clone()].nfc().collect::<String>())
                    .collect::<Vec<_>>(),
                [query],
                "{source}",
            );
        }
    }
}

#[test]
fn structural_suffix_checks_completion_without_removing_generated_forms() {
    let resource = component_resource_from_entries([
        component_entry("먹", "VV"),
        component_entry("먹었", "VV+EP"),
        component_entry("었", "EP"),
        component_entry("겠", "EP"),
        component_entry("다", "EF"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "먹다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for (text, expected) in [
        ("‘먹었겠’이라고 적었다.", None),
        ("‘먹었겠다’라고 적었다.", Some("먹었겠다")),
        ("‘먹겠’이라고 적었다.", Some("먹겠")),
    ] {
        for decomposed in [false, true] {
            let text = if decomposed {
                text.nfd().collect()
            } else {
                text.to_owned()
            };
            let expected = expected.map(|word| {
                if decomposed {
                    word.nfd().collect::<String>()
                } else {
                    word.to_owned()
                }
            });
            let matches = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(
                matches
                    .iter()
                    .map(|matched| &text[matched.span.clone()])
                    .collect::<Vec<_>>(),
                expected.as_deref().into_iter().collect::<Vec<_>>(),
                "{text}",
            );
        }
    }
}

#[test]
fn attached_predicate_particle_shape_is_checked_in_both_normalizations() {
    let resource = component_resource_from_entries([
        component_expression_entry("걸어", "VV+EC", "걷/VV/*+어/EC/*"),
        component_entry("걸어가", "VV"),
        component_entry("가", "VV"),
        component_entry("가", "VX"),
        component_entry("는", "EC"),
        component_entry("는", "ETM"),
        component_entry("도", "EC"),
        component_entry("도", "JX"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "가다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for (text, expected) in [
        ("원고에 ‘걸어가는도’라고 적혀 있다.", None),
        ("걸어가는 이도 멈춰 섰다.", Some("가는")),
    ] {
        let decomposed: String = text.nfd().collect();
        for (source, expected) in [
            (text, expected.map(str::to_owned)),
            (
                decomposed.as_str(),
                expected.map(|word| word.nfd().collect()),
            ),
        ] {
            let spans = matcher.find_all_with_meta(source.as_bytes());
            assert_eq!(
                spans
                    .iter()
                    .map(|matched| &source[matched.span.clone()])
                    .collect::<Vec<_>>(),
                expected.as_deref().into_iter().collect::<Vec<_>>(),
                "{source}",
            );
        }
    }
}

#[test]
fn adnominal_dependent_noun_particle_uses_a_complete_source_path() {
    let matcher = compile_with_full_pos(
        "오다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    let text = "지금의 세계를 만들어 온지를 배운다.";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("adnominal dependent-noun source path was rejected");

    assert_eq!(&text[matched.atoms[0].core.clone()], "온");
    for rejected in ["온지", "온를"] {
        assert!(
            matcher.find_at_with_meta(rejected.as_bytes(), 0).is_none(),
            "accepted incomplete adnominal dependent-noun path {rejected}"
        );
    }

    let exact_resource = component_resource_from_entries([
        component_expression_entry("올", "VV+ETM", "오/VV/*+ᆯ/ETM/*"),
        component_entry("지", "NNB"),
        component_entry("올지", "VV+EC"),
    ]);
    let exact_ending = compile_with_full_pos_and_resource(
        "오다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        exact_resource,
    );
    assert!(
        exact_ending
            .find_at_with_meta("올지".as_bytes(), 0)
            .is_some(),
        "exact whole predicate ending path was rejected"
    );
}

#[test]
fn interrogative_ending_requires_the_complete_eojeol() {
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Adjective),
        ..CompileOptions::default()
    };
    for matcher in [
        compile("어떻다", CompileOptions::default()),
        compile_embedded_with_component("어떻다", options.clone()),
        compile_with_full_pos("어떻다", options),
    ] {
        let text = "반면 미국은 어떤가.";
        let matched = matcher
            .find_at_with_meta(text.as_bytes(), 0)
            .expect("the complete interrogative was rejected");

        assert_eq!(&text[matched.atoms[0].core.clone()], "어떤");
        assert_eq!(&text[matched.span], "어떤가");

        let object_clause = "그 노래가 어떤가를 알아보자.";
        let matched = matcher
            .find_at_with_meta(object_clause.as_bytes(), 0)
            .expect("the interrogative clause with an object particle was rejected");
        assert_eq!(&object_clause[matched.atoms[0].core.clone()], "어떤");
        assert_eq!(&object_clause[matched.span], "어떤가를");

        // A vowel-final interrogative takes 를, so 을 leaves the token unverified.
        assert!(
            matcher
                .find_at_with_meta("어떤가을".as_bytes(), 0)
                .is_none()
        );
    }
}

#[test]
fn embedded_interrogative_with_genitive_returns_the_whole_eojeol() {
    for (query, text, expected) in [
        ("v:택하다", "어떤 것을 택하는가의 문제다.", "택하는가의"),
        ("v:읽다", "무엇을 읽었는지의 문제다.", "읽었는지의"),
        ("adj:작다", "얼마나 작은지의 차이가 있다.", "작은지의"),
        ("v:달다", "누가 방울을 달지의 문제다.", "달지의"),
        ("v:놓다", "어디에 놓을는지의 문제다.", "놓을는지의"),
        ("v:떠나다", "언제 떠나느냐의 문제다.", "떠나느냐의"),
        ("adj:멀다", "얼마나 머냐의 차이가 중요하다.", "머냐의"),
        ("v:굴다", "아이가 얼마나 거칠게 굴지의 문제다.", "굴지의"),
        (
            "adj:달다",
            "이 차가 얼마나 단지의 기록이 남아 있다.",
            "단지의",
        ),
        ("v:읽다", "무엇을 읽었는지 물었다.", "읽었는지"),
        ("v:읽다", "무엇을 읽을지에 초점을 두었다.", "읽을지에"),
    ] {
        for boundary in [BoundaryPolicy::Smart, BoundaryPolicy::Token] {
            let matcher = compile_embedded_with_component(
                query,
                CompileOptions {
                    boundary,
                    normalization: NormalizationMode::Canonical,
                    ..CompileOptions::default()
                },
            );
            let nfd_text: String = text.nfd().collect();
            let nfd_expected: String = expected.nfd().collect();
            for (text, expected) in [(text, expected), (&nfd_text, &nfd_expected)] {
                let start = text.find(expected).expect("annotated source range");
                let matches = matcher.find_all_with_meta(text.as_bytes());
                assert_eq!(matches.len(), 1, "{query}, {boundary:?}, {text}");
                assert_eq!(
                    matches[0].span,
                    start..start + expected.len(),
                    "{query}, {boundary:?}, {text}"
                );
                if expected.nfc().last() == Some('의') {
                    assert!(
                        matches[0]
                            .atoms
                            .iter()
                            .flat_map(|atom| &atom.origins)
                            .any(|origin| {
                                origin
                                    .rule_path
                                    .last()
                                    .is_some_and(|rule| rule.as_str() == "particle.genitive")
                            }),
                        "{query}, {boundary:?}, {text}"
                    );
                }
            }
        }
    }
    let matcher = compile_embedded_with_component(
        "adj:이다",
        CompileOptions {
            boundary: BoundaryPolicy::Smart,
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
    );
    for (text, expected) in [
        ("목표가 무엇인가의 기준을 확인했다.", "인가의"),
        ("직책이 회장인지의 기준을 확인했다.", "인지의"),
    ] {
        let nfd_text: String = text.nfd().collect();
        let nfd_expected: String = expected.nfd().collect();
        for (text, expected) in [(text, expected), (&nfd_text, &nfd_expected)] {
            let start = text.find(expected).expect("annotated source range");
            let matches = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(matches.len(), 1, "{text}");
            assert_eq!(matches[0].span, start..start + expected.len(), "{text}");
        }
    }
}

#[test]
fn embedded_interrogative_consumes_a_complete_clause_particle_chain() {
    for (query, text, expected, last_rule) in [
        (
            "v:가다",
            "언제 갔는지를 알려 달라.",
            "갔는지를",
            Some("particle.object"),
        ),
        (
            "v:먹다",
            "뭘 먹었는지까지 확인했다.",
            "먹었는지까지",
            Some("particle.limit.ggaji"),
        ),
        (
            "v:앉다",
            "어디에 앉을지부터는 내가 정한다.",
            "앉을지부터는",
            Some("particle.topic"),
        ),
        (
            "adj:작다",
            "얼마나 작은지가 궁금하다.",
            "작은지가",
            Some("particle.subject"),
        ),
        (
            "v:떠나다",
            "언제 떠나느냐에 따라 달라진다.",
            "떠나느냐에",
            Some("particle.locative"),
        ),
        (
            "v:읽다",
            "언제 읽었는지에조차 관심이 없다.",
            "읽었는지에조차",
            Some("particle.even.jocha"),
        ),
        (
            "v:밟다",
            "무엇을 밟았는지와는 관계없다.",
            "밟았는지와는",
            Some("particle.topic"),
        ),
        (
            "v:팔다",
            "어디서 팔지만 알려 주세요.",
            "팔지만",
            Some("particle.only"),
        ),
        (
            "v:짓다",
            "어디에 지으시겠느냐고 여쭈었다.",
            "지으시겠느냐고",
            Some("ending.quotative-go"),
        ),
        ("v:읽다", "책을 읽은 지부터 계산한다.", "읽은", None),
    ] {
        for boundary in [BoundaryPolicy::Smart, BoundaryPolicy::Token] {
            let matcher = compile_embedded_with_component(
                query,
                CompileOptions {
                    boundary,
                    normalization: NormalizationMode::Canonical,
                    ..CompileOptions::default()
                },
            );
            let nfd_text: String = text.nfd().collect();
            let nfd_expected: String = expected.nfd().collect();
            for (text, expected) in [(text, expected), (&nfd_text, &nfd_expected)] {
                let start = text.find(expected).expect("annotated source range");
                let matches = matcher.find_all_with_meta(text.as_bytes());
                assert_eq!(matches.len(), 1, "{query} {boundary:?} {text}");
                assert_eq!(
                    matches[0].span,
                    start..start + expected.len(),
                    "{query} {boundary:?} {text}"
                );
                if let Some(last_rule) = last_rule {
                    assert!(
                        matches[0]
                            .atoms
                            .iter()
                            .flat_map(|atom| &atom.origins)
                            .any(|origin| {
                                origin
                                    .rule_path
                                    .last()
                                    .is_some_and(|rule| rule.as_str() == last_rule)
                            }),
                        "{query} {boundary:?} {text}"
                    );
                }
            }
        }
    }
}

#[test]
fn smart_vowel_connective_topic_requires_an_adjacent_complete_auxiliary() {
    let options = CompileOptions {
        boundary: BoundaryPolicy::Smart,
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let resource = component_resource_from_entries([
        component_entry("해", "NNG"),
        component_entry("그", "MM"),
        component_expression_entry("떠오르는", "VV+ETM", "떠오르/VV/*+는/ETM/*"),
    ]);
    for (query, text, expected) in [
        ("v:먹다", "과자를 먹어는 보았다.", Some("먹어는")),
        ("v:쓰다", "편지를 써는 보았다.", Some("써는")),
        ("v:접다", "동생에게 접어는 주었다.", Some("접어는")),
        ("v:쓰다", "양파를 써는 사람을 보았다.", None),
        ("v:하다", "떠오르는 해는 보았다.", None),
        ("v:하다", "그 해는 보았다.", None),
    ] {
        let matcher = compile_embedded_with_resource(query, options.clone(), Arc::clone(&resource));
        let nfd: String = text.nfd().collect();
        let nfd_expected: Option<String> = expected.map(|text| text.nfd().collect());
        for (source, target) in [(text, expected), (&nfd, nfd_expected.as_deref())] {
            let hits = matcher.find_all_with_meta(source.as_bytes());
            let surfaces: Vec<_> = hits.iter().map(|hit| &source[hit.span.clone()]).collect();
            assert_eq!(surfaces, target.into_iter().collect::<Vec<_>>(), "{source}");
            if target.is_some_and(|target| target.nfc().last() == Some('는')) {
                assert!(
                    hits[0]
                        .atoms
                        .iter()
                        .flat_map(|atom| &atom.origins)
                        .any(|origin| {
                            origin
                                .rule_path
                                .last()
                                .is_some_and(|rule| rule.as_str() == "particle.topic")
                        })
                );
            }
        }
    }
    let matcher = compile_embedded_with_resource("v:먹다", options, resource);
    for text in ["먹어는\u{2028}보았다.", "먹어는, 보았다.", "먹어는 보았."] {
        let nfd: String = text.nfd().collect();
        for source in [text, &nfd] {
            assert!(
                matcher
                    .find_all_with_meta(source.as_bytes())
                    .iter()
                    .all(|hit| !source[hit.span.clone()].nfc().eq("먹어는".chars())),
                "{source}"
            );
        }
    }
}

#[test]
fn independent_verb_does_not_use_a_complete_attached_source_path() {
    let matcher = compile_with_full_pos("지다", CompileOptions::default());

    for text in [
        "수입으로 메꾸어졌다.",
        "축구장에서 떨어진 공이다.",
        "낮시간이 길어진 기분이다.",
        "사정이 달라졌다.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "attached VX became a query target for {text}"
        );
    }
    assert!(
        matcher
            .find_at_with_meta("사진을 걸었다.".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn split_auxiliary_needs_a_terminal_ending() {
    let resource = component_resource_from_entries([
        component_entry("먹", "VX"),
        component_entry("붙", "VX"),
        component_entry("먹었다", "VX+EP+EF"),
        component_entry("붙였다", "VX+EP+EF"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "갈다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for text in [
        "갈아먹었",
        "갈아붙였",
        "갈아먹겠",
        "갈아먹었었",
        "갈아먹었다",
        "갈아붙였다",
        "갈아먹고",
    ] {
        for input in [text.to_owned(), text.nfd().collect()] {
            let matched = matcher.find_at_with_meta(input.as_bytes(), 0);
            assert_eq!(
                matched.is_some_and(|m| m.span == (0..input.len())),
                text.ends_with(['다', '고']),
                "{input}"
            );
        }
    }
}

#[test]
fn auxiliary_h_alternation_requires_full_pos_evidence() {
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let minimal = compile("aux:그렇다", options.clone());
    assert!(minimal.find_all_with_meta("그래".as_bytes()).is_empty());
    for (query, accepted, rejected) in [
        ("aux:그렇다", "그래", "그렇어"),
        ("aux:그렇다", "그랬다", "그렇었다"),
        ("aux:그렇다", "그렇고", "그러고"),
        ("adj:그렇다", "그래", "그렇어"),
        ("aux:넣다", "넣어", "내"),
        ("aux:쌓다", "쌓아", "쌔"),
    ] {
        let matcher = compile_with_full_pos(query, options.clone());
        for word in [accepted.to_owned(), accepted.nfd().collect()] {
            let text = format!("😀 {word}.");
            let spans: Vec<_> = matcher
                .find_all_with_meta(text.as_bytes())
                .into_iter()
                .map(|hit| hit.span)
                .collect();
            let expected = 5..5 + word.len();
            assert_eq!(spans, std::slice::from_ref(&expected), "{query} {word}");
        }
        // ㅎ 불규칙을 잘못 적용하거나 누락한 형태는 어느 범위에도 일치하지 않는다.
        for word in [rejected.to_owned(), rejected.nfd().collect()] {
            assert!(
                matcher.find_all_with_meta(word.as_bytes()).is_empty(),
                "{query} {word}"
            );
        }
    }
}

#[test]
fn generic_full_pos_vx_respects_the_standalone_auxiliary_class() {
    let mut lexicons = Lexicons::embedded().unwrap();
    let data = LexiconData {
        predicates: ["하다", "뻔하다", "직하다"]
            .into_iter()
            .map(|lemma| PredicateRecord {
                lemma: lemma.into(),
                pos: DataFinePos::Vx,
                alternation: DataAlternation::Ha,
                flags: Default::default(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let lexicons = Arc::new(lexicons);
    for (q, word, expected) in [
        ("aux:뻔하다", "뻔한다", false),
        ("aux:직하다", "직하는", false),
        ("aux:뻔하다", "뻔한데", true),
        ("aux:직하다", "직한데", true),
        ("aux:하다", "하다는", true),
        ("aux:하다", "한다는", true),
    ] {
        let matcher = compile_with_lexicons(q, CompileOptions::default(), Arc::clone(&lexicons));
        let spans: Vec<_> = matcher
            .find_all_with_meta(word.as_bytes())
            .into_iter()
            .map(|hit| hit.span)
            .collect();
        assert_eq!(
            spans,
            expected
                .then_some(0..word.len())
                .into_iter()
                .collect::<Vec<_>>(),
            "{q} {word}"
        );
    }
}

#[test]
fn standalone_auxiliary_queries_preserve_source_ranges() {
    for (q, text, span) in [
        ("aux:싶다", "먹고 싶었다", Some(7..16)),
        ("aux:말다", "하지 마라", Some(7..13)),
        ("aux:달다", "알려 달라", Some(7..13)),
        ("aux:달다", "알려 다오", Some(7..13)),
        ("aux:달다", "달라졌다", None),
        ("aux:싶다", "싶었다", Some(0..9)),
        ("aux:마지아니하다", "마지아니한다", Some(0..18)),
        ("aux:버릇하다", "버릇해서", Some(0..12)),
        ("aux:생기다", "생겼다", Some(0..9)),
        ("aux:성하다", "성하니", Some(0..9)),
        ("aux:성하다", "성한다", None),
        ("aux:양하다", "양하며", Some(0..9)),
        ("aux:양하다", "양하는", Some(0..9)),
        ("aux:하다", "학생이기도 하다는 점", Some(16..25)),
        ("aux:하다", "좋기도 하다는 말", Some(10..19)),
        ("aux:하다", "운동하기도 한다는 말", Some(16..25)),
        ("aux:뻔하다", "넘어질 뻔했다", Some(10..19)),
        ("aux:직하다", "했음 직한데", Some(7..16)),
        ("aux:뻔하다", "뻔한다", None),
        ("aux:직하다", "직하는", None),
        ("aux:자빠지다", "자빠졌네", Some(0..12)),
        ("aux:젖히다", "젖혔다", Some(0..9)),
        ("aux:말다", "마라톤", None),
        ("aux:좋다", "좋았다", None),
        ("adj:싶다", "싶었다", None),
        ("v:말다", "마라", None),
        ("lit:aux:싶다", "aux:싶다", Some(0..10)),
    ] {
        let matcher = compile(q, CompileOptions::default());
        assert_eq!(
            matcher
                .find_at_with_meta(text.as_bytes(), 0)
                .map(|m| m.span),
            span,
            "{q} {text}"
        );
    }
}

#[test]
fn attached_auxiliary_uses_its_own_adnominal_frame() {
    let mut lexicons = Lexicons::embedded().unwrap();
    let data = LexiconData {
        predicates: ["척하다", "체하다", "듯하다", "뻔하다"]
            .into_iter()
            .map(|lemma| PredicateRecord {
                lemma: lemma.to_owned(),
                pos: DataFinePos::Vx,
                alternation: DataAlternation::Ha,
                flags: Default::default(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let lexicons = Arc::new(lexicons);
    let resource = component_resource_from_entries([
        component_entry("아는", "VV+ETM"),
        component_entry("가", "VV"),
        component_entry("갓", "VA"),
        component_entry("좋", "VA"),
        component_entry("은", "VCP+ETM"),
        component_entry("는", "VCP+ETM"),
        component_entry("는", "XSV+ETM"),
        component_entry("학교", "NNG"),
        component_entry("공부", "NNG"),
        component_entry("하", "XSV"),
        component_entry("학생", "NNG"),
        component_entry("인", "VCP+ETM"),
        component_entry("먹", "VV"),
        component_entry("는", "ETM"),
        component_entry("은", "ETM"),
        component_entry("을", "ETM"),
        component_entry("고", "EC"),
        component_entry("밥", "NNG"),
        component_entry("은", "JX"),
        component_entry("척하", "VX"),
        component_entry("체하", "VX"),
        component_entry("개", "NNG"),
        component_entry("개척", "NNG"),
        component_entry("해", "NNG"),
        component_entry("해체", "NNG"),
        component_entry("려", "EC"),
        component_entry("려고", "EC"),
        component_entry("듯하", "VX"),
        component_entry("뻔하", "VX"),
        component_entry("다", "EF"),
    ]);
    for (query, text, expected) in [
        ("aux:척하다", "아는척했다", Some("척했다")),
        ("aux:척하다", "먹는척했다", Some("척했다")),
        ("aux:체하다", "먹은체했다", Some("체했다")),
        ("aux:듯하다", "먹는듯했다", Some("듯했다")),
        ("aux:양하다", "학생인양했다", Some("양했다")),
        ("aux:척하다", "공부하는척했다", Some("척했다")),
        ("aux:체하다", "좋은체했다", Some("체했다")),
        ("aux:척하다", "들은척했다", Some("척했다")),
        ("aux:척하다", "지은척했다", Some("척했다")),
        ("aux:뻔하다", "먹을뻔했다", Some("뻔했다")),
        ("aux:척하다", "아는 척했다", Some("척했다")),
        ("aux:척하다", "개척하려고", None),
        ("aux:체하다", "해체하려고", None),
        ("aux:척하다", "아는척하려고", Some("척하려고")),
        ("aux:체하다", "먹는체하려고", Some("체하려고")),
        // 연결형, 다른 시제의 관형형, 보조사는 이 결합을 허용하지 않는다.
        ("aux:척하다", "먹고척했다", None),
        ("aux:척하다", "먹을척했다", None),
        ("aux:뻔하다", "먹는뻔했다", None),
        ("aux:척하다", "밥은척했다", None),
        ("aux:척하다", "학교는척했다", None),
        ("aux:척하다", "가은척했다", None),
        ("aux:척하다", "좋는척했다", None),
        ("aux:척하다", "먹는척했", None),
    ] {
        let matcher = compile_with_lexicons_and_resource(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&lexicons),
            Arc::clone(&resource),
        );
        for input in [text.to_owned(), text.nfd().collect()] {
            let spans = matcher
                .find_all_with_meta(input.as_bytes())
                .into_iter()
                .map(|hit| hit.span)
                .collect::<Vec<_>>();
            let wanted = expected.map(|tail| {
                let len = if input == text {
                    tail.len()
                } else {
                    tail.nfd().collect::<String>().len()
                };
                input.len() - len..input.len()
            });
            assert_eq!(
                spans,
                wanted.into_iter().collect::<Vec<_>>(),
                "{query} {input}"
            );
        }
    }
}

#[test]
fn attached_auxiliary_preserves_contracted_connective_alongside_a_nominal() {
    let resource = component_resource_from_entries([
        component_entry("해", "VV+EC"),
        component_entry("사", "VV+EC"),
        // MeCab에는 넣어, 구워를 비표준으로 줄인 연결형도 실려 있다.
        component_entry("너", "VV+EC"),
        component_entry("궈", "VV+EC"),
        component_entry("너주", "NNG"),
        component_entry("궈주", "NNG"),
        component_entry("해주", "NNP"),
        component_entry("사주", "NNG"),
        component_entry("주", "VX"),
        component_entry("는", "ETM"),
        component_entry("는", "JX"),
        component_entry("공주", "NNG"),
    ]);
    // 실제 사전처럼 본동사와 보조 동사를 함께 싣는다.
    let mut lexicons = Lexicons::embedded().unwrap();
    let data = LexiconData {
        predicates: [DataFinePos::Vv, DataFinePos::Vx]
            .into_iter()
            .map(|pos| PredicateRecord {
                lemma: "주다".to_owned(),
                pos,
                alternation: DataAlternation::Regular,
                flags: Default::default(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let matcher = compile_with_lexicons_and_resource(
        "aux:주다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        Arc::new(lexicons),
        resource,
    );
    for text in ["해주는", "사주는"] {
        for word in [text.to_owned(), text.nfd().collect()] {
            let hits = matcher.find_all_with_meta(word.as_bytes());
            assert_eq!(hits.len(), 1, "{word}");
            assert_eq!(word[hits[0].span.clone()].nfc().collect::<String>(), "주는");
            assert_eq!(
                word[hits[0].atoms[0].core.clone()]
                    .nfc()
                    .collect::<String>(),
                "주"
            );
        }
    }
    for text in ["공주는", "너주는", "궈주는"] {
        assert!(
            matcher.find_all_with_meta(text.as_bytes()).is_empty(),
            "{text}"
        );
    }
}

#[test]
fn resultative_auxiliary_retains_the_ending_inside_verified_compounds() {
    let resource = component_resource_from_entries([
        component_entry("이어", "NNP"),
        component_entry("이어지", "VV"),
        component_entry("거세", "NNG"),
        component_entry("거세지", "VV"),
        component_entry("까매지는", "VV+ETM"),
        component_entry("뒤쳐질", "VV+ETM"),
        component_entry("꿰", "VV+EC"),
        component_entry("꿰지", "VV"),
        component_entry("짐", "VX+ETN"),
        component_entry("기", "ETN"),
        component_entry("을", "JKO"),
        component_entry("도", "JX"),
        component_entry("없어", "NNP"),
        component_entry("나아", "NNG"),
        component_entry("무의미", "NNG"),
        component_entry("무관심", "NNG"),
        component_entry("해", "XSA+EC"),
        component_entry("지", "VX"),
        component_entry("질", "VX+ETM"),
        component_entry("는", "ETM"),
        component_entry("고", "EC"),
        component_entry("어제", "NNG"),
        component_entry("어제", "MAG"),
        component_entry("도화지", "NNG"),
        component_entry("지", "NNG"),
        component_entry("는", "JX"),
        component_entry("지는", "EC+JX"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "aux:지다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for (head, tail) in [
        ("이어", "지는"),
        ("없어", "지고"),
        ("나아", "지는"),
        ("무의미해", "질"),
        ("무관심해", "지는"),
        ("가매", "지는"),
        ("달라", "지고"),
        ("거세", "지는"),
        ("희부예", "질"),
        ("까매", "지는"),
        ("뒤쳐", "질"),
        ("꿰", "지고"),
        ("뿌예", "짐을"),
        ("희부예", "지기도"),
        ("샛노래", "지는"),
    ] {
        for prefix in [head.to_owned(), head.nfd().collect()] {
            let word = format!("{prefix}{tail}");
            let hits = matcher.find_all_with_meta(word.as_bytes());
            assert_eq!(hits.len(), 1, "{word}");
            assert_eq!(hits[0].span, prefix.len()..word.len());
            assert_eq!(hits[0].atoms[0].core, prefix.len()..prefix.len() + 3);
        }
    }
    assert!(matcher.find_all_with_meta("어제지는".as_bytes()).is_empty());
    assert!(matcher.find_all_with_meta("도화지는".as_bytes()).is_empty());
}

#[test]
fn forced_main_verb_cannot_borrow_an_auxiliary_only_source_path() {
    let resource = component_resource_from_entries([
        component_expression_entry("먹어가", "VV+EC+VX", "먹/VV/*+어/EC/*+가/VX/*"),
        component_entry("사과", "NNG"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "가다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        resource,
    );

    assert!(matcher.find_at_with_meta("먹어가".as_bytes(), 0).is_none());
    assert!(matcher.find_at_with_meta("사과".as_bytes(), 0).is_none());
}

#[test]
fn inner_vowel_connective_cannot_borrow_a_bare_stems_endings() {
    let resource = component_resource_from_entries([
        component_entry("가", "VV+EC"),
        component_entry("까", "VV"),
        component_entry("운", "ETM"),
        component_entry("메", "VV+EC"),
        component_entry("서", "VV"),
        component_entry("드", "EF"),
        component_entry("들어", "VV+EC"),
        component_entry("들어가", "VV"),
        component_entry("가", "VV"),
        component_entry("셔", "EP+EF"),
    ]);
    for (lemma, text, expected) in [
        ("까다", "가까운 시일", None),
        ("서다", "메서드 접근", None),
        ("까다", "껍질을 까", Some("까")),
        ("서다", "줄을 서", Some("서")),
        ("가다", "들어가셔", Some("가")),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for (line, surface) in [
            (text.to_owned(), expected.map(str::to_owned)),
            (text.nfd().collect(), expected.map(|s| s.nfd().collect())),
        ] {
            let spans = matcher
                .find_all_with_meta(line.as_bytes())
                .into_iter()
                .map(|m| m.span)
                .collect::<Vec<_>>();
            let gold = surface.map(|s| {
                let start = line.find(&s).unwrap();
                start..start + s.len()
            });
            assert_eq!(
                spans,
                gold.into_iter().collect::<Vec<_>>(),
                "{lemma} {line}"
            );
        }
    }
}

#[test]
fn forced_verb_query_keeps_source_aligned_compound_tails() {
    let resource = component_resource_from_entries([
        component_entry("올라가", "VV"),
        component_entry("올라", "VV+EC"),
        component_entry("가", "VV"),
        component_entry("생겨나", "VV"),
        component_entry("생겨", "VV+EC"),
        component_entry("나", "VV"),
        component_entry("들어와서", "NNG"),
        component_entry("들어", "VV+EC"),
        component_entry("와", "VV"),
        component_entry("서", "EC"),
        component_entry("는", "JX"),
        component_entry("그러나", "MAJ"),
        component_entry("그러", "VV+EC"),
        component_entry("나", "VV+EF"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Verb),
        ..CompileOptions::default()
    };

    for (query, text) in [
        ("가다", "올라가"),
        ("나다", "생겨나"),
        ("오다", "들어와서는"),
    ] {
        let matcher =
            compile_with_full_pos_and_resource(query, options.clone(), Arc::clone(&resource));
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "source-aligned compound tail was rejected for {query} in {text}"
        );
    }

    let matcher = compile_with_full_pos_and_resource("나다", options, resource);
    assert!(
        matcher.find_at_with_meta("그러나".as_bytes(), 0).is_none(),
        "a whole modifier must outrank a graph-built predicate tail"
    );
}

#[test]
fn declared_compound_predicate_tails_survive_competing_modifiers() {
    let resource = component_resource_from_entries([
        component_entry("돌아오는", "MAG"),
        component_expression_entry(
            "돌아오는",
            "VV+EC+VV+ETM",
            "돌/VV/*+아/EC/*+오/VV/*+는/ETM/*",
        ),
        component_entry("걸어가는", "MAJ"),
        component_expression_entry(
            "걸어가는",
            "VV+EC+VV+ETM",
            "걸/VV/*+어/EC/*+가/VV/*+는/ETM/*",
        ),
    ]);
    for (query, text, surface) in [
        ("오다", "돌아오는 학생을 만났다.", "오는"),
        ("가다", "걸어가는 사람을 불렀다.", "가는"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let nfd_text = text.nfd().collect::<String>();
        let nfd_surface = surface.nfd().collect::<String>();
        for (text, surface) in [(text, surface), (&nfd_text, &nfd_surface)] {
            let expected = text.find(surface).expect("fixture contains the tail");
            let matches = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(matches.len(), 1, "{text}");
            assert_eq!(
                matches[0].span,
                expected..expected + surface.len(),
                "{text}",
            );
        }
    }
}

#[test]
fn compound_predicate_tail_rejects_a_terminal_adnominal_prefix() {
    let resource = component_resource_from_entries([
        component_entry("친", "VV+ETM"),
        component_entry("구", "EC"),
        component_entry("친구", "NNG"),
        component_entry("가", "JKS"),
        component_entry("가", "VV"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "가다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
        resource,
    );

    assert!(
        matcher.find_at_with_meta("친구가".as_bytes(), 0).is_none(),
        "a terminal adnominal ending must not continue into a connective ending"
    );

    let text = "그래 네가 가.";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("a token-initial imperative verb must remain searchable");
    let start = text
        .rfind('가')
        .expect("fixture must contain the imperative");
    assert_eq!(matched.span, start..start + "가".len());
}

#[test]
fn independent_verb_does_not_use_an_unaligned_whole_source_path() {
    let resource = component_resource_from_entries([
        component_expression_entry("빨라져", "VA+EC+VX+EC", "빠르/VA/*+아/EC/*+지/VX/*+어/EC/*"),
        component_expression_entry("알려진", "VV+EC+VX+ETM", "알리/VV/*+어/EC/*+지/VX/*+ᆫ/ETM/*"),
        component_expression_entry(
            "뚜렷해졌다",
            "XR+XSA+EC+VX+EP+EF",
            "뚜렷/XR/*+하/XSA/*+어/EC/*+지/VX/*+었/EP/*+다/EF/*",
        ),
        component_entry("사진", "NNG"),
    ]);
    let matcher = compile_with_full_pos_and_resource("지다", CompileOptions::default(), resource);

    for text in ["빨라져", "알려진", "뚜렷해졌다"] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "attached VX became a query target for {text}"
        );
    }
    assert!(matcher.find_at_with_meta("사진".as_bytes(), 0).is_none());
}

#[test]
fn independent_verb_does_not_use_a_split_derivational_source_path() {
    let resource = component_resource_from_entries([
        component_entry("뚜렷", "XR"),
        component_expression_entry("해졌", "XSA+EC+VX+EP", "하/XSA/*+어/EC/*+지/VX/*+었/EP/*"),
        component_entry("다", "EF"),
        component_entry("사진", "NNG"),
    ]);
    let matcher = compile_with_full_pos_and_resource("지다", CompileOptions::default(), resource);

    assert!(
        matcher
            .find_at_with_meta("뚜렷해졌다".as_bytes(), 0)
            .is_none()
    );
    assert!(matcher.find_at_with_meta("사진".as_bytes(), 0).is_none());
}

#[test]
fn adjacent_layout_preserves_competing_whole_analyses() {
    let noun = compile_with_full_pos(
        "새",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
    );
    let determiner = compile_with_full_pos(
        "새",
        CompileOptions {
            global_pos: Some(CoarsePos::Determiner),
            ..CompileOptions::default()
        },
    );
    let connective = compile_with_full_pos(
        "주다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    let connective_any = compile_with_full_pos(
        "주다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            boundary: BoundaryPolicy::Any,
            ..CompileOptions::default()
        },
    );
    let abbot = compile_with_full_pos(
        "주지",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
    );
    let emerge = compile_with_full_pos(
        "나다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    let adnominal = compile_with_full_pos(
        "걸다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    let particle_host = compile_with_full_pos(
        "학교",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
    );
    let adverb = compile_with_full_pos(
        "너무",
        CompileOptions {
            global_pos: Some(CoarsePos::Adverb),
            ..CompileOptions::default()
        },
    );
    let only = compile_with_full_pos(
        "단지",
        CompileOptions {
            global_pos: Some(CoarsePos::Adverb),
            ..CompileOptions::default()
        },
    );
    let pronoun = compile_with_full_pos(
        "제",
        CompileOptions {
            global_pos: Some(CoarsePos::Pronoun),
            ..CompileOptions::default()
        },
    );
    let numeral = compile_with_full_pos(
        "한",
        CompileOptions {
            global_pos: Some(CoarsePos::Numeral),
            ..CompileOptions::default()
        },
    );
    let hammer = compile_with_full_pos(
        "박다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    let hammer_any = compile_with_full_pos(
        "박다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            boundary: BoundaryPolicy::Any,
            ..CompileOptions::default()
        },
    );
    let beat = compile_with_full_pos(
        "박자",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
    );

    assert_eq!(
        noun.find_at_with_meta("새 기능".as_bytes(), 0)
            .unwrap()
            .span,
        0.."새".len()
    );
    assert!(
        determiner
            .find_at_with_meta("새 기능".as_bytes(), 0)
            .is_some()
    );
    assert_eq!(
        connective
            .find_at_with_meta("주지 스님".as_bytes(), 0)
            .unwrap()
            .span,
        0.."주지".len()
    );
    assert!(
        connective_any
            .find_at_with_meta("주지 스님".as_bytes(), 0)
            .is_some()
    );
    assert!(
        connective
            .find_at_with_meta("사탕을 주지 말자".as_bytes(), 0)
            .is_some()
    );
    assert!(abbot.find_at_with_meta("주지 스님".as_bytes(), 0).is_some());
    assert!(
        emerge
            .find_at_with_meta("나서 흥화문".as_bytes(), 0)
            .is_some()
    );
    assert!(
        adnominal
            .find_at_with_meta("건 사람".as_bytes(), 0)
            .is_some()
    );
    assert!(
        particle_host
            .find_at_with_meta("학교에서 새 문서".as_bytes(), 0)
            .is_some()
    );
    assert!(
        adverb
            .find_at_with_meta("너무 빨라도".as_bytes(), 0)
            .is_some()
    );
    assert!(only.find_at_with_meta("단지 바람".as_bytes(), 0).is_some());
    assert!(pronoun.find_at_with_meta("제 나라".as_bytes(), 0).is_some());
    assert!(numeral.find_at_with_meta("한 사람".as_bytes(), 0).is_some());
    assert!(numeral.find_at_with_meta("한 군데".as_bytes(), 0).is_some());
    // The count phrase and a verb with the connective -자 share this span.
    assert_eq!(
        hammer
            .find_at_with_meta("값이 한 박자 늦게 저장된다.".as_bytes(), 0)
            .unwrap()
            .span,
        "값이 한 ".len().."값이 한 박자".len()
    );
    assert!(
        hammer
            .find_at_with_meta("못을 박자 바로 고정됐다.".as_bytes(), 0)
            .is_some()
    );
    assert!(
        hammer_any
            .find_at_with_meta("값이 한 박자 늦게 저장된다.".as_bytes(), 0)
            .is_some()
    );
    assert!(
        beat.find_at_with_meta("값이 한 박자 늦게 저장된다.".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn determiner_accepts_a_complete_derived_nominal_phrase_in_the_next_token() {
    let resource = component_resource_from_entries([
        component_entry("전", "MM"),
        component_entry("전", "NNG"),
        component_entry("전", "NNB"),
        component_entry("가구", "NNG"),
        component_entry("별", "XSN"),
        component_entry("로", "JKB"),
        component_entry("는", "ETM"),
        component_entry("한다고", "VV+EF+EC"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "전",
        CompileOptions {
            global_pos: Some(CoarsePos::Determiner),
            ..CompileOptions::default()
        },
        resource,
    );

    assert!(
        matcher
            .find_at_with_meta("경우에는 전 가구별로".as_bytes(), 0)
            .is_some()
    );
    // A trailing surface shared with an adnominal ending does not select the next token's POS.
    assert_eq!(
        matcher
            .find_at_with_meta("경우에는 전 한다고".as_bytes(), 0)
            .unwrap()
            .span,
        "경우에는 ".len().."경우에는 전".len()
    );
}

#[test]
fn preceding_temporal_reference_preserves_the_determiner_and_noun() {
    let resource = component_resource_from_entries([
        component_entry("전", "MM"),
        component_entry("전", "NNG"),
        component_entry("방송", "NNG"),
        component_entry("국민", "NNG"),
        component_entry("배송", "NNG"),
        component_entry("직원", "NNG"),
        component_entry("이틀", "NNG"),
        component_entry("회원", "NNG"),
        component_entry("이", "JKS"),
        component_entry("끝나기", "VV+ETN"),
    ]);
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for pos in [CoarsePos::Determiner, CoarsePos::Noun] {
        let matcher = compile_with_full_pos_and_resource(
            "전",
            CompileOptions {
                global_pos: Some(pos),
                ..options.clone()
            },
            Arc::clone(&resource),
        );
        for text in [
            "이번 방송 전 국민이 시청했다.",
            "배송 전 직원이 확인했다.",
            "이틀 전 회원이 모였다.",
            "회의가 끝나기 전 직원이 바랐다.",
            "전 국민이 시청했다.",
        ] {
            let decomposed: String = text.nfd().collect();
            let decomposed_jeon: String = "전".nfd().collect();
            for (source, surface) in [(text, "전"), (&decomposed, &decomposed_jeon)] {
                let start = source.find(surface).unwrap();
                let ranges: Vec<_> = matcher
                    .find_all_with_meta(source.as_bytes())
                    .into_iter()
                    .map(|hit| hit.span)
                    .collect();
                let expected = start..start + surface.len();
                assert_eq!(ranges, std::slice::from_ref(&expected), "{pos:?} {source}");
            }
        }
    }
}

#[test]
fn attached_gopeuda_preserves_the_verb_beside_a_lexical_adjective() {
    let resource = component_resource_from_entries([
        component_entry("배", "VV"),
        component_entry("배고프", "VA"),
        component_entry("배고팠", "VA+EP"),
        component_entry("고", "EC"),
        component_entry("다", "EF"),
    ]);
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, text, surface) in [
        ("v:배다", "새끼를 배고프다.", "배고프다"),
        ("v:배다", "아기를 배고팠다.", "배고팠다"),
        ("v:배다", "향이 배고 싶다.", "배고"),
        ("adj:배고프다", "어제 배고팠다.", "배고팠다"),
        ("v:먹다", "빵을 먹고프다.", "먹고프다"),
        ("v:보다", "친구를 보고프면 연락해.", "보고프면"),
    ] {
        let matcher =
            compile_with_full_pos_and_resource(query, options.clone(), Arc::clone(&resource));
        let decomposed: String = text.nfd().collect();
        let decomposed_surface: String = surface.nfd().collect();
        for (source, needle) in [(text, surface), (&decomposed, &decomposed_surface)] {
            let start = source.find(needle).unwrap();
            let expected = start..start + needle.len();
            let ranges: Vec<_> = matcher
                .find_all_with_meta(source.as_bytes())
                .into_iter()
                .map(|hit| hit.span)
                .collect();
            assert_eq!(ranges, std::slice::from_ref(&expected), "{query} {source}");
        }
    }
}

#[test]
fn determiner_rejects_a_component_inside_a_derived_nominal_predicate() {
    let resource = component_resource_from_entries([
        component_entry("전", "MM"),
        component_entry("망", "NNG"),
        component_entry("전망", "NNG"),
        component_entry("해야", "XSV+EC"),
        component_expression_entry(
            "전망해야",
            "MM+NNG+XSV+EC",
            "전/MM/*+망/NNG/*+해야/XSV+EC/*",
        ),
        component_entry("가구", "NNG"),
        component_entry("별", "XSN"),
        component_entry("로", "JKB"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Determiner),
        ..CompileOptions::default()
    };
    let full_pos = compile_with_full_pos_and_resource("전", options.clone(), Arc::clone(&resource));
    let embedded = compile_embedded_with_resource("전", options, resource);

    for matcher in [&full_pos, &embedded] {
        assert!(
            matcher
                .find_at_with_meta("시대를 전망해야 한다.".as_bytes(), 0)
                .is_none()
        );
        assert!(
            matcher
                .find_at_with_meta("전 가구별로 조사했다.".as_bytes(), 0)
                .is_some()
        );
    }
}

#[test]
fn determiner_accepts_a_dependent_counter_in_embedded_and_full_pos_profiles() {
    let resource = component_resource_from_entries([
        component_entry("몇", "MM"),
        component_entry("몇", "NR"),
        component_entry("몇몇", "MM"),
        component_entry("년", "NNB"),
        component_entry("년", "NNBC"),
        component_entry("년", "XSN"),
        component_entry("년", "XR"),
        component_entry("사람", "NNG"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Determiner),
        ..CompileOptions::default()
    };
    let matchers = [
        compile_embedded_with_resource("몇", options.clone(), Arc::clone(&resource)),
        compile_with_full_pos_and_resource("몇", options, resource),
    ];

    for matcher in matchers {
        assert!(
            matcher
                .find_at_with_meta("그러나 지난 몇 년 동안 기다렸다.".as_bytes(), 0)
                .is_some()
        );
        assert!(
            matcher
                .find_at_with_meta("몇몇 사람이 왔다.".as_bytes(), 0)
                .is_none()
        );
    }
}

#[test]
fn runtime_nominal_component_remains_available_without_a_source_decomposition() {
    let matcher = compile_with_full_pos(
        "명사",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
    );

    assert!(
        matcher
            .find_at_with_meta("복합명사를".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn independent_mot_analyses_preserve_the_written_boundary() {
    let resource = component_resource_from_entries([
        component_entry("못", "MAG"),
        component_entry("못", "NNG"),
        component_entry("못했", "VA"),
        component_entry("못하", "VA"),
        component_entry("하다", "NNG"),
        component_entry("다", "EF"),
        component_entry("하", "VV"),
        component_entry("했", "VV+EP"),
        component_entry("겠", "EP"),
        component_entry("어요", "EF"),
        component_entry("박", "VV"),
        component_entry("았", "EP"),
    ]);
    let matches = |query: &str, text: &str| {
        compile_embedded_with_resource(query, CompileOptions::default(), Arc::clone(&resource))
            .find_at_with_meta(text.as_bytes(), 0)
            .is_some()
    };

    assert!(!matches("adv:못", "일을 못했다"));
    assert!(!matches("n:못", "일을 못했다"));
    assert!(!matches("n:못", "형보다 못하다"));
    assert!(matches("adv:못", "못 하겠어요"));
    assert!(matches("n:못", "못 하겠어요"));
    assert!(matches("adv:못", "일을 못 했다"));
    assert!(matches("n:못", "일을 못 했다"));
    assert!(matches("n:못", "못 박았어요"));
}

#[test]
fn smart_components_require_matching_pos_and_typed_token_paths() {
    let resource = component_resource_from_entries([
        component_entry("그", "NP"),
        component_entry("그", "MM"),
        component_entry("때", "NNG"),
        component_entry("그때", "NP"),
        component_entry("남", "NNG"),
        component_entry("남", "VV+EC"),
        component_entry("아있", "VV"),
        component_entry("는", "ETM"),
        component_entry("그러했", "VA+EP"),
        component_entry("던", "ETM"),
        component_entry("그", "VV"),
        component_entry("러", "EC"),
        component_entry("나", "VX+EF"),
        component_entry("그러나", "MAJ"),
        component_entry("진출", "NNG"),
        component_entry("한", "NNG"),
        component_entry("한", "XSV+ETM"),
        component_entry("일본기업들", "NNG"),
        component_entry("이", "JKS"),
    ]);
    let matches = |query: &str, pos, text: &str| {
        compile_embedded_with_resource(
            query,
            CompileOptions {
                global_pos: Some(pos),
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        )
        .find_at_with_meta(text.as_bytes(), 0)
        .is_some()
    };

    assert!(!matches(
        "남",
        CoarsePos::Pronoun,
        "그때부터 남아있는 사람들이 왔다."
    ));
    assert!(!matches(
        "그",
        CoarsePos::Determiner,
        "그러했던 것처럼 달라졌다."
    ));
    assert!(!matches(
        "나다",
        CoarsePos::Verb,
        "그러나 중남미 경제는 회복했다."
    ));
    assert!(!matches(
        "한",
        CoarsePos::Noun,
        "진출한 일본기업들이 늘었다."
    ));
    assert!(matches("그", CoarsePos::Pronoun, "그때부터 달라졌다."));
}

#[test]
fn whole_nominal_source_component_survives_a_shorter_particle_split() {
    let matcher = compile_embedded_with_component(
        "주의",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
    );
    let crossing = compile_embedded_with_component(
        "본주",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
    );

    assert!(
        matcher
            .find_at_with_meta("자본주의".as_bytes(), 0)
            .is_some()
    );
    assert!(
        crossing
            .find_at_with_meta("자본주의".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn unambiguous_source_compound_keeps_a_leading_component_before_particles() {
    let resource = component_resource_from_entries([
        component_entry("물", "NNG"),
        component_expression_entry("물줄기", "NNG", "물/NNG/*+줄기/NNG/*"),
        component_entry("는", "JX"),
    ]);
    let matcher = compile_embedded_with_resource(
        "물",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        resource,
    );

    assert!(
        matcher
            .find_at_with_meta("물줄기는".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn partial_particle_does_not_extend_into_derivation() {
    let resource = component_resource_from_entries([
        component_entry("자유로운", "NNP"),
        component_entry("로운가", "XSA+EF"),
        component_entry("가", "JKS"),
        component_entry("사사", "NNG"),
        component_entry("자유", "NNG"),
        component_entry("로", "JKB"),
        component_entry("는", "JX"),
        component_entry("로운", "XSA+ETM"),
        component_entry("로워", "XSA+EC"),
        component_entry("로웠", "XSA+EP"),
        component_entry("다", "EF"),
    ]);
    for (query, text, expected) in [
        ("n:사사", "사사로운", 0..6),
        ("n:자유", "자유로운", 0..6),
        ("n:자유", "자유로운가", 0..6),
        ("n:자유", "자유로워", 0..6),
        ("n:자유", "자유로웠다", 0..6),
        ("n:자유", "자유로", 0..9),
        ("n:자유", "자유로는", 0..12),
    ] {
        let matcher =
            compile_embedded_with_resource(query, CompileOptions::default(), Arc::clone(&resource));
        let hits = matcher.find_all_with_meta(text.as_bytes());
        assert_eq!(
            hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
            [expected],
            "{query} {text}"
        );
    }
}

#[test]
fn particle_before_copula_requires_a_nominal_host() {
    let resource = component_resource_from_entries([
        component_entry("수", "MM"),
        component_entry("수", "NNB"),
        component_entry("것", "NNB"),
        component_entry("실력", "NNG"),
        component_entry("뿐", "JX"),
        component_entry("뿐", "NNB"),
        component_entry("만큼", "JKB"),
        component_entry("만큼", "NNB"),
        component_entry("이", "VCP"),
        component_entry("었", "EP"),
        component_entry("다", "EF"),
    ]);
    for (query, text, expected) in [
        ("n:뿐", "것뿐이었다", None),
        ("n:뿐", "수뿐이었다", None),
        ("n:뿐", "실력뿐이었다", None),
        ("n:만큼", "실력만큼이었다", None),
        ("n:실력", "실력뿐이었다", Some(0..9)),
        ("n:뿐", "할 뿐이었다", Some(4..7)),
        ("n:만큼", "받은 만큼이었다", Some(7..13)),
    ] {
        let matcher =
            compile_embedded_with_resource(query, CompileOptions::default(), Arc::clone(&resource));
        let hits = matcher.find_all_with_meta(text.as_bytes());
        assert_eq!(
            hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
            expected.as_slice(),
            "{query} {text}"
        );
    }
}

#[test]
fn modifier_path_ends_before_the_consumed_particle() {
    let resource = component_resource_from_entries([
        component_entry("수", "NNB"),
        component_entry("수", "MM"),
        component_entry("너", "NP"),
        component_entry("너", "MM"),
        component_entry("네", "MM"),
        component_entry("네", "NP"),
        component_entry("대로", "JX"),
        component_entry("대", "NNG"),
        component_entry("대", "NNBC"),
        component_entry("로", "NNG"),
        component_entry("로", "JKB"),
        component_entry("밖에", "JX"),
        component_entry("밖", "NNG"),
        component_entry("에", "NNG"),
        component_entry("에", "JKB"),
        component_entry("만", "JX"),
        component_entry("만", "NNG"),
        component_entry("칠", "MM"),
        component_entry("칠", "NR"),
        component_entry("칠", "NNG"),
        component_entry("칠월", "NNG"),
        component_entry("월", "NNBC"),
        component_entry("월", "NNG"),
    ]);
    for (query, text, expected) in [
        ("n:월", "칠월에", Some(3..9)),
        ("n:대", "네대로", Some(3..9)),
        ("n:밖", "수밖에", None),
        ("n:밖", "너밖에", None),
        ("n:밖", "수밖에만", None),
        ("n:밖", "밖에", Some(0..6)),
        ("n:수", "수밖에", Some(0..9)),
    ] {
        let matcher =
            compile_embedded_with_resource(query, CompileOptions::default(), Arc::clone(&resource));
        let hits = matcher.find_all_with_meta(text.as_bytes());
        assert_eq!(
            hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
            expected.as_slice(),
            "{query} {text}"
        );
    }
}

#[test]
fn modifier_led_nominal_path_keeps_exact_tail_but_not_a_whole_adverb_component() {
    let resource = component_resource_from_entries([
        component_entry("어", "VV"),
        component_entry("느", "NNG"),
        component_entry("어느", "MM"),
        component_entry("어느", "NP"),
        component_entry("날", "NNG"),
        component_entry("날", "JKO"),
        component_entry("매", "MM"),
        component_entry("매", "NNG"),
        component_entry("일", "NNG"),
        component_entry("일", "JKO"),
        component_entry("매일", "MAG"),
        component_entry("아무", "MM"),
        component_entry("아무", "NP"),
        component_entry("나", "NP"),
        component_entry("나", "JKO"),
        component_entry("칠", "MM"),
        component_entry("칠", "NR"),
        component_entry("월", "NNG"),
        component_entry("월", "NNBC"),
        component_entry("소", "MM"),
        component_entry("소", "NNG"),
        component_entry("년", "NNG"),
        component_entry("년", "NNB"),
        component_entry("은", "JX"),
    ]);
    let day = compile_embedded_with_resource(
        "날",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        Arc::clone(&resource),
    );
    let every_day = compile_embedded_with_resource(
        "일",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        Arc::clone(&resource),
    );
    let anyone = compile_embedded_with_resource(
        "나",
        CompileOptions {
            global_pos: Some(CoarsePos::Pronoun),
            ..CompileOptions::default()
        },
        Arc::clone(&resource),
    );
    let month = compile_embedded_with_resource(
        "월",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        Arc::clone(&resource),
    );
    let year = compile_embedded_with_resource(
        "년",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        resource,
    );

    assert!(day.find_at_with_meta("어느날".as_bytes(), 0).is_some());
    assert!(every_day.find_at_with_meta("매일".as_bytes(), 0).is_none());
    assert!(anyone.find_at_with_meta("아무나".as_bytes(), 0).is_none());
    assert!(month.find_at_with_meta("칠월".as_bytes(), 0).is_some());
    assert!(year.find_at_with_meta("소년은".as_bytes(), 0).is_none());
}

#[test]
fn mixed_cardinal_copulas_keep_the_unit_boundary() {
    let plan = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("개", "NNBC"),
            component_entry("대", "NNBC"),
            component_entry("명", "NNBC"),
            component_entry("조", "NNBC"),
        ]),
    );
    for (count, unit, ending, expected) in [
        ("2백37", "개", "다", "다"),
        ("3천45", "대", "다", "다"),
        ("3천2백38", "개", "죠", "개죠"),
        ("1백43", "대", "냐", "대냐"),
        ("2만3천", "명", "이다", "이다"),
        ("37", "개", "죠", "개죠"),
        ("3", "조", "죠", "조죠"),
        ("3천5", "조", "죠", "조죠"),
    ] {
        let text = format!("{count}{unit}{ending}");
        let spans = plan.find_all_with_meta(text.as_bytes());
        let start = text.len() - expected.len();
        assert_eq!(spans.len(), 1, "{text}");
        assert_eq!(spans[0].span, start..text.len(), "{text}");
        assert_eq!(spans[0].atoms[0].core.start, start, "{text}");
    }
    // 자릿값 역전, 수량 중간의 일반 글자, 받침 뒤 생략과 불완전한 경계를 거부한다.
    for text in ["1백2천3개다", "1강3개죠", "2백37명다", "2백37개다음"] {
        assert!(
            plan.find_all_with_meta(text.as_bytes()).is_empty(),
            "{text}"
        );
    }
}

#[test]
fn mixed_cardinals_license_attached_units_and_complete_endings() {
    let resource = component_resource_from_entries([
        component_entry("개", "NNBC"),
        component_entry("명", "NNBC"),
        component_entry("을", "JKO"),
        component_entry("를", "JKO"),
    ]);
    for (unit, count, consumed, tail) in [
        ("개", "1백43", "개", ""),
        ("개", "38", "개", "였다"),
        ("개", "3천2백38", "개", "씩"),
        ("개", "3천2백38", "개", "였다"),
        ("명", "2천7", "명을", ""),
        ("명", "2만3천", "명", "이었다"),
        ("개", "1백43", "개를", ""),
    ] {
        let plan = compile_embedded_with_resource(
            unit,
            CompileOptions {
                global_pos: Some(CoarsePos::Noun),
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let text = format!("{count}{consumed}{tail}");
        assert_eq!(
            plan.find_all_with_meta(text.as_bytes())
                .into_iter()
                .map(|m| m.span)
                .collect::<Vec<_>>(),
            vec![count.len()..count.len() + consumed.len()],
            "{text}"
        );
        // 자릿값이 증가하거나 수량이 아닌 글자가 끼면 단위의 앞말로 인정하지 않는다.
        for invalid in ["2만억", "1백2천", "1강3"] {
            let bad = format!("{invalid}{consumed}{tail}");
            assert!(plan.find_at_with_meta(bad.as_bytes(), 0).is_none(), "{bad}");
        }
    }
    let automatic = compile_embedded_with_resource("개", CompileOptions::default(), resource);
    for (text, start) in [("38개였다", 2), ("1백43개였다", 6)] {
        assert_eq!(
            automatic
                .find_at_with_meta(text.as_bytes(), 0)
                .map(|m| m.span),
            Some(start..start + 3)
        );
    }
    // 받침 없는 단위 뒤의 목적격 오류와 미완성 서술에는 부분 일치가 없어야 한다.
    for invalid in ["1백43개을", "3천2백38개였"] {
        assert!(
            automatic.find_at_with_meta(invalid.as_bytes(), 0).is_none(),
            "{invalid}"
        );
    }
}

#[test]
fn counted_common_nouns_preserve_components_and_particle_boundaries() {
    let resource = component_resource_from_entries([
        component_entry("세기", "NNG"),
        component_entry("사단", "NNG"),
        component_entry("인", "XSN"),
        component_entry("적", "XSN"),
        component_entry("경", "XSN"),
    ]);
    for (query, text, expected) in [
        ("세기", "14세기인이었던", Some(2..8)),
        ("n:세기", "14세기인에게", Some(2..8)),
        ("세기", "14세기가", Some(2..11)),
        ("세기", "14세기였다", Some(2..8)),
        ("사단", "3사단인에게", Some(1..7)),
        ("세기", "14세기인를", None),
        ("사단", "3사단경", None),
    ] {
        let matcher =
            compile_embedded_with_resource(query, CompileOptions::default(), Arc::clone(&resource));
        let hits = matcher.find_all_with_meta(text.as_bytes());
        assert_eq!(
            hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
            expected.as_slice(),
            "{query} {text}"
        );
    }
}

#[test]
fn calendar_units_preserve_auto_and_forced_noun_boundaries() {
    let resource = component_resource_from_entries([
        component_entry("월", "NNBC"),
        component_entry("일", "NNBC"),
        component_entry("생", "XSN"),
        component_entry("에", "JKB"),
        component_entry("의", "JKG"),
    ]);
    for (query, text, expected) in [
        ("일", "7월4일생의", Some(5..8)),
        ("월", "7월생의", Some(1..4)),
        ("n:일", "7월4일생의", Some(5..8)),
        ("일", "7월4일에", Some(5..11)),
        ("월", "7월4일에", Some(1..4)),
        ("월", "4일7월에", None),
        ("일", "7월4일생를", None),
    ] {
        let matcher =
            compile_embedded_with_resource(query, CompileOptions::default(), Arc::clone(&resource));
        let hits = matcher.find_all_with_meta(text.as_bytes());
        assert_eq!(
            hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
            expected.as_slice(),
            "{query} {text}"
        );
    }
}

#[test]
fn numeric_unit_path_keeps_only_a_dependent_noun_tail() {
    let resource = component_resource_from_entries([
        component_entry("년", "NNBC"),
        component_entry("간", "NNB"),
        component_entry("시", "NNBC"),
        component_entry("시간", "NNBC"),
        component_entry("명", "NNBC"),
        component_entry("사", "NNG"),
        component_entry("명사", "NNG"),
        component_entry("의", "JKG"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Noun),
        ..CompileOptions::default()
    };
    let year = compile_embedded_with_resource("년", options.clone(), Arc::clone(&resource));
    let period = compile_embedded_with_resource("간", options.clone(), Arc::clone(&resource));
    let time = compile_embedded_with_resource("시간", options.clone(), Arc::clone(&resource));
    let ordinary_tail = compile_embedded_with_resource("사", options, resource);

    assert!(year.find_at_with_meta("1년간".as_bytes(), 0).is_some());
    assert_eq!(
        year.find_at_with_meta("1,500여 년간".as_bytes(), 0)
            .map(|matched| matched.span),
        Some("1,500여 ".len().."1,500여 년".len())
    );
    assert_eq!(
        year.find_at_with_meta("3 년간의".as_bytes(), 0)
            .map(|matched| matched.span),
        Some("3 ".len().."3 년".len())
    );
    // A comma between the number and the unit must not license the spaced path.
    assert!(year.find_at_with_meta("3, 년간".as_bytes(), 0).is_none());
    assert!(period.find_at_with_meta("1년간".as_bytes(), 0).is_some());
    assert!(period.find_at_with_meta("1년간의".as_bytes(), 0).is_some());
    assert!(time.find_at_with_meta("10시간".as_bytes(), 0).is_some());
    assert!(
        ordinary_tail
            .find_at_with_meta("197명사".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn compiled_predicate_plan_applies_ending_pos_requirements() {
    let verb = compile("가다", CompileOptions::default());
    let adjective = compile("예쁘다", CompileOptions::default());

    let imperative = verb.find_at_with_meta("어서 가라".as_bytes(), 0).unwrap();
    let exclamative = adjective
        .find_at_with_meta("꽃이 예뻐라".as_bytes(), 0)
        .unwrap();
    assert!(imperative.atoms[0].origins.iter().any(|origin| {
        origin
            .rule_path
            .iter()
            .any(|rule| rule.as_str() == "ending.imperative-ra")
    }));
    assert!(exclamative.atoms[0].origins.iter().any(|origin| {
        origin
            .rule_path
            .iter()
            .any(|rule| rule.as_str() == "ending.exclamative-aoeora")
    }));
}

#[test]
fn explicit_pos_smart_connective_ji_recovers_only_a_right_edge_suffix() {
    let explicit = compile(
        "주다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            ..CompileOptions::default()
        },
    );
    assert!(
        explicit
            .find_at_with_meta("나무를 심어주지".as_bytes(), 0)
            .is_some()
    );
    assert!(
        explicit
            .find_at_with_meta("나무를 심어주지는".as_bytes(), 0)
            .is_none()
    );

    let untagged = compile("주다", CompileOptions::default());
    assert!(
        untagged
            .find_at_with_meta("나무를 심어주지".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn compiled_predicate_plan_rejects_a_surface_attached_as_a_particle() {
    let matcher = compile("가다", CompileOptions::default());

    assert!(
        matcher
            .find_at_with_meta("친구가 먹었다.".as_bytes(), 0)
            .is_none()
    );
    assert!(
        matcher
            .find_at_with_meta("친구가 간다.".as_bytes(), 0)
            .is_some()
    );
    assert!(
        matcher
            .find_at_with_meta("어르신이 가셨다.".as_bytes(), 0)
            .is_some()
    );
    assert!(
        matcher
            .find_at_with_meta("내일 가십니다.".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn inflection_adverb_plan_matches_only_auxiliary_particles() {
    let matcher = compile("빨리", CompileOptions::default());

    for text in ["일을 빨리도 끝냈다.", "빨리는 끝냈다."] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "default inflection rejected the adverb-particle structure in {text}"
        );
    }
    assert!(
        matcher
            .find_at_with_meta("빨리가 답이다.".as_bytes(), 0)
            .is_none()
    );

    let literal = compile(
        "빨리",
        CompileOptions {
            expand: ExpandMode::Literal,
            ..CompileOptions::default()
        },
    );
    assert!(
        literal
            .find_at_with_meta("일을 빨리도 끝냈다.".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn dictionary_adverbial_i_requires_an_attested_adverb_structure() {
    let mut lexicons = Lexicons::embedded().expect("embedded lexicons must be valid");
    lexicons
        .load_enriched_predicates(
            "fixture.tsv",
            concat!(
                "lemma\tpos\talternation\tflags\toverrides\n",
                "빠르다\tVA\tSurfaceOnly\t\tlexical.dictionary-adverbial-i=빨리\n",
                "같다\tVA\tSurfaceOnly\t\tlexical.dictionary-adverbial-i=같이\n",
                "없다\tVA\tSurfaceOnly\t\tlexical.dictionary-adverbial-i=없이\n",
            ),
        )
        .expect("dictionary adverbial fixture must load");
    let lexicons = Arc::new(lexicons);
    let resource = component_resource_from_entries([
        component_entry("빨리", "MAG"),
        component_entry("같이", "MAG"),
        component_entry("없이", "MAG"),
        component_expression_entry("친구같이", "NNG+JKB", "친구/NNG/*+같이/JKB/*"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Adjective),
        ..CompileOptions::default()
    };

    for (query, text) in [
        ("빠르다", "빨리 끝냈다."),
        ("같다", "같이 움직였다."),
        ("없다", "없이 진행했다."),
    ] {
        let matcher = compile_with_lexicons_and_resource(
            query,
            options.clone(),
            Arc::clone(&lexicons),
            Arc::clone(&resource),
        );
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "dictionary adverbial rejected {text}"
        );
    }

    let text = "친구같이 행동했다.";
    let matcher = compile_with_lexicons_and_resource(
        "같다",
        options,
        Arc::clone(&lexicons),
        Arc::clone(&resource),
    );
    assert!(
        matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
        "dictionary adverbial accepted a non-adverb structure in {text}"
    );
}

#[test]
fn adverb_particle_hosts_and_transitions_cover_complete_families() {
    let adverb_options = CompileOptions {
        global_pos: Some(CoarsePos::Adverb),
        ..CompileOptions::default()
    };
    let maybe = compile("혹시", adverb_options.clone());
    let far = compile("멀리", adverb_options.clone());
    let actually = compile("실제로", adverb_options);

    assert!(maybe.find_at_with_meta("혹시나".as_bytes(), 0).is_some());
    for text in ["멀리까지도", "멀리까지만", "멀리까지는"] {
        assert!(
            far.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "adverb particle graph rejected {text}"
        );
    }
    assert!(
        actually
            .find_at_with_meta("실제로는커녕".as_bytes(), 0)
            .is_some()
    );
    assert!(maybe.find_at_with_meta("혹시가".as_bytes(), 0).is_none());
    assert!(
        actually
            .find_at_with_meta("실제로커녕".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn adverb_particle_chain_survives_a_competing_nominal_particle_path() {
    let resource = component_resource_from_entries([
        component_entry("실제", "NNG"),
        component_entry("로", "JKB"),
        component_entry("는", "JX"),
        component_entry("가", "JKS"),
    ]);
    let matcher = compile_embedded_with_resource(
        "실제로",
        CompileOptions {
            global_pos: Some(CoarsePos::Adverb),
            ..CompileOptions::default()
        },
        resource,
    );

    assert!(
        matcher
            .find_at_with_meta("실제로는".as_bytes(), 0)
            .is_some()
    );
    assert!(
        matcher
            .find_at_with_meta("실제로가".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn whole_adverb_survives_a_competing_nominal_particle_path() {
    let resource = component_resource_from_entries([
        component_entry("불티", "NNG"),
        component_entry("같이", "JKB"),
        component_entry("는", "JX"),
        component_entry("사람", "NNG"),
        component_entry("를", "JKO"),
    ]);
    let matcher = compile_embedded_with_resource(
        "불티같이",
        CompileOptions {
            global_pos: Some(CoarsePos::Adverb),
            ..CompileOptions::default()
        },
        resource,
    );
    for text in ["불티같이", "불티같이는"] {
        let hit = matcher.find_at_with_meta(text.as_bytes(), 0).expect(text);
        assert_eq!(hit.span, 0..text.len());
    }
    for text in ["불티같이를", "불티같이사람", "앞불티같이"] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "{text}"
        );
    }
}

#[test]
fn compiled_plans_reject_unlicensed_predicate_and_particle_surfaces() {
    let pretty = compile("예쁘다", CompileOptions::default());
    assert!(
        pretty
            .find_at_with_meta("꽃이 예쁜 모습이다".as_bytes(), 0)
            .is_some()
    );
    assert!(
        pretty
            .find_at_with_meta("꽃이 예쁘어 보인다".as_bytes(), 0)
            .is_none()
    );

    let see = compile(
        "보다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            boundary: BoundaryPolicy::Any,
            ..CompileOptions::default()
        },
    );
    assert!(
        see.find_at_with_meta("방을 보로 가다".as_bytes(), 0)
            .is_none()
    );

    let road = compile("길", CompileOptions::default());
    assert!(
        road.find_at_with_meta("길로 들어섰다".as_bytes(), 0)
            .is_some()
    );
    assert!(
        road.find_at_with_meta("길으로 들어섰다".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn compiled_nominal_plan_keeps_core_and_consumed_particle_span() {
    let matcher = compile("사용자", CompileOptions::default());
    let text = "사용자들에게 알렸다.";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("compiled nominal plan should consume a particle chain");

    assert_eq!(&text[matched.atoms[0].core.clone()], "사용자");
    assert_eq!(&text[matched.atoms[0].token.clone()], "사용자들에게");
    assert!(
        matched.atoms[0].origins[0]
            .rule_path
            .iter()
            .any(|rule| rule.as_str() == "particle.plural")
    );
}

#[test]
fn compiled_nominal_plan_enforces_particle_transitions() {
    let matcher = compile("사용자", CompileOptions::default());

    for text in ["사용자는은", "사용자도만"] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "accepted forbidden particle chain {text}"
        );
    }
}

#[test]
fn compiled_nominal_plan_covers_particle_transition_families() {
    let matcher = compile("사용자", CompileOptions::default());

    for text in [
        "사용자까지도 왔다.",
        "사용자까지만 왔다.",
        "사용자까지는 왔다.",
        "사용자까지만은 허용한다.",
        "사용자로부터의 요청이다.",
        "사용자에게로 보냈다.",
        "사용자에서부터 시작했다.",
        "사용자에의 의존이다.",
        "사용자조차도 동의했다.",
        "사용자마저도 동의했다.",
        "사용자들로부터의 요청이다.",
        "사용자로서도 참여했다.",
        "사용자로써는 부족하다.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "rejected particle transition family: {text}"
        );
    }
    for text in [
        "사용자는에게",
        "사용자도까지",
        "사용자까지도만",
        "사용자들로부터까지만",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "accepted forbidden or overlong particle chain: {text}"
        );
    }
}

#[test]
fn forced_nominal_host_consumes_a_complete_particle_chain_without_a_dictionary_entry() {
    let resource = component_resource_from_entries([
        component_entry("신", "NNG"),
        component_entry("조", "NNG"),
        component_entry("어", "NNG"),
        component_entry("는", "JX"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "신조어",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        resource,
    );

    for valid in ["신조어는 늘어난다.", "신조어로써도 쓰인다."] {
        assert!(
            matcher.find_at_with_meta(valid.as_bytes(), 0).is_some(),
            "rejected forced nominal particle host {valid:?}"
        );
    }
    for invalid in ["신조어하다", "옛신조어는"] {
        assert!(
            matcher.find_at_with_meta(invalid.as_bytes(), 0).is_none(),
            "accepted invalid forced nominal continuation {invalid:?}"
        );
    }
}

#[test]
fn any_nominal_phrase_keeps_a_particle_free_path_at_the_next_atom() {
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Noun),
        boundary: BoundaryPolicy::Any,
        ..CompileOptions::default()
    };
    for query in ["예금 이자", "예금 (이자 | 이론)"] {
        let matcher = compile_with_full_pos(query, options.clone());
        for (text, first_end, second_start, end) in [
            ("예금이자를 받았다.", 6, 6, 15),
            ("예금이 이자를 낳았다.", 9, 10, 19),
        ] {
            let matched = matcher.find_at_with_meta(text.as_bytes(), 0).unwrap();
            assert_eq!(matched.atoms[0].token, 0..first_end, "{query}: {text}");
            assert_eq!(matched.atoms[1].token, second_start..end, "{query}: {text}");
        }
        assert!(
            matcher
                .find_at_with_meta("예금이자".as_bytes(), 0)
                .is_some()
        );
        assert!(
            matcher
                .find_at_with_meta("예금이 자를".as_bytes(), 0)
                .is_none()
        );
    }
}

#[test]
fn smart_phrase_matches_a_joined_nominal_modifier_at_its_exact_boundary() {
    let resource = component_resource_from_entries([
        component_entry("따뜻", "XR"),
        component_entry("한", "XSA+ETM"),
        component_entry("강조", "NNG"),
        component_entry("의", "JKG"),
        component_entry("구름", "NNG"),
        component_entry("허위", "NNG"),
        component_entry("말", "NNG"),
        component_entry("는", "JX"),
        component_entry("은", "JX"),
        component_entry("강조의말", "NNP"),
    ]);
    for (query, joined, spaced, joined_head_end, spaced_head_end) in [
        ("따뜻한 구름", "따뜻한구름은", "따뜻한 구름은", 18, 19),
        ("강조의 허위", "강조의허위는", "강조의 허위는", 18, 19),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions::default(),
            Arc::clone(&resource),
        );
        for (text, head_start, head_end) in
            [(joined, 9, joined_head_end), (spaced, 10, spaced_head_end)]
        {
            let matched = matcher.find_at_with_meta(text.as_bytes(), 0).unwrap();
            assert_eq!(matched.atoms[0].token, 0..9, "{text}");
            assert_eq!(matched.atoms[1].token, head_start..head_end, "{text}");
        }
    }
    let competing_name = compile_with_full_pos_and_resource(
        "강조의 말",
        CompileOptions::default(),
        Arc::clone(&resource),
    );
    assert!(
        competing_name
            .find_at_with_meta("강조의 말".as_bytes(), 0)
            .is_some()
    );
    assert!(
        competing_name
            .find_at_with_meta("강조의말".as_bytes(), 0)
            .is_none()
    );
    let modifier =
        compile_with_full_pos_and_resource("강조의 허위", CompileOptions::default(), resource);
    // An unrelated prefix or a non-nominal tail cannot establish this modifier.
    for text in ["재강조의허위", "강조의허위뿜"] {
        assert!(
            modifier.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "{text}"
        );
    }
}

#[test]
fn smart_nominal_phrase_preserves_a_noun_that_overlaps_the_particle_path() {
    let matcher = compile_with_full_pos_and_resource(
        "상대성 이론",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("상대성", "NNG"),
            component_entry("이론", "NNG"),
            component_entry("이", "JKS"),
            component_entry("론", "JKB+JX"),
            component_entry("을", "JKO"),
        ]),
    );
    for (text, second_start, end) in [
        ("상대성이론", 9, 15),
        ("상대성이론을", 9, 18),
        ("상대성 이론", 10, 16),
    ] {
        let found = matcher.find_at_with_meta(text.as_bytes(), 0).unwrap();
        assert_eq!(found.atoms[0].token, 0..9);
        assert_eq!(found.atoms[1].token, second_start..end);
    }
    assert!(
        matcher
            .find_at_with_meta("상대성이 론".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn composed_nominal_query_matches_a_contiguous_multi_node_subpath() {
    let prefix = compile_with_full_pos_and_resource(
        "경영전략",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("경영", "NNG"),
            component_entry("전략", "NNG"),
            component_entry("시스템", "NNG"),
        ]),
    );
    let internal = compile_with_full_pos_and_resource(
        "회사측",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("선박", "NNG"),
            component_entry("회사", "NNG"),
            component_entry("측", "NNG"),
            component_entry("에서", "JKB"),
            component_entry("는", "JX"),
        ]),
    );

    assert!(
        prefix
            .find_at_with_meta("경영전략시스템".as_bytes(), 0)
            .is_some()
    );
    assert!(
        internal
            .find_at_with_meta("선박회사측에서는".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn compound_final_query_keeps_plural_and_stops_before_copula() {
    let resource = component_resource_from_entries([
        component_entry("논리", "NNG"),
        component_entry("실증주의", "NNG"),
        component_entry("자", "NNG"),
        component_entry("들", "XSN"),
        component_entry("도", "JX"),
    ]);
    for query in ["실증주의자", "n:실증주의자"] {
        let matcher =
            compile_embedded_with_resource(query, CompileOptions::default(), Arc::clone(&resource));
        for (text, expected) in [
            ("논리실증주의자들도", Some(6..27)),
            ("논리실증주의자들이었다", Some(6..24)),
            ("논리실증주의자들를", None),
            ("논리실증주의자였다", Some(6..21)),
        ] {
            let hits = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(
                hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>(),
                expected.as_slice(),
                "{query} {text}"
            );
            if let Some(hit) = hits.first() {
                assert_eq!(hit.atoms[0].core, 6..21);
            }
        }
    }
}

#[test]
fn composed_nominal_query_rejects_one_node_and_predicate_suffix_paths() {
    let one_node = compile_with_full_pos_and_resource(
        "옆",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("빙원", "NNG"),
            component_entry("옆", "NNG"),
            component_entry("에", "JKB"),
        ]),
    );
    let predicate_suffix = compile_with_full_pos_and_resource(
        "잠식당",
        CompileOptions {
            global_pos: Some(CoarsePos::Noun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("잠식", "NNG"),
            component_entry("당", "NNG"),
            component_entry("하", "XSV"),
            component_entry("기", "ETN"),
            component_entry("잠식당하기", "NNP"),
        ]),
    );

    assert!(
        one_node
            .find_at_with_meta("빙원옆에".as_bytes(), 0)
            .is_none()
    );
    assert!(
        predicate_suffix
            .find_at_with_meta("잠식당하기".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn compiled_nominal_plan_composes_particle_chains_with_copula_grammar() {
    let matcher = compile("사용자", CompileOptions::default());
    let structural = compile_with_full_pos_and_resource(
        "n:사용자",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("사용자", "NNG"),
            component_entry("만", "JX"),
            component_entry("까지", "JX"),
            component_entry("이", "JKS"),
            component_entry("이", "VCP"),
            component_entry("었", "EP"),
            component_entry("다", "EF"),
        ]),
    );
    for plan in [&matcher, &structural] {
        for (text, expected) in [
            ("사용자만이었다", "사용자만"),
            ("사용자만이다", "사용자만"),
            ("사용자뿐만이다", "사용자뿐만"),
            ("사용자까지다", "사용자까지"),
            ("사용자만이", "사용자만이"),
        ] {
            let hits = plan.find_all_with_meta(text.as_bytes());
            assert_eq!(
                hits.into_iter().map(|hit| hit.span).collect::<Vec<_>>(),
                vec![0..expected.len()],
                "{text}"
            );
        }
    }

    for text in [
        "대상은 사용자뿐이다.",
        "대상은 사용자뿐만이다.",
        "범위는 사용자까지다.",
        "범위는 사용자로부터였다.",
        "대상은 사용자뿐이었다.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "rejected nominal-particle-copula structure: {text}"
        );
    }
    for text in [
        "대상은 사용자뿐다.",
        "대상은 사용자뿐였다.",
        "대상은 사용자뿐이.",
        "대상은 사용자뿐도만이다.",
        "범위는 사용자까지였.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "accepted invalid nominal-particle-copula structure: {text}"
        );
    }
}

#[test]
fn overt_copula_na_requires_a_word_boundary() {
    // 표준국어대사전 58355. 지정사 어간 이-와 연결 어미 -나의 경계를 구분한다.
    let copula = compile("adj:이다", CompileOptions::default());
    for (text, start) in [("학생이나 일을 한다.", 6), ("사용자이나, 권한이 없다.", 9)]
    {
        let matches = copula.find_all_with_meta(text.as_bytes());
        assert_eq!(matches.len(), 1, "{text}");
        assert_eq!(matches[0].atoms[0].core, start..start + 3);
        assert_eq!(matches[0].atoms[0].token, start..start + 6);
    }
    for text in ["학생이나마 참여한다.", "사용자이나마 남았다."] {
        assert!(
            copula.find_all_with_meta(text.as_bytes()).is_empty(),
            "{text}"
        );
    }
}

#[test]
fn compiled_nominal_plan_covers_dictionary_consensus_particle_families() {
    let matcher = compile("사용자", CompileOptions::default());

    for text in [
        "사용자께서 오셨다.",
        "사용자같이 처리한다.",
        "사용자대로 둔다.",
        "사용자더러 말했다.",
        "사용자마다 다르다.",
        "사용자만큼 빠르다.",
        "사용자밖에 없다.",
        "사용자보고 말했다.",
        "사용자보다 빠르다.",
        "사용자뿐 남았다.",
        "사용자처럼 행동한다.",
        "사용자커녕 아무도 없다.",
        "사용자께서는 오셨다.",
        "사용자뿐만 남았다.",
        "사용자는커녕 아무도 없다.",
        "사용자들마다 다르다.",
        "사용자보다도 빠르다.",
        "사용자나 관리자가 처리한다.",
        "사용자나마 남았다.",
        "사용자라도 처리한다.",
        "관리자와 같은 권한을 가진 사용자이라도 본인 확인은 필요하다.",
        "사용자랑 관리자가 처리한다.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "rejected dictionary particle family: {text}"
        );
    }
    // 모음 뒤 조사 이나는 거절하되, 지정사 이-와 연결 어미 -나 앞의 명사는 보존한다.
    let particles = kfind_morph::ParticleVerifier::default();
    assert!(particles.verify_exact("사용자", "이나").is_none());
    assert!(particles.verify_exact("학생", "이나").is_some());
    let found = matcher
        .find_at_with_meta("사용자이나".as_bytes(), 0)
        .unwrap();
    assert_eq!(found.atoms[0].token, 0.."사용자".len());
    for text in ["사용자이나마", "사용자이랑", "사용자은커녕", "사용자ㄴ커녕"]
    {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "accepted invalid dictionary particle allomorph: {text}"
        );
    }
}

#[test]
fn compiled_gi_nominalizer_consumes_only_valid_particle_chains() {
    for boundary in [BoundaryPolicy::Smart, BoundaryPolicy::Token] {
        let matcher = compile(
            "걷다",
            CompileOptions {
                boundary,
                ..CompileOptions::default()
            },
        );
        for (text, token) in [
            ("매일 걷기가 즐겁다.", "걷기가"),
            ("오래 걷기를 권했다.", "걷기를"),
            ("걷기에서도 배운다.", "걷기에서도"),
        ] {
            let matched = matcher
                .find_at_with_meta(text.as_bytes(), 0)
                .unwrap_or_else(|| panic!("rejected nominalized particle chain {text}"));
            let atom = &matched.atoms[0];
            assert_eq!(&text[atom.token.clone()], token);
            assert!(
                atom.origins[0]
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "ending.nominalizer-gi")
            );
            assert!(
                atom.origins[0]
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str().starts_with("particle."))
            );
        }

        for text in [
            "걷기이 어렵다.",
            "걷기을 권했다.",
            "걷기으로 충분하다.",
            "걷기가를 권했다.",
        ] {
            assert!(
                matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
                "accepted invalid nominalized particle chain {text}"
            );
        }
    }
}

#[test]
fn compiled_mieum_nominalizer_consumes_only_valid_particle_chains() {
    for boundary in [BoundaryPolicy::Smart, BoundaryPolicy::Token] {
        let matcher = compile(
            "걷다",
            CompileOptions {
                boundary,
                ..CompileOptions::default()
            },
        );
        for (text, token) in [
            ("매일 걸음이 이어진다.", "걸음이"),
            ("오랜 걸음을 기록했다.", "걸음을"),
            ("걸음에서도 특징이 드러난다.", "걸음에서도"),
            ("걸음으로 건강을 지킨다.", "걸음으로"),
        ] {
            let matched = matcher
                .find_at_with_meta(text.as_bytes(), 0)
                .unwrap_or_else(|| panic!("rejected nominalized particle chain {text}"));
            let atom = &matched.atoms[0];
            assert_eq!(&text[atom.token.clone()], token);
            assert!(
                atom.origins[0]
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "ending.nominalizer")
            );
            assert!(
                atom.origins[0]
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str().starts_with("particle."))
            );
        }

        for text in [
            "걸음가 이어진다.",
            "걸음를 기록했다.",
            "걸음로 건강을 지킨다.",
            "걸음이를 기록했다.",
        ] {
            assert!(
                matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
                "accepted invalid nominalized particle chain {text}"
            );
        }
    }
}

#[test]
fn compiled_mieum_nominalizer_keeps_same_syllable_composition() {
    let resource = component_resource_from_entries([
        component_entry("봄", "NNG"),
        component_entry("이름", "NNG"),
        component_entry("으로써", "JKB"),
    ]);
    for (query, text) in [("보다", "봄으로써"), ("이르다", "이름으로써")] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions::default(),
            Arc::clone(&resource),
        );
        let matched = matcher
            .find_at_with_meta(text.as_bytes(), 0)
            .unwrap_or_else(|| panic!("rejected composed nominalizer {query:?} in {text:?}"));
        assert_eq!(&text[matched.atoms[0].token.clone()], text);
        assert!(matched.atoms[0].origins.iter().any(|origin| {
            origin
                .rule_path
                .iter()
                .any(|rule| rule.as_str() == "ending.nominalizer")
        }));
    }

    let matcher = compile_with_full_pos_and_resource(
        "보다",
        CompileOptions::default(),
        Arc::clone(&resource),
    );
    for invalid in ["봄가", "봄으로써를"] {
        assert!(
            matcher.find_at_with_meta(invalid.as_bytes(), 0).is_none(),
            "accepted invalid composed nominalizer chain {invalid:?}"
        );
    }
}

#[test]
fn any_boundary_keeps_invalid_suffix_candidates_and_extends_valid_tokens() {
    let matcher = compile(
        "걷다",
        CompileOptions {
            boundary: BoundaryPolicy::Any,
            ..CompileOptions::default()
        },
    );
    let valid = "걷기가";
    let matched = matcher
        .find_at_with_meta(valid.as_bytes(), 0)
        .expect("any boundary should retain a valid nominalizer candidate");
    assert_eq!(&valid[matched.atoms[0].token.clone()], valid);
    assert!(matcher.find_at_with_meta("걷기을".as_bytes(), 0).is_some());
}

#[test]
fn compiled_phrase_plan_joins_verified_atoms_without_a_surface_product() {
    let mut options = CompileOptions::default();
    options.phrase.max_gap = 4;
    let matcher = compile("권한 검증하다", options);
    let text = "권한을 먼저 검증했다";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("compiled phrase should join atom spans");

    assert_eq!(matched.atoms.len(), 2);
    assert_eq!(matched.span, 0..text.len());
}

#[test]
fn compiled_canonical_plan_matches_nfd_inflection() {
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matcher = compile("걷다", options);
    let text = "천천히 걸었습니다".nfd().collect::<String>();

    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("canonical plan should verify an NFD continuation");
    assert_eq!(matched.span.end, text.len());
}

#[test]
fn compiled_vcp_plan_accepts_corpus_attestations_and_licensed_contraction() {
    let matcher = compile("이다", CompileOptions::default());

    for fixture in VCP_BOUNDARY_FIXTURES
        .iter()
        .filter(|fixture| fixture.gold_vcp)
    {
        assert!(
            matcher
                .find_at_with_meta(fixture.text.as_bytes(), 0)
                .is_some(),
            "compiled VCP plan rejected {} ({})",
            fixture.case_name,
            fixture.text
        );
    }
    assert!(
        matcher
            .find_at_with_meta("학생이여서 참석했다.".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn compiled_vcp_plan_uses_complete_nominal_and_particle_hosts() {
    let resource = component_resource_from_entries([
        component_entry("상표", "NNG"),
        component_entry("구경거리", "NNG"),
        component_entry("학교", "NNG"),
        component_entry("대학", "NNG"),
        component_entry("매", "NNG"),
        component_entry("매일", "MAG"),
    ]);
    let matcher = compile_with_full_pos_and_resource("이다", CompileOptions::default(), resource);

    for text in [
        "버버리는 회사 상표다.",
        "끔찍한 구경거리였다.",
        "범위는 학교까지였다.",
        "대상은 대학뿐이다.",
        "대상은 대학뿐이었다.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
            "rejected complete copula frame: {text}"
        );
    }
    for text in [
        "대학다.",
        "대학였다.",
        "대학여서 갔다.",
        "매일 만났다.",
        "다.",
        "학교다른.",
    ] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "accepted invalid copula frame: {text}"
        );
    }
}

#[test]
fn smart_vcp_corpus_fixtures_apply_component_evidence() {
    let matcher = compile("이다", CompileOptions::default());
    assert!(
        matcher.plan().atoms[0]
            .programs
            .iter()
            .all(|branch| branch.decision.is_structural())
    );

    for fixture in VCP_BOUNDARY_FIXTURES {
        assert_eq!(
            matcher
                .find_at_with_meta(fixture.text.as_bytes(), 0)
                .is_some(),
            fixture.gold_vcp,
            "component-aware result differed for {} ({})",
            fixture.case_name,
            fixture.text
        );
    }
}

#[test]
fn smart_predicate_component_preserves_nominalizer_particle_validation() {
    let matcher = compile("걷다", CompileOptions::default());

    for text in ["걷기이 어렵다.", "걷기을 권했다.", "걷기가를 권했다."] {
        assert!(
            matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
            "component evidence bypassed nominalizer particle validation for {text}"
        );
    }
    assert!(
        matcher
            .find_at_with_meta("걷기가 어렵다.".as_bytes(), 0)
            .is_some()
    );
}

#[test]
fn local_analysis_candidates_preserve_window_limit_errors() {
    let matcher = compile("권한", CompileOptions::default());
    let text = format!("{}권한", "가".repeat(90));
    let candidates = matcher.local_analysis_candidates(text.as_bytes());

    assert!(!candidates.is_empty());
    assert!(candidates.iter().all(|candidate| matches!(
        candidate.window,
        Err(kfind_matcher::AnalysisWindowError::RawBytes { .. })
    )));
}

#[test]
fn canonical_vcp_corpus_fixtures_preserve_union_without_an_exact_resource_surface() {
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matcher = compile("이다", options);

    for fixture in VCP_BOUNDARY_FIXTURES {
        let decomposed = fixture.text.nfd().collect::<String>();
        assert_eq!(
            matcher
                .find_at_with_meta(decomposed.as_bytes(), 0)
                .is_some(),
            fixture.gold_vcp,
            "canonical union result differed for {} ({})",
            fixture.case_name,
            fixture.text
        );
    }
    assert!(
        matcher.plan().atoms[0]
            .programs
            .iter()
            .all(|branch| branch.decision.is_structural())
    );
}

#[test]
fn compiled_vcp_environment_is_canonical_normalization_safe() {
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matcher = compile("이다", options);
    let accepted = "학교여서".nfd().collect::<String>();
    let rejected = "학생이여서".nfd().collect::<String>();

    assert!(matcher.find_at_with_meta(accepted.as_bytes(), 0).is_some());
    assert!(matcher.find_at_with_meta(rejected.as_bytes(), 0).is_none());
}

#[test]
fn nominal_overrides_preserve_replacement_and_alias_contracts() {
    for (query, override_form, rejected) in [
        ("나", "내가", "나가"),
        ("너", "네가", "너가"),
        ("저", "제가", "저가"),
    ] {
        let matcher = compile(query, CompileOptions::default());
        assert!(
            matcher
                .find_at_with_meta(override_form.as_bytes(), 0)
                .is_some(),
            "{query} must accept {override_form}"
        );
        assert!(
            matcher.find_at_with_meta(rejected.as_bytes(), 0).is_none(),
            "{query} must reject {rejected}"
        );
        let topic = format!("{query}는");
        assert!(matcher.find_at_with_meta(topic.as_bytes(), 0).is_some());
    }

    for (query, override_form, base_form) in [
        ("저", "제 생각", "저의 생각"),
        ("누구", "누가 왔다", "누구를 기다렸다"),
    ] {
        let matcher = compile(query, CompileOptions::default());
        assert!(
            matcher
                .find_at_with_meta(override_form.as_bytes(), 0)
                .is_some()
        );
        assert!(matcher.find_at_with_meta(base_form.as_bytes(), 0).is_some());
    }
}

#[test]
fn clause_and_pronoun_particles_consume_complete_words() {
    for (q, word) in [
        ("알다", "알았더라면야"),
        ("먹다", "먹었더라면야"),
        ("adj:싫다", "싫다고까지"),
        ("adj:좋다", "좋다고까지도"),
        ("하다", "한다고까지는"),
        ("먹다", "먹었다고까지"),
        ("v:주다", "주겠다고까지"),
        ("v:읽다", "읽으신다고까지는"),
        ("하다", "하시겠다고까지도"),
        ("adj:높다", "높으시다고까지"),
        ("먹다", "먹었겠다고까지는"),
        ("pro:그것", "그건"),
        ("pro:저것", "저걸로"),
        ("pro:이것", "이걸로"),
        ("나", "내겐"),
        ("너", "네겐"),
        ("저", "제겐"),
    ] {
        let matcher = compile(q, CompileOptions::default());
        assert_eq!(
            matcher
                .find_at_with_meta(word.as_bytes(), 0)
                .map(|m| m.span),
            Some(0..word.len()),
            "{q} {word}"
        );
        for tail in ["A", "1", "_", "지갑"] {
            let joined = format!("{word}{tail}");
            assert!(
                matcher.find_at_with_meta(joined.as_bytes(), 0).is_none(),
                "{q} {joined}"
            );
        }
    }
}

#[test]
fn nominal_topic_contraction_covers_the_pronoun_family() {
    for (query, contracted, full) in [
        ("이거", "이건", "이거는"),
        ("그거", "그건", "그거는"),
        ("저거", "저건", "저거는"),
    ] {
        let matcher = compile(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Pronoun),
                ..CompileOptions::default()
            },
        );
        assert!(
            matcher
                .find_at_with_meta(contracted.as_bytes(), 0)
                .is_some(),
            "{query} must accept contracted topic form {contracted}"
        );
        assert!(
            matcher.find_at_with_meta(full.as_bytes(), 0).is_some(),
            "{query} must preserve full topic form {full}"
        );
        let compound = format!("{contracted}물");
        assert!(
            matcher.find_at_with_meta(compound.as_bytes(), 0).is_none(),
            "{query} must not leak the contraction into {compound}"
        );
    }

    let other_pronoun = compile(
        "누구",
        CompileOptions {
            global_pos: Some(CoarsePos::Pronoun),
            ..CompileOptions::default()
        },
    );
    assert!(
        other_pronoun.plan().atoms[0]
            .programs
            .iter()
            .all(|branch| branch.anchor.as_ref() != "누건".as_bytes())
    );
}

#[test]
fn pronoun_copula_ending_contractions_require_source_structure() {
    for (query, text, expected) in [
        ("누구", "누군가가 왔다.", "누군가가"),
        ("무어", "무언가 새롭다.", "무언가"),
        ("무엇", "무언가는 남았다.", "무언가는"),
    ] {
        let matcher = compile_embedded_with_component(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Pronoun),
                ..CompileOptions::default()
            },
        );
        let matched = matcher
            .find_at_with_meta(text.as_bytes(), 0)
            .unwrap_or_else(|| panic!("{query} must match {text}"));
        assert_eq!(&text[matched.span], expected);
    }

    let unsupported = compile_embedded_with_resource(
        "누구",
        CompileOptions {
            global_pos: Some(CoarsePos::Pronoun),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("누군가", "NP"),
            component_entry("가", "JKS"),
        ]),
    );
    assert!(
        unsupported
            .find_at_with_meta("누군가가 왔다.".as_bytes(), 0)
            .is_none()
    );
}

#[test]
fn lost_span_copula_anchor_requires_the_complete_source_structure() {
    let matcher = compile_embedded_with_resource(
        "이다",
        CompileOptions {
            global_pos: Some(CoarsePos::Adjective),
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_expression_entry("걸까", "NNB+VCP+EC", "것/NNB/*+이/VCP/*+ᆯ까/EC/*"),
            component_expression_entry("걸까", "NNB+VCP+EF", "것/NNB/*+이/VCP/*+ᆯ까/EF/*"),
        ]),
    );
    let text = "아니면 주변 어디에 남아있는 걸까?";
    let matched = matcher
        .find_at_with_meta(text.as_bytes(), 0)
        .expect("source-backed lost copula span must match");

    assert_eq!(&text[matched.span], "걸까");
    assert!(matched.atoms[0].origins.iter().any(|origin| {
        origin
            .rule_path
            .iter()
            .any(|rule| rule.as_str() == "contraction.geos-copula-rieul-kka")
    }));

    for pos in ["VV+EC", "NNB+VCP+ETM", "NNB+VCP+EC+VCP"] {
        let unsupported = compile_embedded_with_resource(
            "이다",
            CompileOptions {
                global_pos: Some(CoarsePos::Adjective),
                ..CompileOptions::default()
            },
            component_resource_from_entries([component_entry("걸까", pos)]),
        );
        assert!(
            unsupported
                .find_at_with_meta("걸까".as_bytes(), 0)
                .is_none(),
            "accepted invalid source path {pos}"
        );
    }
}

#[test]
fn copula_reporting_and_causal_hosts_require_a_complete_source_path() {
    let resource = component_resource_from_entries([
        component_entry("대부", "NNG"),
        component_entry("빵", "NNG"),
        component_entry("교사", "NNG"),
        component_entry("영화", "NNG"),
        component_entry("질문", "NNG"),
        component_entry("생각", "NNG"),
        component_entry("해서", "XSV+EC+VCP"),
        component_entry("위해서", "VV+EC+VCP"),
        component_entry("기다려서", "VV+EC+VCP"),
        component_entry("커서", "VA+EC+VCP"),
        component_entry("먹", "VV"),
        component_entry("있", "VA"),
        component_entry("도와", "VV+EC"),
        component_entry("돕", "VV"),
        component_entry("받", "VV"),
        component_entry("씻", "VV"),
        component_entry("강요", "NNG"),
        component_entry("내려", "VV+EC"),
        component_entry("버림", "VV+ETN"),
        component_entry("듣", "VV"),
        component_entry("좋", "VA"),
        component_entry("아서", "EC"),
        component_entry("어서", "EC"),
        component_entry("서", "EC"),
        component_entry("가면서", "VV+EC"),
        component_entry("가", "VV"),
        component_entry("면서", "EC"),
    ]);
    for (query, cases) in [
        (
            "adj:이다",
            &[
                ("빵이라거나", Some("이라거나")),
                ("<대부>라는", Some("라는")),
                ("“교사”라고", Some("라고")),
                ("‘교사’라", Some("라")),
                ("'학교 교사'라", Some("라")),
                ("‘학교 교사’시라", Some("시라")),
                ("<한 영화>라", Some("라")),
                ("‘빵’라", None),
                ("“학교 교사’라", None),
                ("'학교 교사' 라", None),
                ("'학교 먹'라", None),
                ("'학교\n교사'라", None),
                ("《영화》라기보다", Some("라기보다")),
                ("‘빵’이라는", Some("이라는")),
                // 받침과 붙임, 인용 부호 쌍 및 독립 체언 조건을 각각 검사한다.
                ("‘빵’라는", None),
                ("<대부> 라는", None),
                ("“교사’라고", None),
                ("“먹”라고", None),
                ("교사라거나", Some("교사라거나")),
                ("영화라기보다는", Some("영화라기보다는")),
                ("교사라기보다", Some("교사라기보다")),
                ("질문이라기보다", Some("이라기보다")),
                ("빵이라기보다는", Some("이라기보다는")),
                ("있어서라기보다", Some("있어서라기보다")),
                // 받침 뒤 생략과 비교 표현의 불완전한 앞부분을 거절한다.
                ("빵라기보다", None),
                ("교사라기보", None),
                ("위해서라거나", Some("위해서라거나")),
                ("기다려서라고", Some("기다려서라고")),
                ("생각해서다", Some("다")),
                ("커서다", Some("다")),
                ("먹어서다", Some("다")),
                ("있어서라면", Some("있어서라면")),
                ("도와서다", Some("다")),
                ("받아서다", Some("다")),
                ("강요받아서다", Some("다")),
                ("내려받아서다", Some("다")),
                ("버림받아서다", Some("다")),
                // 앞 성분이 자원에 없거나 결합 전체의 활용 근거가 없으면 거절한다.
                ("뒤받아서다", None),
                ("강요씻어서다", None),
                ("씻어서다", Some("다")),
                ("좋아서다", Some("다")),
                // 듣다에는 모음 앞에서도 ㄷ이 유지되는 일반어 활용이 없다.
                ("듣어서다", None),
                // 모음 조화 위반과 ㅂ 교체가 필요한 어간의 규칙형을 거절한다.
                ("먹아서다", None),
                ("돕아서다", None),
                // 받침 뒤 생략, 단순 연결형과 근거 없는 접사 앞말은 허용하지 않는다.
                ("빵라거나", None),
                ("가면서라거나", None),
                ("가면서다", None),
                ("휗해서다", None),
                ("위해서라거나1", None),
            ][..],
        ),
        (
            "v:먹다",
            &[
                ("먹어서다", Some("먹어서다")),
                ("먹어서라면", Some("먹어서라면")),
                ("먹어서라거나", Some("먹어서라거나")),
            ][..],
        ),
    ] {
        let m = compile_with_full_pos_and_resource(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource.clone(),
        );
        for &(word, expected) in cases {
            for text in [word.to_owned(), word.nfd().collect()] {
                let got: Vec<_> = m
                    .find_all_with_meta(text.as_bytes())
                    .into_iter()
                    .map(|h| h.span)
                    .collect();
                let want: Vec<_> = expected
                    .into_iter()
                    .map(|part| {
                        let n = if text == word {
                            part.len()
                        } else {
                            part.nfd().collect::<String>().len()
                        };
                        text.len() - n..text.len()
                    })
                    .collect();
                assert_eq!(got, want, "{query} {text}");
            }
        }
    }
}

#[test]
fn copula_question_consumes_na_only_after_a_complete_prefinal() {
    let resource = component_resource_from_entries([
        component_entry("빵", "NNG"),
        component_entry("교사", "NNG"),
        component_entry("돈키호테", "NNP"),
        component_entry("이", "VCP"),
        component_entry("였", "VCP+EP"),
        component_entry("었", "EP"),
        component_entry("겠", "EP"),
        component_entry("나", "EF"),
        component_entry("나요", "EF"),
        component_entry("으나", "EC"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        },
        resource,
    );
    for (word, part) in [
        ("돈키호테였나", "였나"),
        ("교사였나요", "였나요"),
        ("빵이었나마는", "이었나마는"),
        ("빵이겠나", "이겠나"),
        ("빵이었으나", "이었으나"),
    ] {
        for text in [word.to_owned(), word.nfd().collect()] {
            let hits = matcher.find_all_with_meta(text.as_bytes());
            let n = if text == word {
                part.len()
            } else {
                part.nfd().collect::<String>().len()
            };
            assert_eq!(
                hits.into_iter().map(|hit| hit.span).collect::<Vec<_>>(),
                vec![text.len() - n..text.len()],
                "{text}"
            );
        }
    }
    // 나 뒤에 같은 어절의 음절이 남으면 과거형과 종결형 모두 거절한다.
    for text in ["교사였나무".to_owned(), "교사였나무".nfd().collect()] {
        assert!(matcher.find_all_with_meta(text.as_bytes()).is_empty());
    }
}

#[test]
fn dependent_teo_preserves_adnominals_alongside_modifiers() {
    let resource = component_resource_from_entries([
        component_entry("터", "NNB"),
        component_entry("테", "NNB+VCP"),
        component_entry("올", "MM"),
        component_entry("올", "VV+ETM"),
        component_entry("잘", "MAG"),
        component_entry("잘", "VV+ETM"),
        component_entry("깨끗", "XR"),
        component_entry("할", "XSA+ETM"),
        component_entry("갈", "VV+ETM"),
        component_entry("별", "MM"),
        component_entry("가는", "VV+ETM"),
    ]);
    for boundary in [BoundaryPolicy::Smart, BoundaryPolicy::Any] {
        let matcher = compile_with_full_pos_and_resource(
            "n:터",
            CompileOptions {
                boundary,
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
            Arc::clone(&resource),
        );
        for head in ["올", "잘", "갈", "깨끗할"] {
            for text in [
                format!("{head} 테니"),
                format!("{head} 테니").nfd().collect(),
            ] {
                let start = text.find(' ').unwrap() + 1;
                let hit = matcher
                    .find_at_with_meta(text.as_bytes(), 0)
                    .unwrap_or_else(|| panic!("{text}"));
                assert_eq!(hit.span, start..text.len(), "{text}");
            }
        }
        for text in ["별 테니", "가는 테니", "올. 테니", "테니", "깨끗 테니"] {
            assert!(
                matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
                "{text}"
            );
        }
    }
}

#[test]
fn explicit_copula_requires_a_nominal_before_the_stem() {
    let resource = component_resource_from_entries([
        component_entry("높", "VA"),
        component_entry("높이", "VV"),
        component_entry("높이", "NNG"),
        component_entry("깊", "VA"),
        component_entry("끓", "VV"),
        component_entry("낮", "VA"),
        component_entry("낮", "NNG"),
        component_entry("학생", "NNG"),
        component_entry("이", "VCP"),
        component_entry("기", "ETN"),
    ]);
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for prefix in ["높", "깊", "끓", "낮", "학생"] {
        for host in [prefix.to_owned(), prefix.nfd().collect()] {
            for suffix in ["이기".to_owned(), "이기".nfd().collect()] {
                let text = format!("{host}{suffix}");
                let spans: Vec<_> = matcher
                    .find_all_with_meta(text.as_bytes())
                    .into_iter()
                    .map(|hit| hit.span)
                    .collect();
                // 낮은 형용사 어간과 명사가 겹친다. 높이의 명사 분석은 지정사 이와 겹친다.
                let expected: Vec<_> = matches!(prefix, "낮" | "학생")
                    .then_some(host.len()..text.len())
                    .into_iter()
                    .collect();
                assert_eq!(spans, expected, "{text}");
            }
        }
    }
}

#[test]
fn omitted_copula_go_requires_a_vowel_final_nominal() {
    let resource = component_resource_from_entries([
        component_entry("일쑤", "NNG"),
        component_entry("일쑤", "MAG"),
        component_entry("아", "NNG"),
        component_entry("아라", "NNP"),
        component_entry("아라고", "NNP"),
        component_entry("가두", "NNG"),
        component_entry("가두", "VV"),
        component_entry("가야", "NNG"),
        component_entry("가야고", "NNG"),
        component_entry("오", "NR"),
        component_entry("오", "VV"),
        component_entry("부르", "VV"),
        component_entry("보", "NNG"),
        component_entry("보이", "NNG"),
        component_entry("모", "NNG"),
        component_entry("모이", "NNG"),
        component_entry("달", "NNG"),
        component_entry("달이", "NNP"),
        component_entry("하나", "NR"),
        component_entry("하나이", "NNP"),
        component_entry("친구", "NNG"),
        component_entry("학교", "NNG"),
        component_entry("학생", "NNG"),
        component_entry("먹", "VV"),
        component_entry("고", "EC"),
    ]);
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for (text, expected) in [
        ("굶기가 일쑤고", Some("일쑤고")),
        ("아라고", Some("아라고")),
        ("가두고", Some("가두고")),
        ("가야고", Some("가야고")),
        ("오고", Some("오고")),
        ("😀 친구고", Some("친구고")),
        ("학교고", Some("학교고")),
        ("학생이고", Some("이고")),
        ("일쑤이고", Some("이고")),
        // 받침 뒤의 생략과 체언 근거가 없는 동사 연결형은 지정사로 찾지 않는다.
        ("학생고", None),
        ("먹고", None),
        ("부르고", None),
    ] {
        for input in [text.to_string(), text.nfd().collect()] {
            let spans: Vec<_> = matcher
                .find_all_with_meta(input.as_bytes())
                .into_iter()
                .map(|hit| hit.span)
                .collect();
            let want: Vec<_> = expected
                .into_iter()
                .map(|s| {
                    let len = if input == text {
                        s.len()
                    } else {
                        s.nfd().collect::<String>().len()
                    };
                    input.len() - len..input.len()
                })
                .collect();
            assert_eq!(spans, want, "{input}");
        }
    }
    for word in ["보이고", "모이고", "달이고", "하나이고"] {
        for input in [word.to_owned(), word.nfd().collect()] {
            let bytes = input.as_bytes();
            let start = input.find(['이', 'ᄋ']).unwrap();
            assert_eq!(
                matcher.find_at_with_meta(bytes, 0).unwrap().span,
                0..bytes.len()
            );
            assert_eq!(
                matcher.find_at_with_meta(bytes, start).unwrap().span,
                start..bytes.len()
            );
        }
    }
}

#[test]
fn fused_copula_endings_restore_the_whole_token_in_search_order() {
    let resource = component_resource_from_entries([
        component_entry("누굴까", "NP+VCP+EF"),
        component_entry("얼만데", "NNG+VCP+EC"),
        component_entry("갈까", "VV+EF"),
        component_entry("게", "NNB+VCP+EC"),
        component_entry("게", "NNB+JKS"),
        component_entry("언젠가", "NP+VCP+EC"),
        component_entry("언젠가", "MAG"),
    ]);
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Adjective),
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matcher = compile_embedded_with_resource("이다", options, resource.clone());
    let text = "갈까? 꽃을 든 게 누굴까? 출발 날짜가 언젠가 물어봤어. 그래서 얼만데?";
    let nfd: String = text.nfd().collect();
    let expected = ["누굴까", "언젠가", "얼만데"];
    let expected_nfd: Vec<String> = expected
        .iter()
        .map(|surface| surface.nfd().collect())
        .collect();
    let expected_nfd: Vec<_> = expected_nfd.iter().map(String::as_str).collect();
    for (text, expected) in [(text, expected.as_slice()), (&nfd, expected_nfd.as_slice())] {
        let matches = matcher.find_all_with_meta(text.as_bytes());
        assert_eq!(
            matches
                .iter()
                .map(|matched| &text[matched.span.clone()])
                .collect::<Vec<_>>(),
            expected,
        );
        let next = matcher
            .find_at_with_meta(text.as_bytes(), matches[0].span.start + 1)
            .unwrap();
        assert_eq!(next.span, matches[1].span);
    }

    let phrase =
        compile_embedded_with_resource("\"정답\" adj:이다", CompileOptions::default(), resource);
    let text = "정답 누굴까?";
    let matched = phrase.find_at_with_meta(text.as_bytes(), 0).unwrap();
    assert_eq!(&text[matched.span], "정답 누굴까");
    assert!(
        phrase
            .find_candidate_line(text.as_bytes())
            .unwrap()
            .is_some()
    );
}

#[test]
fn fused_copula_question_survives_a_competing_object_boundary() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("먹을", "VV+ETM"),
            component_entry("먹", "NNG"),
            component_entry("접을", "VV+ETM"),
            component_entry("접", "NNG"),
            component_entry("을", "JKO"),
            component_entry("걸", "VV"),
            component_entry("까", "EF"),
            component_entry("까요", "EF"),
            component_entry("걸까", "NNB+VCP+EF"),
            component_entry("걸까요", "NNB+VCP+EF"),
            component_entry("갈까", "VV+EF"),
        ]),
    );
    for (input, expected) in [
        ("저건 고양이가 먹을 걸까요?", Some("걸까요")),
        ("이건 나중에 접을 걸까?", Some("걸까")),
        ("집에 갈까?", None),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let spans = matcher.find_all_with_meta(source.as_bytes());
            let surfaces: Vec<String> = spans
                .iter()
                .map(|matched| source[matched.span.clone()].nfc().collect())
                .collect();
            assert_eq!(
                surfaces,
                expected.into_iter().collect::<Vec<_>>(),
                "{source}"
            );
        }
    }
}

#[test]
fn omitted_copula_retains_nominal_analyses_alongside_competing_context() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("차", "NNG"),
            component_entry("차", "VV"),
            component_entry("배", "NNG"),
            component_entry("배", "VV"),
            component_entry("실제", "NNG"),
            component_entry("진짜", "NNG"),
            component_entry("로", "JKB"),
            component_entry("과연", "MAG"),
            component_entry("분명", "MAG"),
            component_entry("먹을", "VV+ETM"),
            component_entry("먹", "NNG"),
            component_entry("을", "JKO"),
            component_entry("거", "NNB"),
            component_entry("거더군", "NNB+VCP+EF"),
            component_entry("거더군요", "NNB+VCP+EF"),
            component_entry("가", "VV"),
        ]),
    );
    for (input, expected) in [
        ("저게 과연 실제로 차랴?", Some("차랴")),
        ("저것이 과연 진짜로 배랴?", Some("배랴")),
        ("저건 실제로 분명 차렷다.", Some("차렷다")),
        ("저것이 실제로 분명 배렷다.", Some("배렷다")),
        ("알고 보니 강아지가 먹을 거더군.", Some("거더군")),
        ("알고 보니 강아지가 먹을 거더군요.", Some("거더군요")),
        ("누가 관아로 곧장 가랴?", None),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let spans = matcher.find_all_with_meta(source.as_bytes());
            let surfaces: Vec<String> = spans
                .iter()
                .map(|matched| source[matched.span.clone()].nfc().collect())
                .collect();
            assert_eq!(
                surfaces,
                expected.into_iter().collect::<Vec<_>>(),
                "{source}"
            );
        }
    }
}

#[test]
fn contracted_negative_connectives_keep_their_verified_particles() {
    for (query, text, expected) in [
        ("adj:깨끗하다", "물이 깨끗지 못하다.", Some("깨끗지")),
        ("adj:넉넉하다", "살림이 넉넉진 않다.", Some("넉넉진")),
        ("adj:섭섭하다", "전혀 섭섭지도 않다.", Some("섭섭지도")),
        ("adj:익숙하다", "여기가 익숙지는 않다.", Some("익숙지는")),
        ("v:생각하다", "미처 생각질 못했다.", Some("생각질")),
        ("v:생각하다", "그렇게 생각지를 않았다.", Some("생각지를")),
        ("v:시작하다", "아직 시작지 않았다.", Some("시작지")),
        ("aux:않다", "아직 시작지 않았다.", Some("않았다")),
        ("aux:못하다", "물이 깨끗지 못하다.", Some("못하다")),
        // 받침 소리와 맞지 않는 축약이나 부정 보조 용언이 끊긴 경우를 거절한다.
        ("adj:깨끗하다", "물이 깨끗치 못하다.", None),
        ("adj:흔하다", "흔지도 않다.", None),
        ("adj:넉넉하다", "넉넉진. 않다.", None),
        // 형용사의 부정 연결형은 동사 전용 현재형이나 금지 명령형과 결합하지 않는다.
        ("adj:깨끗하다", "깨끗지 않는다.", None),
        ("adj:섭섭하다", "섭섭지도 못한다.", None),
        ("adj:넉넉하다", "넉넉지 말아라.", None),
        ("v:정하다", "아직 정치도 않았다.", Some("정치도")),
        ("v:정하다", "아직 정치는 않았다.", Some("정치는")),
        ("v:정하다", "아직 정칠 않았다.", Some("정칠")),
        ("adj:흔하다", "그런 이름은 흔친 않다.", Some("흔친")),
        ("adj:흔하다", "그런 이름은 흔치도 않다.", Some("흔치도")),
        ("v:정하다", "정치도 참여 대상이다.", None),
        ("v:정하다", "정치는 어렵다.", None),
        ("v:정하다", "정치도. 않았다.", None),
    ] {
        let matcher = compile_embedded_with_component(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
        );
        let decomposed: String = text.nfd().collect();
        for source in [text, &decomposed] {
            let expected: Vec<_> = expected
                .into_iter()
                .map(|part| {
                    let normalized: String = if source == text {
                        part.to_owned()
                    } else {
                        part.nfd().collect()
                    };
                    let start = source.find(&normalized).expect("expected surface in text");
                    start..start + normalized.len()
                })
                .collect();
            let returned: Vec<_> = matcher
                .find_all_with_meta(source.as_bytes())
                .into_iter()
                .map(|found| found.span)
                .collect();
            assert_eq!(returned, expected, "{query}, {source}");
        }
    }
}

#[test]
fn contracted_negative_connective_needs_a_following_auxiliary_in_smart_search() {
    for (query, bare, licensed, interrupted) in [
        (
            "adj:깨끗하다",
            "깨끗지 뒤에 단어가 온다.",
            "아직 깨끗지 못한 몸이다.",
            "깨끗지. 못하다.",
        ),
        (
            "v:생각하다",
            "생각지 다음 단어.",
            "미처 생각지 못했다.",
            "생각지. 않았다.",
        ),
        (
            "v:정하다",
            "정치 참여를 삼갔다.",
            "기한을 정치 도무지 못한다.",
            "정치. 않았다.",
        ),
        (
            "v:원하다",
            "원치 주민이 찾아왔다.",
            "그런 결과를 원치 마라.",
            "원치. 말았다.",
        ),
        (
            "adj:간단하다",
            "간단치 뒤에 단어가 온다.",
            "경로가 간단치 (결코) 않다.",
            "간단치. 않았다.",
        ),
    ] {
        for boundary in [
            BoundaryPolicy::Smart,
            BoundaryPolicy::Token,
            BoundaryPolicy::Any,
        ] {
            let matcher = compile_embedded_with_component(
                query,
                CompileOptions {
                    boundary,
                    normalization: NormalizationMode::Canonical,
                    ..CompileOptions::default()
                },
            );
            let contraction = bare
                .split_whitespace()
                .next()
                .expect("contracted form")
                .trim_end_matches('.');
            for (input, has_auxiliary) in [(bare, false), (licensed, true), (interrupted, false)] {
                let decomposed: String = input.nfd().collect();
                for (text, target) in [
                    (input, contraction.to_owned()),
                    (decomposed.as_str(), contraction.nfd().collect()),
                ] {
                    let expected =
                        (has_auxiliary || boundary != BoundaryPolicy::Smart).then(|| {
                            let start = text.find(&target).expect("contracted form");
                            start..start + target.len()
                        });
                    let matches = matcher.find_all_with_meta(text.as_bytes());
                    assert_eq!(
                        matches
                            .iter()
                            .map(|matched| matched.span.clone())
                            .collect::<Vec<_>>(),
                        expected.as_slice(),
                        "{boundary:?}: {query}, {text}",
                    );
                }
            }
        }
    }
}

#[test]
fn negative_connective_span_does_not_support_a_runtime_noun() {
    let resource = component_resource_from_entries([
        component_entry("반영", "NNG"),
        component_entry("변경", "NNG"),
        component_entry("되", "XSV"),
        component_entry("되", "NNG"),
        component_entry("덮이", "VV"),
        component_entry("지", "EC"),
        component_entry("지", "NNG"),
        component_entry("지", "NNB"),
        component_entry("나온", "VV+ETM"),
    ]);
    for text in [
        "설계에 반영되지 않았다. 밖에 나온 지 오래됐다.",
        "순서가 변경되지 못했다. 밖에 나온 지 오래됐다.",
        "덮이지 않았다. 밖에 나온 지 오래됐다.",
    ] {
        for boundary in [
            BoundaryPolicy::Smart,
            BoundaryPolicy::Token,
            BoundaryPolicy::Any,
        ] {
            let matcher = compile_embedded_with_resource(
                "n:지",
                CompileOptions {
                    boundary,
                    normalization: NormalizationMode::Canonical,
                    ..CompileOptions::default()
                },
                Arc::clone(&resource),
            );
            let decomposed: String = text.nfd().collect();
            for (source, target) in [
                (text, "지".to_owned()),
                (decomposed.as_str(), "지".nfd().collect()),
            ] {
                let expected: Vec<_> = source
                    .match_indices(&target)
                    .filter(|(start, _)| {
                        boundary == BoundaryPolicy::Any || source[..*start].ends_with(' ')
                    })
                    .map(|(start, _)| start..start + target.len())
                    .collect();
                let matches = matcher.find_all_with_meta(source.as_bytes());
                assert_eq!(
                    matches
                        .iter()
                        .map(|matched| matched.span.clone())
                        .collect::<Vec<_>>(),
                    expected,
                    "{boundary:?}: {source}",
                );
            }
        }
    }
}

#[test]
fn possibility_subject_keeps_independent_itda_roles() {
    let resource = component_resource_from_entries([
        component_entry("옮길", "VV+ETM"),
        component_entry("미끄러지는", "VV+ETM"),
        component_entry("어긴", "VV+ETM"),
        component_entry("있", "VV"),
        component_entry("있", "VA"),
        component_entry("다", "EF"),
    ]);
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let verb = compile_embedded_with_resource("v:있다", options.clone(), Arc::clone(&resource));
    let adjective = compile_embedded_with_resource("adj:있다", options, resource);
    for (text, modal) in [
        ("짐을 옮길 수가 있다. 잠시 거기 있자.", "있다"),
        (
            "여기서는 미끄러지는 수도 있습니다. 잠시 거기 있자.",
            "있습니다",
        ),
        ("먼저 약속을 어긴 수는 있었다. 잠시 거기 있자.", "있었다"),
    ] {
        let decomposed: String = text.nfd().collect();
        for (source, expected_adjective, expected_verb) in [
            (text, modal.to_owned(), "있자".to_owned()),
            (
                decomposed.as_str(),
                modal.nfd().collect(),
                "있자".nfd().collect(),
            ),
        ] {
            for (matcher, expected) in [(&verb, expected_verb), (&adjective, expected_adjective)] {
                let start = source.find(&expected).expect("expected predicate form");
                let expected_span = start..start + expected.len();
                let spans = matcher
                    .find_all_with_meta(source.as_bytes())
                    .into_iter()
                    .map(|matched| matched.span)
                    .collect::<Vec<_>>();
                assert_eq!(
                    spans.as_slice(),
                    std::slice::from_ref(&expected_span),
                    "{expected}: {source}",
                );
            }
        }
    }
}

#[test]
#[cfg(feature = "robust")]
fn recovery_keeps_possibility_subject_and_action_predicate_distinct() {
    use kfind_matcher::robust::{RobustMatcher, RobustnessPolicy};

    let resource = component_resource_from_entries([
        component_entry("받을", "VV+ETM"),
        component_entry("먹을", "VV+ETM"),
        component_entry("있", "VV"),
        component_entry("있", "VA"),
        component_entry("도록", "EC"),
    ]);
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let mut lexicons = Lexicons::embedded().unwrap();
    let data = LexiconData {
        predicates: [DataFinePos::Vv, DataFinePos::Va]
            .into_iter()
            .map(|pos| PredicateRecord {
                lemma: "있다".to_owned(),
                pos,
                alternation: DataAlternation::Regular,
                flags: Default::default(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let lexicons = Arc::new(lexicons);
    for (query, positions) in [
        ("v:있다", [false, false, true, true]),
        ("adj:있다", [true, true, true, true]),
        ("있다", [true, true, true, true]),
    ] {
        let standard = Arc::new(compile_with_lexicons_and_resource(
            query,
            options.clone(),
            Arc::clone(&lexicons),
            Arc::clone(&resource),
        ));
        let matcher = RobustMatcher::new(
            Arc::clone(&standard),
            RobustnessPolicy::Exploratory,
            Some(Arc::clone(&resource)),
        );
        let without_recovery = RobustMatcher::new(
            Arc::clone(&standard),
            RobustnessPolicy::Off,
            Some(Arc::clone(&resource)),
        );
        for (index, (prefix, ending)) in [
            ("받을 수 ", "있도록"),
            ("먹을 수도 ", "있돋록"),
            ("잠시 그 자리에 ", "있도록"),
            ("잠시 그 자리에 ", "있돋록"),
        ]
        .into_iter()
        .enumerate()
        {
            let suffix = " 안내하세요.";
            let source = format!("{prefix}{ending}{suffix}");
            let nfd: String = source.nfd().collect();
            for (text, start, len, stem_len) in [
                (source.as_str(), prefix.len(), ending.len(), "있".len()),
                (
                    nfd.as_str(),
                    prefix.nfd().collect::<String>().len(),
                    ending.nfd().collect::<String>().len(),
                    "있".nfd().collect::<String>().len(),
                ),
            ] {
                let recovered = index % 2 == 1;
                let check = |matches: Vec<kfind_matcher::robust::RobustMatch>, fuzzy| {
                    let expected: Vec<_> = (positions[index] && (!recovered || fuzzy))
                        .then_some((
                            start..start + stem_len,
                            start..start + len,
                            start..start + len,
                            recovered,
                        ))
                        .into_iter()
                        .collect();
                    let spans: Vec<_> = matches
                        .iter()
                        .map(|hit| {
                            let [atom] = hit.matched.atoms.as_slice() else {
                                panic!("expected one atom");
                            };
                            if index < 2 {
                                assert!(atom.origins.iter().all(|origin| {
                                    standard.plan().atoms[0].analyses
                                        [usize::from(origin.analysis_index)]
                                    .coarse_pos
                                        == CoarsePos::Adjective
                                }));
                            }
                            (
                                atom.core.clone(),
                                atom.token.clone(),
                                hit.matched.span.clone(),
                                hit.recovery.is_some(),
                            )
                        })
                        .collect();
                    assert_eq!(spans, expected, "{query}: {text}");
                };
                check(without_recovery.find_all(text).0, false);
                check(matcher.find_all(text).0, true);
                #[cfg(feature = "contextual-evidence")]
                {
                    check(
                        without_recovery.find_all_precision(text, None).unwrap().0,
                        false,
                    );
                    check(matcher.find_all_precision(text, None).unwrap().0, true);
                }
            }
        }
    }
}

#[test]
fn desiderative_auxiliary_requires_a_verb_connective() {
    let resource = component_resource_from_entries([
        component_entry("보", "VV"),
        component_entry("사", "VV"),
        component_entry("타", "VV"),
        component_entry("고", "EC"),
        component_entry("보고", "NNG"),
        component_entry("사고", "NNG"),
        component_entry("타고", "NNG"),
        component_entry("창고", "NNG"),
        component_entry("를", "JKO"),
    ]);
    for (noun, text, expected) in [
        ("보고", "보고 싶어요", None),
        ("사고", "사고 싶었다", None),
        ("타고", "타고 싶은 배", None),
        ("보고", "보고 싶어도 보고를 받았다", Some("보고를")),
        ("보고", "보고. 싶어요", Some("보고")),
        ("보고", "보고\n싶어요", Some("보고")),
        ("사고", "사고 소식", Some("사고")),
        ("창고", "창고 싶다", Some("창고")),
    ] {
        let matcher = compile_embedded_with_resource(
            &format!("n:{noun}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for transform in [
            str::to_owned,
            |s: &str| s.nfd().collect(),
            |s: &str| s.replace('고', "고"),
        ] {
            let source = transform(text);
            let spans = matcher
                .find_all_with_meta(source.as_bytes())
                .into_iter()
                .map(|hit| hit.span)
                .collect::<Vec<_>>();
            let range = expected.map(|surface| {
                let target = transform(surface);
                let start = source.find(&target).unwrap();
                start..start + target.len()
            });
            assert_eq!(spans, range.as_slice(), "{source}");
        }
    }
}

#[test]
fn speculative_auxiliary_requires_a_predicate_host() {
    let resource = component_resource_from_entries([
        component_entry("찬", "VA+ETM"),
        component_entry("짠", "VA+ETM"),
        component_entry("좁은", "VA+ETM"),
        component_entry("찬가", "NNG"),
        component_entry("짠가", "NNP"),
        component_entry("좁은가", "NNP"),
        component_entry("를", "JKO"),
    ]);
    for (query, input, separate) in [
        (
            "찬가",
            "물이 찬가 싶었다. 찬가를 부르고 싶다.",
            Some("찬가를"),
        ),
        ("짠가", "국물이 짠가 싶어서 간을 봤다.", None),
        ("좁은가", "이 방이 좁은가 싶은데 다시 보자.", None),
    ] {
        let matcher = compile_embedded_with_resource(
            &format!("n:{query}"),
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let decomposed: String = input.nfd().collect();
        for (text, noun) in [
            (input, separate.map(str::to_owned)),
            (
                decomposed.as_str(),
                separate.map(|word| word.nfd().collect::<String>()),
            ),
        ] {
            let expected = noun.map(|target| {
                let start = text.find(&target).expect("independent noun");
                start..start + target.len()
            });
            let spans: Vec<_> = matcher
                .find_all_with_meta(text.as_bytes())
                .into_iter()
                .map(|matched| matched.span)
                .collect();
            assert_eq!(spans, expected.as_slice(), "{query}: {text}");
        }
    }
}

#[test]
fn negative_auxiliary_is_excluded_even_with_a_possible_host() {
    let resource = component_resource_from_entries([
        component_entry("세수", "NNG"),
        component_entry("깊", "VA"),
        component_entry("같", "VA"),
        component_entry("은", "ETM"),
        component_entry("는", "ETM"),
        component_entry("지", "EC"),
        component_entry("는", "JX"),
    ]);
    // A long prefix places the start of the line outside the analysis window.
    let outside_window =
        "기록 ".repeat(kfind_matcher::DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes);
    let incomplete = format!("{outside_window}꼬마가 세수를 않고 밥을 먹었다.");
    for (query, input, expected) in [
        ("adj:않다", "꼬마가 세수를 않고 밥을 먹었다.", None),
        ("v:않다", "꼬마가 세수를 않고 밥을 먹었다.", Some("않고")),
        ("adj:않다", "나는 ‘지금’ 말을 않고 떠났다.", None),
        ("v:않다", "나는 ‘지금’ 말을 않고 떠났다.", Some("않고")),
        ("adj:않다", "나는 (친구 앞에서) 말을 않고 있었다.", None),
        ("adj:않다", "그는 \"질문\"을 않고 돌아갔다.", None),
        ("adj:않다", "그는 “물이 깊지 않았다”라고 말했다.", None),
        ("adj:않다", "물이 깊지 않았다.", None),
        ("adj:않다", "예전과 같진 결코 않다.", None),
        ("adj:아니하다", "물이 깊지 아니하다.", None),
        ("adj:못하다", "성적은 예전만 못하다.", Some("못하다")),
        ("adj:않다", incomplete.as_str(), None),
    ] {
        let matcher = compile_embedded_with_resource(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let spans = matcher.find_all_with_meta(source.as_bytes());
            let surfaces: Vec<String> = spans
                .iter()
                .map(|matched| source[matched.span.clone()].nfc().collect())
                .collect();
            assert_eq!(
                surfaces,
                expected.into_iter().collect::<Vec<_>>(),
                "{source}"
            );
        }
    }
}

#[test]
fn indirect_ga_question_includes_its_particles() {
    let resource = component_resource_from_entries([
        component_entry("학생", "NNG"),
        component_entry("친구", "NNG"),
        component_entry("인가", "NNG"),
        component_entry("성공", "NNG"),
        component_entry("오해", "NNG"),
    ]);
    for (query, input, expected) in [
        ("adj:이다", "그가 학생인가는 모르겠다.", Some("인가는")),
        ("adj:이다", "그가 친구인가는 모르겠다.", Some("인가는")),
        (
            "adj:좋다",
            "어느 쪽이 좋은가는 아직 모른다.",
            Some("좋은가는"),
        ),
        (
            "v:읽다",
            "그가 책을 읽는가는 아직 모른다.",
            Some("읽는가는"),
        ),
        ("adj:이다", "인가는 곧 나온다.", None),
        ("n:인가", "인가는 곧 나온다.", Some("인가는")),
        ("adj:이다", "학생인가요?", Some("인가요")),
        (
            "adj:이다",
            "이 일이 성공인가에 따라 달라진다.",
            Some("인가에"),
        ),
        (
            "adj:이다",
            "그 결과가 성공인가에도 의문이 남았다.",
            Some("인가에도"),
        ),
        (
            "adj:좋다",
            "어느 쪽이 좋은가에는 이견이 있다.",
            Some("좋은가에는"),
        ),
        ("v:읽다", "책을 읽는가에도 관심이 있다.", Some("읽는가에도")),
        ("adj:이다", "그 판단이 오해인가도 모르겠다.", Some("인가도")),
        (
            "adj:공평하다",
            "공평한가와 공정한가를 따져 보자.",
            Some("공평한가와"),
        ),
    ] {
        let matcher = compile_embedded_with_resource(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let spans = matcher.find_all_with_meta(source.as_bytes());
            let surfaces: Vec<String> = spans
                .iter()
                .map(|matched| source[matched.span.clone()].nfc().collect())
                .collect();
            assert_eq!(
                surfaces,
                expected.into_iter().collect::<Vec<_>>(),
                "{source}"
            );
        }
    }
}

#[test]
fn bare_adnominal_keeps_its_boundary_before_particle_like_continuations() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("내", "NNG"),
            component_entry("매", "NNG"),
            component_entry("내일", "NNG"),
            component_entry("매일", "NNG"),
            component_entry("친구", "NNG"),
            component_entry("학생", "NNG"),
            component_entry("일", "NNG"),
            component_entry("은", "JX"),
            component_entry("에도", "JKB+JX"),
        ]),
    );
    for (input, expected) in [
        ("내일은 다시 와.", None),
        ("매일에도 예외는 있어.", None),
        ("학생일 가능성이 있다.", Some("일")),
        ("친구일 수도 있다.", Some("일")),
        ("학생인들 어떻게 알겠니?", Some("인들")),
        ("무슨 일인지 살펴봐.", Some("인지")),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let spans = matcher.find_all_with_meta(source.as_bytes());
            let surfaces: Vec<String> = spans
                .iter()
                .map(|matched| source[matched.span.clone()].nfc().collect())
                .collect();
            assert_eq!(
                surfaces,
                expected.into_iter().collect::<Vec<_>>(),
                "{source}"
            );
        }
    }
}

#[test]
fn copula_endings_check_nominal_hosts_independently_of_predicate_analyses() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("먹을", "VV+ETM"),
            component_entry("먹", "NNG"),
            component_entry("접을", "VV+ETM"),
            component_entry("접", "NNG"),
            component_entry("찾을", "VV+ETM"),
            component_entry("을", "JKO"),
            component_entry("을", "ETM"),
            component_entry("걸", "VV"),
            component_entry("걷", "VV"),
            component_entry("지", "VV"),
            component_entry("짓", "VV"),
            component_entry("일", "VV"),
            component_entry("일", "NNG"),
            component_entry("하", "NNB"),
            component_entry("하", "VV"),
            component_entry("거", "NNB"),
            component_entry("거", "VV"),
            component_entry("가", "VV"),
            component_entry("가지", "NNG"),
            component_entry("가지", "VV"),
            component_entry("새", "NNG"),
            component_entry("새", "VV"),
            component_entry("토끼", "NNG"),
            component_entry("책", "NNG"),
            component_entry("출력하", "VV"),
            component_entry("때", "NNG"),
            component_entry("때", "VV"),
            component_entry("때면", "VV+EC"),
            component_entry("학교", "NNG"),
            component_entry("학교면", "NNP"),
            component_entry("대지", "NNG"),
            component_entry("대지면", "NNP"),
            component_entry("친구", "NNG"),
            component_entry("친", "VV+ETM"),
            component_entry("구면", "EC"),
            component_entry("참여", "NNG"),
            component_entry("참여한", "VV+ETM"),
            component_entry("할", "XSV+ETM"),
            component_entry("내릴", "VV+ETM"),
            component_entry("내일", "NNG"),
            component_entry("비", "NNG"),
            component_entry("비", "VV"),
            // The resource includes alternative whole-word analyses for both surfaces.
            component_entry("가지라고", "VV+EC"),
            component_entry("새라는", "NNG"),
            component_entry("거래", "NNG"),
            component_entry("정리하랍니다", "VV+EF"),
        ]),
    );
    for (input, expected) in [
        ("강아지가 먹을 거라나?", Some("거라나")),
        ("참여할 때면", Some("때면")),
        ("참여한 때면", Some("때면")),
        ("여기가 학교면 좋겠다.", Some("학교면")),
        ("대지면 충분하다.", Some("대지면")),
        ("친구면 도와주자.", Some("친구면")),
        ("내일 내릴 비면", Some("비면")),
        ("토끼가 먹을 가지면 충분하다.", Some("가지면")),
        // 받침 뒤의 생략과 체언 근거가 없는 동사 어간을 거절한다.
        ("책면", None),
        ("출력하면", None),
        ("이 종이는 나중에 접을 거라나?", Some("거라나")),
        ("동생이 찾을 거라나?", Some("거라나")),
        ("강아지가 먹을 거라고요?", Some("거라고요")),
        ("강아지가 먹을 거라는 소문을 들었다.", Some("거라는")),
        ("그게 먹을 거란 소문이 돌았다.", Some("거란")),
        ("포장한 게 가지란 설명을 들었다.", Some("가지란")),
        ("그 동물이 새란 말을 처음 들었다.", Some("새란")),
        ("그 사람은 토끼라는군.", Some("토끼라는군")),
        ("그 동물이 새라는군요.", Some("새라는군요")),
        ("그게 가지라는군.", Some("가지라는군")),
        ("그 동물이 새라네.", Some("새라네")),
        ("그게 가지라지?", Some("가지라지")),
        ("포장한 게 가지라오.", Some("가지라오")),
        ("토끼라는데 귀가 짧다.", Some("토끼라는데")),
        ("그게 먹을 거라는데요.", Some("거라는데요")),
        ("그것이 책이라는군요.", Some("이라는군요")),
        ("그는 자료를 출력하란 지시를 내렸다.", None),
        ("그는 자료를 출력하라는군.", None),
        ("그는 자료를 출력하라네.", None),
        ("그는 자료를 출력하라지?", None),
        ("그는 자료를 출력하라오.", None),
        ("그는 자료를 출력하라는데요.", None),
        ("내일은 오래 걸을 거라나?", Some("거라나")),
        ("여기에 집을 지을 거라나?", Some("거라나")),
        ("그건 가지라고 했다.", Some("가지라고")),
        ("그게 가지라고요?", Some("가지라고요")),
        ("찾은 동물이 새라는 소식을 들었다.", Some("새라는")),
        ("그 동물이 새라나?", Some("새라나")),
        ("그게 가지래요.", Some("가지래요")),
        ("그게 가지다.", Some("다")),
        ("오늘 구조한 새라며?", Some("새라며")),
        ("그 동물이 새라면서 왜 자꾸 물어봐?", Some("새라면서")),
        ("이건 강아지가 먹을 거래요.", Some("거래요")),
        ("문제는 거래요.", None),
        ("조용히 정리하랍니다.", None),
        ("보람도 없는 일을 하라고 요구했다.", None),
        ("혼자 가라나?", None),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let spans = matcher.find_all_with_meta(source.as_bytes());
            let ranges: Vec<_> = spans.iter().map(|matched| matched.span.clone()).collect();
            let expected: Vec<_> = expected
                .into_iter()
                .map(|surface| {
                    let decomposed: String = surface.nfd().collect();
                    let surface = if source == input {
                        surface
                    } else {
                        &decomposed
                    };
                    let start = source.find(surface).unwrap();
                    start..start + surface.len()
                })
                .collect();
            assert_eq!(ranges, expected, "{source}");
        }
    }
}

#[test]
fn negative_verb_keeps_its_independent_forms_across_hosts() {
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let compile = |query| {
        compile_embedded_with_resource(
            query,
            options.clone(),
            component_resource_from_entries([
                component_entry("끓", "VV"),
                component_entry("울", "VV"),
                component_entry("깊", "VA"),
                component_entry("적", "VV"),
                component_entry("적", "VA"),
                component_entry("울지", "NNP"),
                component_entry("울진", "NNP"),
                component_entry("지", "EC"),
                component_entry("지", "NNB"),
            ]),
        )
    };
    let adjective = compile("adj:않다");
    let verb = compile("v:않다");
    let automatic = compile("않다");
    for (input, surface) in [
        ("곰탕이 끓지 않고 식었다.", "않고"),
        ("장지갑이 옆에 있어도 곰탕이 끓지 않고 식었다.", "않고"),
        ("오징어를 넣었지만 우물이 깊지 않았다.", "않았다"),
        ("흑진주를 건진 우물이 깊지 않았다.", "않았다"),
        ("흑진주가 든 우물이 깊지 않았다.", "않았다"),
        ("익진 곰탕이 끓지 않고 식었다.", "않고"),
        ("곰탕은 끓지도 않았다.", "않았다"),
        ("곰탕은 끓진 않았다.", "않았다"),
        ("곰탕은 끓질 않았다.", "않았다"),
        ("우물이 깊지 않고 좁다.", "않고"),
        ("비가 적지 않았다.", "않았다"),
        ("울지 않고 떠났다.", "않고"),
        ("울진 않고 떠났다.", "않고"),
        ("음식이 익지 않았다.", "않았다"),
        ("끓지. 우물이 깊지 않았다.", "않았다"),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let needle = if source == input {
                surface.to_owned()
            } else {
                surface.nfd().collect()
            };
            let start = source.find(&needle).unwrap();
            let expected = start..start + needle.len();
            assert!(
                adjective.find_all_with_meta(source.as_bytes()).is_empty(),
                "{source}"
            );
            let matches = verb.find_all_with_meta(source.as_bytes());
            assert_eq!(matches[0].span, expected, "{source}");
            assert!(matches[0].atoms[0].origins.iter().all(|origin| {
                verb.plan().atoms[0].analyses[usize::from(origin.analysis_index)].fine_pos
                    == kfind_morph::FinePos::Verb
            }));
            let matches = automatic.find_all_with_meta(source.as_bytes());
            assert_eq!(matches[0].span, expected, "{source}");
            assert!(
                !matches[0].atoms[0].origins.iter().any(|origin| matches!(
                    automatic.plan().atoms[0].analyses[usize::from(origin.analysis_index)].morphology,
                    kfind_query::Morphology::Predicate(ref predicate)
                        if predicate.pos == kfind_morph::PredicatePos::AuxiliaryVerb
                )),
                "{source}"
            );
        }
    }
}

#[test]
fn independent_predicates_keep_original_coordinates_and_exclude_auxiliary_inflections() {
    let csv = concat!(
        "읽,2420,3578,2127,VV,*,T,읽,*,*,*,*\n",
        "잘나,1804,3571,3071,VA,*,F,잘나,*,*,*,*\n",
        "너무하,1804,3571,4098,VA,*,F,너무하,*,*,*,*\n",
    );
    let full = kfind_data::extract_mecab_ko_dic("test.csv", std::io::Cursor::new(csv))
        .unwrap()
        .into_pos_lexicon();
    let binary = encode_pos_lexicon(&full).unwrap();
    let lexicons = Arc::new(Lexicons::embedded_with(Some(&binary), None).unwrap());
    for (query, text, expected) in [
        ("v:하다", "읽어야 한다", Some("한다")),
        ("하다", "공부를 한다", Some("한다")),
        ("보다", "영화를 보았다", Some("보았다")),
        ("v:보다", "먹어 보았다", Some("보았다")),
        ("v:지다", "경기에서 진 선수", Some("진")),
        ("adj:질다", "진 밥", Some("진")),
        ("먹다", "먹고 싶다", Some("먹고")),
        ("싶다", "먹고 싶다", Some("싶다")),
        ("읽다", "읽지 않았다", Some("읽지")),
        ("너무하다", "너무하는 사람", Some("너무하는")),
        ("잘나다", "잘난 사람", Some("잘난")),
        ("아니하다", "아니하지 않았다", None),
        ("척하다", "모르는 척했다", None),
        ("재끼다", "해 재꼈다", None),
        ("피곤하다", "피곤한 사람", Some("피곤한")),
        ("우울하다", "우울한 사람", Some("우울한")),
        ("세련되다", "세련된 옷", Some("세련된")),
        ("v:잘나다", "잘난 사람", Some("잘난")),
        ("v:잘나다", "잘났다.", Some("잘났다")),
        ("adj:잘나다", "잘났다.", None),
        ("adj:하다", "공부를 한다", None),
        ("v:좋다", "좋은 날", None),
    ] {
        let matcher = compile_with_lexicons(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
            Arc::clone(&lexicons),
        );
        for input in [text.to_owned(), text.nfd().collect()] {
            let wanted = expected.map(|s| {
                let surface = if input == text {
                    s.to_owned()
                } else {
                    s.nfd().collect()
                };
                let start = input.find(&surface).unwrap();
                start..start + surface.len()
            });
            let hits = matcher.find_all_with_meta(input.as_bytes());
            assert_eq!(
                hits.into_iter().map(|h| h.span).collect::<Vec<_>>(),
                wanted.into_iter().collect::<Vec<_>>(),
                "{query} {input}"
            );
        }
    }
}

#[test]
fn verb_tag_does_not_generate_the_auxiliary_imperative() {
    let text = "하지 마라. 그림을 말았다.";
    for (query, expected) in [
        ("v:말다", vec!["말았다"]),
        ("말다", vec!["말았다"]),
        ("lit:마라", vec!["마라"]),
    ] {
        let matcher = compile(query, CompileOptions::default());
        let hits = matcher.find_all_with_meta(text.as_bytes());
        assert_eq!(
            hits.iter()
                .map(|hit| &text[hit.span.clone()])
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn malda_uses_only_main_verb_origins_with_possible_hosts() {
    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    let matchers = [
        compile("말다", options.clone()),
        compile_embedded_with_resource(
            "말다",
            options,
            component_resource_from_entries([component_entry("걷", "VV")]),
        ),
    ];
    let incomplete = format!(
        "{} 그만 마.",
        "기록 ".repeat(kfind_matcher::DEFAULT_ANALYSIS_WINDOW_LIMITS.max_raw_bytes)
    );
    for (input, expected) in [
        ("걱정 마.", Some("마")),
        ("바닥이 미끄러우니 걷지 마요.", Some("마요")),
        ("걷지는 마.", Some("마")),
        ("그 파일은 건드리진 마요.", Some("마요")),
        ("그는 끝내 웃고 말았다.", Some("말았다")),
        ("이번만큼은 꼭 성공하고야 말겠어요.", Some("말겠어요")),
        ("그림을 말았다.", Some("말았다")),
        (incomplete.as_str(), Some("마")),
        ("이건 마요네즈다.", None),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            for matcher in &matchers {
                let matches = matcher.find_all_with_meta(source.as_bytes());
                let spans_and_origins = matches
                    .iter()
                    .map(|matched| {
                        let surface = source[matched.span.clone()].nfc().collect::<String>();
                        let auxiliary = matched.atoms[0].origins.iter().any(|origin| {
                            matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)]
                                .fine_pos
                                == kfind_morph::FinePos::AuxiliaryVerb
                        });
                        (surface, auxiliary)
                    })
                    .collect::<Vec<_>>();
                let expected = expected.map(|surface| (surface.to_owned(), false));
                assert_eq!(
                    spans_and_origins,
                    expected.into_iter().collect::<Vec<_>>(),
                    "{source}"
                );
            }
        }
    }
}

#[test]
fn main_adjective_forms_survive_daga_constructions() {
    let matcher = compile_embedded_with_resource(
        "adj:못하다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([component_entry("붉", "VA")]),
    );
    for (input, surface) in [
        ("피는 붉다 못해 검은빛을 띠었다.", "못해"),
        ("견디다 못한 그는 결국 사실을 털어놓았다.", "못한"),
        ("더위에 참다가 못해 창문을 열었다.", "못해"),
        ("사람이 성실하지 못하다.", "못하다"),
        ("실력이 예전만 못하다.", "못하다"),
        ("다 먹었다. 실력이 예전만 못하다.", "못하다"),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let matches = matcher.find_all_with_meta(source.as_bytes());
            assert_eq!(matches.len(), 1, "{source}");
            let matched = &matches[0];
            assert_eq!(
                source[matched.span.clone()].nfc().collect::<String>(),
                surface
            );
            assert!(
                !matched.atoms[0].origins.iter().any(|origin| matches!(
                    matcher.plan().atoms[0].analyses[usize::from(origin.analysis_index)].morphology,
                    kfind_query::Morphology::Predicate(ref predicate)
                        if predicate.pos == kfind_morph::PredicatePos::AuxiliaryAdjective
                )),
                "{source}"
            );
        }
    }
}

#[test]
fn attached_adjective_adnominal_preserves_a_complete_modifier_beside_nominal_paths() {
    let entries = [
        component_entry("고른", "VV+ETM"),
        component_entry("찾은", "VV+ETM"),
        component_entry("만든", "VV+ETM"),
        component_entry("만", "VV+ETM"),
        component_entry("좋", "VA"),
        component_entry("은", "ETM"),
        component_entry("좋은", "VA+ETM"),
        component_entry("물건", "NNG"),
    ];
    let competing_nouns = [
        component_entry("고른좋은", "NNG"),
        component_entry("찾은좋은", "NNG"),
        component_entry("기계좋은", "NNG"),
        component_entry("든좋은", "NNP"),
    ];
    for (with_nominal_paths, resource) in [
        (false, component_resource_from_entries(entries.clone())),
        (
            true,
            component_resource_from_entries(entries.into_iter().chain(competing_nouns)),
        ),
    ] {
        let matcher = compile_embedded_with_resource(
            "adj:좋다",
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            resource,
        );
        for (input, expected) in [
            ("고른좋은 물건", Some("좋은")),
            ("찾은좋은 물건", Some("좋은")),
            ("만든좋은 물건", Some("좋은")),
            ("기계좋은 물건", None),
        ] {
            let decomposed: String = input.nfd().collect();
            for source in [input, &decomposed] {
                let actual = matcher
                    .find_all_with_meta(source.as_bytes())
                    .into_iter()
                    .map(|matched| source[matched.span].nfc().collect::<String>())
                    .collect::<Vec<_>>();
                assert_eq!(
                    actual,
                    expected.into_iter().collect::<Vec<_>>(),
                    "{source}, competing nominal paths: {with_nominal_paths}"
                );
            }
        }
    }
}

#[test]
fn attached_adjective_adnominal_requires_a_complete_left_predicate() {
    let matcher = compile_embedded_with_resource(
        "adj:세다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("게", "VCP+EC"),
            component_entry("인", "VCP+ETM"),
            component_entry("서약한", "VV+ETM"),
            component_entry("게셀", "NNP"),
            component_entry("셀", "VA+ETM"),
            component_entry("왕", "NNG"),
        ]),
    );
    for (input, expected) in [
        ("서약한셀 왕", Some("셀")),
        ("서약한게셀 왕", None),
        ("서약한 게셀 왕", None),
        ("인셀 왕", None),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let actual = matcher
                .find_all_with_meta(source.as_bytes())
                .into_iter()
                .map(|matched| source[matched.span].nfc().collect::<String>())
                .collect::<Vec<_>>();
            assert_eq!(actual, expected.into_iter().collect::<Vec<_>>(), "{source}");
        }
    }
}

#[test]
fn directive_quotation_requires_a_head_for_the_preceding_adnominal() {
    let matcher = compile_embedded_with_resource(
        "v:가지다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("넣", "VV"),
            component_entry("섞", "VV"),
            component_entry("을", "ETM"),
            component_entry("을", "JKO"),
            component_entry("을", "EC"),
            component_entry("볼", "VV+ETM"),
            component_entry("볼", "NNG"),
            component_entry("했다", "VV+EP+EF"),
            component_entry("부탁했다", "VV+EP+EF"),
            component_entry("곧바로", "MAG"),
            component_entry("분명히", "MAG"),
            component_entry("바로", "MAG"),
            component_entry("바", "NNB"),
            component_entry("로", "JKB"),
            component_entry("한", "VV+ETM"),
            component_entry("봤다", "VV+EP+EF"),
            component_entry("가지", "NNG"),
            component_entry("가지", "VV"),
            component_entry("것", "NNB"),
        ]),
    );
    for (input, matches) in [
        ("그건 볶음에 넣을 가지라고 했다.", false),
        ("소스에 섞을 가지라고 부탁했다.", false),
        ("그건 볶음에 넣을 가지라고 곧바로 했다.", false),
        ("“그건 볶음에 넣을 가지라고 곧바로 했다”라고 적었다.", false),
        (
            "\"그건 볶음에 넣을 가지라고 곧바로 했다\"라고 적었다.",
            false,
        ),
        (
            "‘소스에 섞을 가지라고 분명히 부탁했다’라는 기록이 있다.",
            false,
        ),
        ("“볶음에 넣을 것을 가지라고 곧바로 했다”라고 적었다.", true),
        ("볶음에 넣을 가지라고 곧바로 했다”라는 일부를 옮겼다.", true),
        ("소스에 섞을 가지라고 곧바로 분명히 부탁했다.", false),
        ("볶음에 넣을 것을 가지라고 곧바로 했다.", true),
        ("볶음에 넣을 가지라고 곧바로 한 사람을 봤다.", true),
        ("볶음에 넣을 가지라고 곧바로, 했다.", true),
        ("볶음에 넣을 가지라고 곧바로\u{2028}했다.", true),
        ("볶음에 넣을\u{2028}가지라고 곧바로 했다.", true),
        ("소스에 섞을\u{2029}가지라고 분명히 부탁했다.", true),
        ("소스에 섞을\n가지라고 분명히 부탁했다.", true),
        ("볶음에 넣을 가지라고 바로 했다.", true),
        ("볶음에 넣을 것을 가지라고 했다.", true),
        ("볶음에 넣을 가지라고 한 사람을 봤다.", true),
        ("넣을? 가지라고 했다.", true),
        ("인형 얼굴에 붙일 볼 가지라고 했다.", true),
        ("나중에 빚을 가지라고 했다.", true),
        ("그는 이 기회를 가지라고 했다.", true),
    ] {
        let decomposed: String = input.nfd().collect();
        for source in [input, &decomposed] {
            let needle = if source == input {
                "가지라고".to_owned()
            } else {
                "가지라고".nfd().collect()
            };
            let start = source.find(&needle).unwrap();
            let expected: Vec<_> = matches
                .then_some(start..start + needle.len())
                .into_iter()
                .collect();
            let spans: Vec<_> = matcher
                .find_all_with_meta(source.as_bytes())
                .into_iter()
                .map(|matched| matched.span)
                .collect();
            assert_eq!(spans, expected, "{source}");
        }
    }
}

#[test]
fn copula_omission_keeps_nominal_final_i_as_part_of_the_host() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("종", "NNG"),
            component_entry("종이", "NNG"),
            component_entry("오", "NR"),
            component_entry("오이", "NNG"),
            component_entry("차", "NNG"),
            component_entry("차이", "NNG"),
            component_entry("차이", "VV"),
            component_entry("사이", "NNG"),
            component_entry("사이죠", "NNP"),
            component_entry("연필", "NNG"),
            component_entry("이", "JKS"),
            component_entry("이", "JKB"),
            component_entry("이", "JX"),
            component_entry("한국", "NNP"),
            component_entry("에서", "JKB"),
        ]),
    );
    for (input, surface) in [
        ("요리 재료는 오이래요.", "오이래요"),
        ("이건 종이라고 했다.", "종이라고"),
        ("이건 차이라며 다시 확인했다.", "차이라며"),
        ("이게 오이라면 먹겠어요.", "오이라면"),
        ("그것이 종이라도 함부로 버릴 수는 없다.", "종이라도"),
        ("이게 종이라니 믿기지 않는다.", "종이라니"),
        ("재료가 종이라서 잘 찢어진다.", "종이라서"),
        ("재료가 종이네요.", "종이네요"),
        ("재료가 종이지만 제법 단단하다.", "종이지만"),
        ("그건 차이라서 다시 살펴봤어.", "차이라서"),
        ("우리는 친한 사이죠?", "사이죠"),
        ("이건 연필이래요.", "이래요"),
        ("이게 연필이라면 써 보겠어요.", "이라면"),
        ("한국에서라면 쉽게 해결된다.", "한국에서라면"),
    ] {
        let input_nfd: String = input.nfd().collect();
        let surface_nfd: String = surface.nfd().collect();
        for (source, expected) in [(input, surface), (&input_nfd, &surface_nfd)] {
            let start = source
                .find(expected)
                .expect("expected surface occurs in the text");
            let spans: Vec<_> = matcher
                .find_all_with_meta(source.as_bytes())
                .into_iter()
                .map(|matched| matched.span)
                .collect();
            let expected_span = start..start + expected.len();
            assert_eq!(
                spans.as_slice(),
                std::slice::from_ref(&expected_span),
                "{source}"
            );
        }
    }
}

#[test]
fn copula_ra_endings_keep_concessive_ambiguity_and_require_nominal_evidence() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("동생", "NNG"),
            component_entry("친구", "NNG"),
            component_entry("어머니", "NNG"),
            component_entry("가", "NNG"),
            component_entry("가", "VV"),
            component_entry("산책", "NNG"),
            component_entry("이라도", "JX"),
            component_entry("라면", "NNG"),
            component_entry("뭐", "NP"),
            component_entry("뭐", "MAG"),
            component_entry("하노", "NNP"),
            component_entry("하", "VV"),
            component_entry("노라", "EF"),
        ]),
    );
    let text = "동생이라네 친구라네 어머니시라니. 가라니? 산책이라도 하자. 뭐라고 해도 소용없다. 하노라. 라면을 먹자.";
    assert_eq!(
        matcher
            .find_all_with_meta(text.as_bytes())
            .iter()
            .map(|matched| &text[matched.span.clone()])
            .collect::<Vec<_>>(),
        ["이라네", "친구라네", "어머니시라니", "이라도", "뭐라고"],
    );
}

#[test]
fn subject_and_derived_modifiers_require_a_nominal_head() {
    let resource = component_resource_from_entries([
        component_entry("학식", "NNG"),
        component_entry("많", "VA"),
        component_entry("밝", "VA"),
        component_entry("은", "EC"),
        component_entry("물", "NNG"),
        component_entry("증액", "NNG"),
        component_entry("기업", "NNG"),
        component_entry("설립", "NNG"),
        component_entry("이", "JKS"),
        component_entry("을", "JKO"),
        component_entry("있는", "VA+ETM"),
        component_entry("흐르는", "VV+ETM"),
        component_entry("읽", "VV"),
        component_entry("고", "EC"),
        component_entry("지", "EC"),
        component_entry("있", "VX"),
        component_entry("않", "VX"),
        component_entry("않", "NNG"),
        component_entry("는", "JX"),
        component_entry("는", "ETM"),
        component_entry("싶", "VX"),
        component_entry("은", "ETM"),
        component_entry("된", "VV+ETM"),
        component_entry("한", "XSV+ETM"),
        component_entry("사", "VV"),
        component_entry("가", "VV"),
        component_entry("람", "EF"),
        component_entry("사람", "NNG"),
        component_entry("가람", "NNG"),
        component_entry("겁니다", "NNB+VCP+EF"),
        component_entry("겁니다", "VV+EF"),
    ]);
    for (lemma, left, token) in [
        ("사다", "학식이 있는", "사람"),
        ("사다", "많은", "사람"),
        ("살다", "밝은", "사람"),
        ("살다", "기업을 설립한", "사람"),
        ("가다", "물이 흐르는", "가람"),
        ("가다", "읽고 있는", "가람"),
        ("사다", "읽지 않는", "사람"),
        ("걸다", "읽고 싶은", "겁니다"),
        ("걸다", "증액이 된", "겁니다"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for (prefix, word) in [
            (left.to_owned(), token.to_owned()),
            (left.nfd().collect(), token.nfd().collect()),
        ] {
            let text = format!("{prefix} {word}");
            assert!(
                matcher.find_all_with_meta(text.as_bytes()).is_empty(),
                "{text}"
            );
            let separated = format!("{prefix}\n{word}");
            let hits = matcher.find_all_with_meta(separated.as_bytes());
            assert_eq!(hits.len(), 1, "{separated}");
            assert_eq!(hits[0].span, prefix.len() + 1..separated.len());
        }
    }
}

#[test]
fn structural_honorifics_require_a_following_ending() {
    let resource = component_resource_from_entries([
        component_entry("메", "VV"),
        component_entry("읽", "VV"),
        component_entry("시", "EP"),
        component_entry("시", "EF"),
        component_entry("으시", "EP"),
        component_entry("으시", "EC"),
        component_entry("고", "EC"),
    ]);
    for (lemma, unfinished, complete) in [
        ("메다", "메시 데이터", "메시고"),
        ("읽다", "읽으시", "읽으시고"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for (negative, positive) in [
            (unfinished.to_owned(), complete.to_owned()),
            (unfinished.nfd().collect(), complete.nfd().collect()),
        ] {
            assert!(
                matcher.find_all_with_meta(negative.as_bytes()).is_empty(),
                "{negative}"
            );
            let hits = matcher.find_all_with_meta(positive.as_bytes());
            assert_eq!(hits.len(), 1, "{positive}");
            assert_eq!(hits[0].span, 0..positive.len());
        }
    }
}

#[test]
fn counted_unit_requires_a_modifier_and_a_following_nominal() {
    let resource = component_resource_from_entries([
        component_entry("여러", "MM"),
        component_entry("두", "MM"),
        component_entry("몇", "MM"),
        component_entry("가지", "NNBC"),
        component_entry("가", "VV"),
        component_entry("지", "EC"),
        component_entry("방법", "NNG"),
        component_entry("새로운", "VA+ETM"),
        component_entry("멋진", "VA+ETM"),
        component_entry("못한", "VX+ETM"),
        component_entry("자료", "NNG"),
        component_entry("를", "JKO"),
        component_entry("자료를", "NNG+JKO"),
        component_entry("않다", "VX+EF"),
    ]);
    for (lemma, left, word, right, valid) in [
        ("가다", "여러 ", "가지", " 방법", false),
        ("가다", "몇 ", "가지", " 새로운 방법", false),
        ("가다", "두 ", "가지", " 멋진 자료", false),
        ("가다", "두 ", "가지", "였습니다.", false),
        ("가다", "두 ", "가지", " 새로운\n방법", true),
        ("가다", "몇 ", "가지", " 못한 방법", true),
        ("가다", "두 ", "가지", " 자료를 받았다.", false),
        ("가다", "몇 ", "가지", " 않다.", true),
        ("가다", "두 ", "가지", ", 방법", true),
        ("가다", "두 ", "가지", "\n방법", true),
        ("가다", "집에 ", "가지", " 말자.", true),
        ("사다", "몇 개는 ", "사지", " 말자.", true),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            lemma,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        for (prefix, token, suffix) in [
            (left.to_owned(), word.to_owned(), right.to_owned()),
            (
                left.nfd().collect(),
                word.nfd().collect(),
                right.nfd().collect(),
            ),
        ] {
            let text = format!("{prefix}{token}{suffix}");
            let matches = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(matches.len(), usize::from(valid), "{text}");
            if valid {
                assert_eq!(
                    matches[0].span,
                    prefix.len()..prefix.len() + token.len(),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn a_finite_verb_cannot_head_an_object_and_adnominal_phrase() {
    let matcher = compile_with_full_pos_and_resource(
        "걸다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        component_resource_from_entries([
            component_entry("제한", "NNG"),
            component_entry("글", "NNG"),
            component_entry("을", "JKO"),
            component_entry("없앨", "VV+ETM"),
            component_entry("쓴", "VV+ETM"),
            component_entry("묻", "VV"),
            component_entry("읽", "VV"),
            component_entry("있", "VA"),
            component_entry("었", "EP"),
            component_entry("는", "ETM"),
            component_entry("는", "EC"),
            component_entry("을", "ETM"),
            component_entry("을", "EC"),
            component_entry("고서는", "EC"),
            component_entry("나", "NP"),
            component_entry("는", "JX"),
            component_entry("나는", "VV+ETM"),
            component_entry("겁니다", "NNB+VCP+EF"),
            component_entry("겁니까", "NNB+VCP+EF"),
            component_entry("겁니다", "VV+EF"),
            component_entry("겁니까", "VV+EF"),
        ]),
    );
    for (prefix, word, valid) in [
        ("제한을 없앨 ", "겁니다", false),
        ("점을 묻는 ", "겁니다", false),
        ("글을 읽는 ", "겁니까", false),
        ("비어 있는 ", "겁니다", false),
        ("있었을 ", "겁니다", false),
        ("글을 읽고서는 ", "겁니다", true),
        ("묻는, ", "겁니다", true),
        ("묻는\n", "겁니다", true),
        ("글을 쓴 ", "겁니까", false),
        ("글을 나는 ", "겁니다", true),
        ("글을 ", "겁니까", true),
        ("글을 쓴, ", "겁니다", true),
        ("글을 쓴\n", "겁니다", true),
    ] {
        for (left, right) in [
            (prefix.to_owned(), word.to_owned()),
            (prefix.nfd().collect(), word.nfd().collect()),
        ] {
            let text = format!("{left}{right}");
            let matches = matcher.find_all_with_meta(text.as_bytes());
            assert_eq!(matches.len(), usize::from(valid), "{text}");
            if valid {
                assert_eq!(matches[0].span, left.len()..text.len(), "{text}");
            }
        }
    }
}

#[test]
fn retrospective_bieup_fusion_checks_nominal_hosts_and_competing_predicates() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("누구", "NP"),
            component_entry("의사", "NNG"),
            component_entry("거", "NNB"),
            component_entry("거", "VV"),
            component_entry("겁니다", "NNB+VCP+EF"),
            component_entry("가", "NNG"),
            component_entry("가", "VV"),
            component_entry("갑니다", "NNG+VCP+EF"),
            component_entry("갑니다", "VV+EF"),
            component_entry("아", "NNG"),
            component_entry("알", "VV"),
        ]),
    );
    let text = "누굽디까? 의삽디다. 겁디까? 갑디까? 압디까? 의사입디까?";
    assert_eq!(
        matcher
            .find_all_with_meta(text.as_bytes())
            .iter()
            .map(|matched| &text[matched.span.clone()])
            .collect::<Vec<_>>(),
        ["누굽디까", "의삽디다", "겁디까", "입디까"],
    );
}

#[test]
fn contracted_report_concessives_match_the_complete_connective() {
    let resource = component_resource_from_entries([
        component_entry("학생", "NNG"),
        component_entry("의사", "NNG"),
    ]);
    let cases = [
        (
            "v",
            "울다",
            "개똥이가 운대도 온 얼굴을 찡그릴 뿐이다. 아이가 운대도를 듣는다.",
            &["운대도"][..],
        ),
        (
            "v",
            "가다",
            "간대도 상관없다. 지금 가는대도 못 만난다.",
            &["간대도"],
        ),
        (
            "v",
            "읽다",
            "읽는대도, 읽었대도, 읽으시겠대도, 읽으래도, 읽는데도. 읽대도.",
            &[
                "읽는대도",
                "읽었대도",
                "읽으시겠대도",
                "읽으래도",
                "읽는데도",
            ],
        ),
        (
            "adj",
            "춥다",
            "춥대도 겉옷을 벗는다. 춥는대도 겉옷을 벗는다.",
            &["춥대도"],
        ),
        (
            "adj",
            "이다",
            "학생이래도 보호자가 필요하다. 의사래도 모를 수 있다.",
            &["이래도", "의사래도"],
        ),
        (
            "adj",
            "아니다",
            "오류가 아니래도 자세히 살펴본다.",
            &["아니래도"],
        ),
    ];
    let full_data = LexiconData {
        predicates: [
            ("울다", DataFinePos::Vv),
            ("가다", DataFinePos::Vv),
            ("읽다", DataFinePos::Vv),
            ("춥다", DataFinePos::Va),
            ("이다", DataFinePos::Vcp),
            ("아니다", DataFinePos::Vcn),
        ]
        .into_iter()
        .map(|(lemma, pos)| PredicateRecord {
            lemma: lemma.to_owned(),
            pos,
            alternation: DataAlternation::Regular,
            flags: Default::default(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        })
        .collect(),
        ..LexiconData::default()
    };
    let mut lexicons = Lexicons::embedded().expect("embedded lexicons must be valid");
    lexicons
        .load_full_pos(
            &encode_pos_lexicon(&collect_pos_entries(&full_data)).expect("valid test POS"),
        )
        .expect("test full-POS lexicon must load");
    let lexicons = Arc::new(lexicons);
    for (pos, lemma, text, expected) in cases {
        let boundary = if lemma == "이다" {
            BoundaryPolicy::Smart
        } else {
            BoundaryPolicy::Token
        };
        for query in [format!("{pos}:{lemma}"), lemma.to_owned()] {
            let matcher = compile_with_lexicons_and_resource(
                &query,
                CompileOptions {
                    boundary,
                    ..CompileOptions::default()
                },
                Arc::clone(&lexicons),
                Arc::clone(&resource),
            );
            assert_eq!(
                matcher
                    .find_all_with_meta(text.as_bytes())
                    .iter()
                    .map(|matched| &text[matched.span.clone()])
                    .collect::<Vec<_>>(),
                expected,
                "{query}: {text}",
            );
        }
    }
}

#[test]
fn copula_reporting_and_ro_endings_preserve_explicit_and_omitted_spans() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("모양", "NNG"),
            component_entry("컴퓨터", "NNG"),
            component_entry("작가", "NNG"),
            component_entry("봄", "NNG"),
            component_entry("이야기", "NNG"),
            component_entry("이", "NP"),
            component_entry("이래", "VA+EF"),
            component_entry("미", "NNG"),
            component_entry("미래", "NNG"),
        ]),
    );
    let text = "모양이래? 컴퓨터래요. 작가시란다. 봄이로구나. 이야기로되. 이래? 성적은 미래요.";
    assert_eq!(
        matcher
            .find_all_with_meta(text.as_bytes())
            .iter()
            .map(|matched| &text[matched.span.clone()])
            .collect::<Vec<_>>(),
        [
            "이래",
            "컴퓨터래요",
            "작가시란다",
            "이로구나",
            "이야기로되",
            "이래",
            "미래요"
        ],
    );
}

#[test]
fn common_copula_endings_preserve_vowel_contraction_and_attached_alternatives() {
    let matcher = compile_embedded_with_resource(
        "adj:이다",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("학생", "NNG"),
            component_entry("어디", "NP"),
            component_entry("모자", "NNG"),
            component_entry("영숙", "NNP"),
            component_entry("동생", "NNG"),
            component_entry("뭐야", "NP+VCP+EC"),
            component_entry("차례", "NNG"),
            component_entry("집", "NNG"),
            component_entry("아니", "VCN"),
            component_entry("철수", "NNP"),
            component_entry("친구", "NNG"),
            component_entry("하다", "NNG"),
            component_entry("하시", "NNG"),
            component_entry("하", "VV"),
            component_entry("다니", "EC"),
            component_entry("이자", "NNG"),
        ]),
    );
    // 철수야 can be an address or a predicate with an omitted subject.
    let text = "학생이자 어디니? 학생이에요. 모자예요. 영숙이예요. 동생이야. 뭐야? 차례네. 집예요. 아니예요. 철수야! 학생야. 집이야 언제든 비어 있다. 친구네 갔다. 하다니. 하시지요. 이자 비용이 올랐다.";
    assert_eq!(
        matcher
            .find_all_with_meta(text.as_bytes())
            .iter()
            .map(|matched| &text[matched.span.clone()])
            .collect::<Vec<_>>(),
        [
            "이자",
            "어디니",
            "이에요",
            "모자예요",
            "영숙이예요",
            "이야",
            "뭐야",
            "차례네",
            "철수야"
        ],
    );
}

#[test]
fn standalone_pronoun_subject_does_not_use_the_copula_ending_fallback() {
    let matcher = compile_with_full_pos_and_resource(
        "adj:이다",
        CompileOptions::default(),
        component_resource_from_entries([
            component_entry("이", "VCP"),
            component_entry("게", "EC"),
            component_entry("이게", "NP+JKS"),
            component_entry("뭐야", "NP+VCP+EC"),
        ]),
    );
    let text = "이게 뭐야?";
    assert_eq!(
        matcher
            .find_all_with_meta(text.as_bytes())
            .iter()
            .map(|matched| &text[matched.span.clone()])
            .collect::<Vec<_>>(),
        ["뭐야"],
    );
}

#[test]
fn direct_particle_plans_validate_the_attached_host_in_smart_mode() {
    let options = CompileOptions {
        global_pos: Some(CoarsePos::Particle),
        ..CompileOptions::default()
    };
    for (query, accepted, rejected) in [
        ("는", ["사용자는", "권한은"], ["사용자은", "권한는"]),
        ("로", ["길로", "학교로"], ["길으로", "집로"]),
        ("나", ["집이나", "바다나"], ["집나", "바다이나"]),
        ("나마", ["집이나마", "바다나마"], ["집나마", "바다이나마"]),
        ("라도", ["집이라도", "바다라도"], ["집라도", "사용자이라도"]),
        ("랑", ["집이랑", "바다랑"], ["집랑", "바다이랑"]),
    ] {
        let matcher = compile(query, options.clone());
        for text in accepted {
            assert!(
                matcher.find_at_with_meta(text.as_bytes(), 0).is_some(),
                "direct particle query {query:?} rejected {text:?}"
            );
        }
        for text in rejected {
            assert!(
                matcher.find_at_with_meta(text.as_bytes(), 0).is_none(),
                "direct particle query {query:?} accepted {text:?}"
            );
        }
    }
}

#[test]
fn action_ja_preserves_both_origins_on_the_same_span() {
    let resource = component_resource_from_entries([
        component_entry("먹", "VV"),
        component_entry("자", "EF"),
        component_entry("자", "EC"),
        component_entry("마는", "JX"),
        component_entry("크", "VA"),
        component_expression_entry("커", "VA+EC", "크/VA/*+어/EC/*"),
        component_entry("지", "VX"),
    ]);
    let matcher = compile_with_full_pos_and_resource(
        "v:먹다",
        CompileOptions::default(),
        Arc::clone(&resource),
    );
    let hits = matcher.find_all_with_meta("먹자마는".as_bytes());
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].span, 0.."먹자".len());
    assert!(hits[0].atoms[0].origins.iter().all(|origin| {
        origin
            .rule_path
            .iter()
            .all(|rule| rule.as_str() != "ending.connective-ja")
    }));
    for (query, text, form) in [
        ("v:가다", "가자 비가 왔다.", "가자"),
        ("v:먹다", "먹자 배가 불렀다.", "먹자"),
        ("aux:지다", "규모가 커지자 나눴다.", "지자"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions::default(),
            Arc::clone(&resource),
        );
        let hits = matcher.find_all_with_meta(text.as_bytes());
        let start = text.find(form).unwrap();
        assert_eq!(hits.len(), 1, "{query} {text}");
        assert_eq!(hits[0].span, start..start + form.len());
        for id in ["ending.connective-ja", "ending.propositive-ja"] {
            assert!(
                hits[0].atoms[0]
                    .origins
                    .iter()
                    .any(|origin| origin.rule_path.iter().any(|rule| rule.as_str() == id)),
                "{query} {id}"
            );
        }
    }
}

#[test]
fn untagged_search_preserves_lexical_matches_and_literal_fallback() {
    let smart = compile("이", CompileOptions::default());
    let input = "이 책, 집이, 날씨가";
    let hits = smart.find_all_with_meta(input.as_bytes());
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].span, 0.."이".len());
    assert!(hits[0].atoms[0].origins.iter().all(|origin| {
        !origin
            .rule_path
            .iter()
            .any(|rule| rule.as_str() == "particle.subject")
    }));

    let any = compile(
        "이",
        CompileOptions {
            boundary: BoundaryPolicy::Any,
            ..CompileOptions::default()
        },
    );
    assert!(any.find_at_with_meta("날씨가".as_bytes(), 0).is_none());
    let exact = compile("에서", CompileOptions::default());
    assert!(exact.find_at_with_meta("에서".as_bytes(), 0).is_some());
    assert!(exact.find_at_with_meta("학교에서".as_bytes(), 0).is_none());
    let noun = compile("사용자", CompileOptions::default());
    for surface in ["사용자가", "사용자는", "사용자를"] {
        let matches = noun.find_all_with_meta(surface.as_bytes());
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].span, 0..surface.len());
    }
}

#[test]
fn smart_particle_distinguishes_a_bound_stem_from_a_written_host() {
    use unicode_normalization::UnicodeNormalization;

    let resource = component_resource_from_entries([
        component_entry("같", "VA"),
        component_expression_entry("같은", "VA+ETM", "같/VA/*+은/ETM/*"),
        component_entry("나오", "VV"),
        component_expression_entry("나오는", "VV+ETM", "나오/VV/*+는/ETM/*"),
        component_entry("먹", "VV"),
        component_entry("먹", "NNG"),
        component_expression_entry("먹은", "VV+ETM", "먹/VV/*+은/ETM/*"),
    ]);
    let resolver = kfind_morph::ConstraintResolver::new(Arc::clone(&resource));
    assert!(resolver.has_only_bound_predicate_stem("같"));
    assert!(resolver.has_predicate_adnominal_analysis("같은"));
    let matcher = compile_with_full_pos_and_resource(
        "j:는",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..CompileOptions::default()
        },
        resource,
    );
    for (source, expected) in [
        ("같은 길을 걷는다.", None),
        ("나오는 사람이 있다.", None),
        ("먹은 색이 진하다.", Some("은")),
        ("‘같’은 동사에 붙지 않는다.", Some("은")),
        ("API는 응답한다.", Some("는")),
    ] {
        for nfd in [false, true] {
            let source = if nfd {
                source.nfd().collect()
            } else {
                source.to_owned()
            };
            let expected = expected.map(|particle| {
                if nfd {
                    particle.nfd().collect::<String>()
                } else {
                    particle.to_owned()
                }
            });
            let hits = matcher.find_all_with_meta(source.as_bytes());
            let returned = hits
                .iter()
                .map(|matched| source[matched.span.clone()].to_owned())
                .collect::<Vec<_>>();
            assert_eq!(
                returned,
                expected.into_iter().collect::<Vec<_>>(),
                "{source:?}"
            );
        }
    }
}

#[test]
fn smart_direct_particles_check_written_hosts_and_keep_original_offsets() {
    use unicode_normalization::UnicodeNormalization;

    let options = CompileOptions {
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for (query, host, particle) in [
        ("j:는", "API", "는"),
        ("j:는", "3", "은"),
        ("j:는", "foo_Bar", "은"),
        ("j:는", "모델v2.1", "은"),
        ("j:는", "12.5kg", "은"),
        ("j:는", "C++", "은"),
        ("j:는", "F#", "은"),
        ("j:는", "(API)", "는"),
        ("j:는", "“배”", "는"),
        ("j:를", "\"HTTP\"", "를"),
        ("j:를", "100", "을"),
        ("j:가", "v2", "가"),
        ("j:에서", "React", "에서"),
    ] {
        let matcher = compile(query, options.clone());
        for (host, particle) in [
            (host.to_owned(), particle.to_owned()),
            (host.nfd().collect(), particle.nfd().collect()),
        ] {
            let input = format!("{host}{particle}");
            let matches = matcher.find_all_with_meta(input.as_bytes());
            let [matched] = matches.as_slice() else {
                panic!("expected one particle for {query} {input}, got {matches:?}");
            };
            assert_eq!(matched.span, host.len()..input.len(), "{query} {input}");
        }
    }
    let topic = compile("j:는", options);
    for input in ["권한는", "(배)은", "API 는", "API)는", "API는Handler"] {
        assert!(
            topic.find_all_with_meta(input.as_bytes()).is_empty(),
            "{input}"
        );
    }
}

#[test]
fn direct_particle_plans_preserve_token_and_any_boundary_modes() {
    let token = compile(
        "j:는",
        CompileOptions {
            boundary: BoundaryPolicy::Token,
            ..CompileOptions::default()
        },
    );
    assert!(token.find_at_with_meta("는".as_bytes(), 0).is_some());
    assert!(token.find_at_with_meta("사용자는".as_bytes(), 0).is_none());

    let any = compile(
        "j:는",
        CompileOptions {
            boundary: BoundaryPolicy::Any,
            ..CompileOptions::default()
        },
    );
    assert!(any.find_at_with_meta("권한는".as_bytes(), 0).is_some());
}

fn compile(query: &str, options: CompileOptions) -> MorphMatcher {
    let lexicons = Arc::new(Lexicons::embedded().expect("embedded lexicons must be valid"));
    compile_with_lexicons(query, options, lexicons)
}

fn compile_embedded_with_component(query: &str, options: CompileOptions) -> MorphMatcher {
    compile_embedded_with_resource(query, options, component_resource())
}

fn compile_embedded_with_resource(
    query: &str,
    options: CompileOptions,
    resource: Arc<ComponentResource>,
) -> MorphMatcher {
    let lexicons = Arc::new(Lexicons::embedded().expect("embedded lexicons must be valid"));
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let plan = Arc::new(compile_query(query, &options, &analyzer).expect("query must compile"));
    MorphMatcher::with_component_resource(plan, resource)
        .expect("component-aware matcher must build")
}

fn component_resource_from_entries(
    entries: impl IntoIterator<Item = MecabSourceMorphologyEntry>,
) -> Arc<ComponentResource> {
    let entries = entries.into_iter().collect::<Vec<_>>();
    let bytes = encode_component_resource([8; 32], &entries).expect("valid component entries");
    Arc::new(
        decode_component_resource("test", bytes, &[8; 32]).expect("component entries must decode"),
    )
}

fn compile_with_full_pos(query: &str, options: CompileOptions) -> MorphMatcher {
    compile_with_full_pos_and_resource(query, options, component_resource())
}

fn compile_with_full_pos_and_resource(
    query: &str,
    options: CompileOptions,
    resource: Arc<ComponentResource>,
) -> MorphMatcher {
    compile_with_lexicons_and_resource(query, options, Arc::new(full_pos_test_lexicons()), resource)
}

fn full_pos_test_lexicons() -> Lexicons {
    let mut lexicons = Lexicons::embedded().expect("embedded lexicons must be valid");
    let full_data = LexiconData {
        predicates: [
            ("지다", DataFinePos::Vx),
            ("그렇다", DataFinePos::Vx),
            ("넣다", DataFinePos::Vx),
            ("쌓다", DataFinePos::Vx),
            ("두다", DataFinePos::Vv),
            ("읽다", DataFinePos::Vv),
        ]
        .into_iter()
        .map(|(lemma, pos)| PredicateRecord {
            lemma: lemma.to_owned(),
            pos,
            alternation: DataAlternation::Regular,
            flags: Default::default(),
            overrides: Vec::new(),
            derivations: Vec::new(),
        })
        .collect(),
        nominals: vec![NominalRecord {
            lemma: "전체사전표식".to_owned(),
            pos: DataFinePos::Nng,
            flags: Default::default(),
            overrides: Vec::new(),
        }],
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap())
        .expect("test full-POS lexicon must load");
    lexicons
}

fn compile_with_lexicons(
    query: &str,
    options: CompileOptions,
    lexicons: Arc<Lexicons>,
) -> MorphMatcher {
    compile_with_lexicons_and_resource(query, options, lexicons, component_resource())
}

fn compile_with_lexicons_and_resource(
    query: &str,
    options: CompileOptions,
    lexicons: Arc<Lexicons>,
    resource: Arc<ComponentResource>,
) -> MorphMatcher {
    let analyzer = LexiconQueryAnalyzer::new(lexicons);
    let plan = Arc::new(compile_query(query, &options, &analyzer).expect("query must compile"));
    if plan.requires_component_resource() || plan.has_optional_component_programs() {
        MorphMatcher::with_component_resource(plan, resource)
            .expect("component-aware matcher must build")
    } else {
        MorphMatcher::new(plan).expect("matcher must build")
    }
}

fn component_resource() -> Arc<ComponentResource> {
    static RESOURCE: OnceLock<Arc<ComponentResource>> = OnceLock::new();
    Arc::clone(RESOURCE.get_or_init(|| {
        let entries = [
            component_entry("매일", "MAG"),
            component_entry("매", "NNG"),
            component_entry("일", "VCP"),
            component_entry("걷", "VV"),
            component_entry("걸", "VV"),
            component_entry("었", "EP"),
            component_entry("어", "EF"),
            component_entry("어", "EC"),
            component_expression_entry("걸었어", "VV+EP+EF", "걸/VV/*+었/EP/*+어/EF/*"),
            component_expression_entry("왔", "VV+EP", "오/VV/*+았/EP/*"),
            component_entry("있", "VV"),
            component_entry("않", "VV"),
            component_entry("으니까", "EC"),
            component_entry("었다", "EP+EF"),
            component_entry("다는", "EF+ETM"),
            component_entry("다", "EF"),
            component_entry("는", "ETM"),
            component_entry("는", "JX"),
            component_expression_entry("위해", "VV+EC", "위하/VV/*+어/EC/*"),
            component_expression_entry("대해", "VV+EC", "대하/VV/*+어/EC/*"),
            component_entry("없", "VA"),
            component_entry("서는", "EC+JX"),
            component_entry("지는", "EC+JX"),
            component_entry("서를", "EC+JKO"),
            component_entry("지를", "EC+JKO"),
            component_entry("이렇", "VA"),
            component_entry("게", "EC"),
            component_entry("도", "JX"),
            component_expression_entry("이렇게", "MAG", "이렇게/MAG/*"),
            component_entry("메꾸", "VV"),
            component_entry("졌", "VX+EP"),
            component_entry("떨", "VV"),
            component_entry("진", "VX+ETM"),
            component_entry("떨어진", "VV+ETM"),
            component_entry("길", "VA"),
            component_entry("달라", "VA+EC"),
            component_entry("사", "NNG"),
            component_entry("사진", "NNG"),
            component_entry("만", "VV"),
            component_entry("들려", "EC"),
            component_expression_entry("만들려", "VV+EC", "만들/VV/*+려고/EC/*"),
            component_entry("한", "VA+ETM"),
            component_expression_entry("한다", "VV+EF", "하/VV/*+ㄴ다/EF/*"),
            component_entry("새", "MM"),
            component_entry("새", "NNG"),
            component_entry("기능", "NNG"),
            component_entry("문서", "NNG"),
            component_entry("학교", "NNG"),
            component_entry("학교에서", "NNG"),
            component_entry("자본주", "NNG"),
            component_expression_entry("자본주의", "NNG", "자본/NNG/*+주의/NNG/*"),
            component_entry("에", "NNG"),
            component_entry("에서", "JKB"),
            component_entry("서", "JKB"),
            component_entry("서", "EC"),
            component_entry("복합", "NNG"),
            component_entry("명사", "NNG"),
            component_entry("복합명사", "NNG"),
            component_entry("를", "JKO"),
            component_entry("너무", "MAG"),
            component_entry("너무", "NNG"),
            component_entry("빨", "NNG"),
            component_entry("빨라도", "VA+EC"),
            component_entry("제", "MM"),
            component_entry("제", "NP"),
            component_entry("나라", "NNG"),
            component_entry("한", "MM"),
            component_entry("한", "NR"),
            component_entry("박자", "NNG"),
            component_entry("주", "VV"),
            component_entry("지", "EC"),
            component_entry("주지", "NNG"),
            component_expression_entry("주지", "VV+EC", "주/VV/*+지/EC/*"),
            component_entry("온", "MM"),
            component_expression_entry("온", "VV+ETM", "오/VV/*+ᆫ/ETM/*"),
            component_entry("누군가", "NP"),
            component_expression_entry("누군가", "NP+VCP+EF", "누구/NP/*+이/VCP/*+ᆫ가/EF/*"),
            component_entry("무언가", "NNG"),
            component_expression_entry("무언가", "NP+VCP+EF", "무어/NP/*+이/VCP/*+ㄴ가/EF/*"),
            component_entry("어떤", "VA"),
            component_entry("어떤가", "MM+EC"),
            component_entry("가", "EC"),
            component_entry("지", "NNB"),
            component_entry("빼", "VV"),
            component_entry("놓", "VX"),
            component_entry("을", "ETM"),
            component_entry("볼", "VX+ETM"),
            component_entry("비춰볼", "VV+EC+VX+ETM"),
            component_entry("건", "NNB"),
            component_entry("건", "VV+ETM"),
            component_entry("스님", "NNG"),
            component_entry("사람", "NNG"),
            component_entry("기", "ETN"),
            component_entry("이", "JKS"),
            component_entry("을", "JKO"),
            component_entry("가", "JKS"),
            component_entry("를", "JKO"),
        ];
        let bytes = encode_component_resource(COMPONENT_RESOURCE_SOURCE_DIGEST, &entries)
            .expect("test component resource must encode");
        Arc::new(
            decode_component_resource("test", bytes, &COMPONENT_RESOURCE_SOURCE_DIGEST)
                .expect("test component resource must decode"),
        )
    }))
}

fn component_entry(surface: &str, pos: &str) -> MecabSourceMorphologyEntry {
    component_expression_entry(surface, pos, "*")
}

fn component_expression_entry(
    surface: &str,
    pos: &str,
    expression: &str,
) -> MecabSourceMorphologyEntry {
    MecabSourceMorphologyEntry {
        surface: surface.to_owned(),
        pos: pos.to_owned(),
        left_id: 1,
        right_id: 1,
        word_cost: -5_000,
        analysis_type: "*".to_owned(),
        start_pos: "*".to_owned(),
        end_pos: "*".to_owned(),
        expression: expression.to_owned(),
    }
}

#[test]
fn compound_final_nominalization_keeps_the_source_span_alongside_the_stem() {
    let compound = |surface, expression| MecabSourceMorphologyEntry {
        analysis_type: "Compound".to_owned(),
        ..component_expression_entry(surface, "NNG", expression)
    };
    let connective = |surface, expression| MecabSourceMorphologyEntry {
        analysis_type: "Inflect".to_owned(),
        start_pos: "VV".to_owned(),
        end_pos: "EC".to_owned(),
        ..component_expression_entry(surface, "VV+EC", expression)
    };
    let resource = component_resource_from_entries([
        compound("즐겨찾기", "즐겨/NNG/*+찾기/NNG/*"),
        compound("가려막기", "가려/NNG/*+막기/NNG/*"),
        compound("해바라기", "해/NNG/*+바라기/NNG/*"),
        compound("보물찾기", "보물/NNG/*+찾기/NNG/*"),
        MecabSourceMorphologyEntry {
            pos: "NNP".to_owned(),
            ..compound("옮겨찾기", "옮겨/NNG/*+찾기/NNG/*")
        },
        connective("옮겨", "옮기/VV/*+어/EC/*"),
        component_expression_entry("보물", "VV+EF", "보/VV/*+물/EF/*"),
        component_expression_entry("보물", "VA+EC", "보/VA/*+물/EC/*"),
        component_entry("보물", "NNG"),
        component_entry("찾기", "NNG"),
        component_entry("즐겨", "NNG"),
        component_entry("가려", "NNG"),
        component_entry("막기", "NNG"),
        connective("즐겨", "즐기/VV/*+어/EC/*"),
        connective("가려", "가리/VV/*+어/EC/*"),
        connective("해", "하/VV/*+아/EC/*"),
        component_entry("찾", "VV"),
        component_entry("막", "VV"),
        component_entry("바라", "VV"),
        component_entry("기", "ETN"),
        component_entry("를", "JKO"),
    ]);
    let mut lexicons = Lexicons::embedded().unwrap();
    let data = LexiconData {
        predicates: ["찾다", "막다", "바라다"]
            .into_iter()
            .map(|lemma| PredicateRecord {
                lemma: lemma.to_owned(),
                pos: DataFinePos::Vv,
                alternation: DataAlternation::Regular,
                flags: Default::default(),
                overrides: Vec::new(),
                derivations: Vec::new(),
            })
            .collect(),
        ..LexiconData::default()
    };
    lexicons
        .load_full_pos(&encode_pos_lexicon(&collect_pos_entries(&data)).unwrap())
        .unwrap();
    let lexicons = Arc::new(lexicons);
    for (query, prefix, tail, supported) in [
        ("찾다", "즐겨", "찾기", true),
        ("v:찾다", "즐겨", "찾기", true),
        ("v:막다", "가려", "막기를", true),
        ("v:바라다", "해", "바라기", false),
        ("v:찾다", "보물", "찾기", false),
        ("v:찾다", "옮겨", "찾기", false),
    ] {
        let matcher = compile_with_lexicons_and_resource(
            query,
            CompileOptions {
                normalization: NormalizationMode::Canonical,
                ..Default::default()
            },
            lexicons.clone(),
            resource.clone(),
        );
        for (start, end) in [
            (prefix.to_owned(), tail.to_owned()),
            (prefix.nfd().collect(), tail.nfd().collect()),
        ] {
            let text = format!("{start}{end}");
            let hits = matcher.find_all_with_meta(text.as_bytes());
            let spans = hits.iter().map(|hit| hit.span.clone()).collect::<Vec<_>>();
            assert_eq!(
                spans,
                supported
                    .then_some(start.len()..text.len())
                    .into_iter()
                    .collect::<Vec<_>>(),
                "{query} {text}"
            );
        }
    }
}

#[test]
fn adverb_topic_canonical_candidates_keep_the_whole_syllable() {
    let matcher = compile_embedded_with_resource(
        "adv:때로",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        },
        component_resource_from_entries([
            component_entry("때로", "MAG"),
            component_entry("때론", "MAG+JX"),
        ]),
    );
    for (surface, expected) in [("때론", true), ("때롬", false)] {
        let decomposed: String = surface.nfd().collect();
        let diagnostics = kfind_matcher::SearchDiagnostics::default();
        let matched = matcher.find_span_at_with_diagnostics(decomposed.as_bytes(), 0, &diagnostics);
        assert_eq!(matched, expected.then_some(0..decomposed.len()));
        assert!(
            !diagnostics.structural_verification_incomplete(),
            "{surface}"
        );
    }
}

#[test]
fn nominal_particle_canonical_candidates_keep_the_whole_syllable() {
    let matcher = compile_embedded_with_resource(
        "n:가",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        },
        component_resource_from_entries([
            component_entry("가", "NNG"),
            component_entry("보증기간", "NNG"),
            component_entry("는", "JX"),
        ]),
    );
    for (surface, expected) in [("가는", true), ("보증기간이", false)] {
        let decomposed: String = surface.nfd().collect();
        let diagnostics = kfind_matcher::SearchDiagnostics::default();
        let matched = matcher.find_span_at_with_diagnostics(decomposed.as_bytes(), 0, &diagnostics);
        assert_eq!(
            matched,
            expected.then_some(0..decomposed.len()),
            "{surface}"
        );
        assert!(
            !diagnostics.structural_verification_incomplete(),
            "{surface}"
        );
    }
}

#[test]
fn dictionary_pos_excludes_invalid_expansion_and_preserves_query_composition() {
    let text = "자신의 문서와 완료 표식";
    for boundary in [
        BoundaryPolicy::Smart,
        BoundaryPolicy::Token,
        BoundaryPolicy::Any,
    ] {
        let options = CompileOptions {
            boundary,
            ..CompileOptions::default()
        };
        let wrong_pos = compile("pro:자신", options.clone());
        assert!(wrong_pos.find_span_at(text.as_bytes(), 0).is_none());

        let phrase = compile("pro:자신 lit:완료", options.clone());
        assert!(phrase.find_span_at(text.as_bytes(), 0).is_none());

        let alternative = compile("pro:자신 | lit:완료", options.clone());
        let span = alternative
            .find_span_at(text.as_bytes(), 0)
            .expect("the literal alternative must remain searchable");
        assert_eq!(&text[span], "완료");

        let surface = compile(
            "pro:자신",
            CompileOptions {
                expand: ExpandMode::Literal,
                ..options
            },
        );
        assert!(surface.find_span_at("자신".as_bytes(), 0).is_some());
    }
}

#[test]
fn predicate_canonical_candidates_keep_the_whole_syllable() {
    let matcher = compile_with_full_pos(
        "오다",
        CompileOptions {
            global_pos: Some(CoarsePos::Verb),
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        },
    );
    for (surface, expected) in [
        ("왔는가", true),
        ("왔는가를", true),
        ("와서", true),
        ("왓슨", false),
    ] {
        let decomposed: String = surface.nfd().collect();
        let diagnostics = kfind_matcher::SearchDiagnostics::default();
        let matched = matcher.find_span_at_with_diagnostics(decomposed.as_bytes(), 0, &diagnostics);
        assert_eq!(
            matched,
            expected.then_some(0..decomposed.len()),
            "{surface}"
        );
        assert!(
            !diagnostics.structural_verification_incomplete(),
            "{surface}"
        );
    }
}

#[test]
fn canonical_exact_programs_do_not_end_before_a_hangul_coda() {
    for (query, pos, text, expected) in [
        ("이", CoarsePos::Determiner, "이 설명을 읽었다.", "이"),
        ("저", CoarsePos::Determiner, "저 아이가 젖었다.", "저"),
        ("나", CoarsePos::Pronoun, "나는 잘 냈다.", "나는"),
    ] {
        let matcher = compile_embedded_with_resource(
            query,
            CompileOptions {
                global_pos: Some(pos),
                normalization: NormalizationMode::Canonical,
                boundary: BoundaryPolicy::Any,
                ..CompileOptions::default()
            },
            component_resource(),
        );
        let decomposed: String = text.nfd().collect();
        for input in [text, decomposed.as_str()] {
            let surfaces: Vec<String> = matcher
                .find_all_with_meta(input.as_bytes())
                .iter()
                .map(|matched| input[matched.span.clone()].nfc().collect())
                .collect();
            assert_eq!(surfaces, [expected], "{query} {input}");
        }
    }
}

#[test]
fn canonical_attached_auxiliary_uses_original_span() {
    let resource = component_resource_from_entries([
        component_expression_entry("서", "VV+EC", "서/VV/*+어/EC/*"),
        component_entry("있", "VX"),
        component_entry("있었", "VX+EP"),
        component_entry("었", "EP"),
        component_entry("다", "EF"),
        component_expression_entry("열어", "VV+EC", "열/VV/*+어/EC/*"),
        component_expression_entry("뒀", "VX+EP", "두/VX/*+었/EP/*"),
    ]);

    for (query, haystack, expected) in [
        ("서다", "문 앞에 서있었다.", "서있었다"),
        ("서다", "문 앞에 서 있었다.", "서"),
        ("열다", "그는 창문을 열어뒀다.", "열어뒀다"),
    ] {
        let matcher = compile_with_full_pos_and_resource(
            query,
            CompileOptions {
                global_pos: Some(CoarsePos::Verb),
                normalization: NormalizationMode::Canonical,
                ..CompileOptions::default()
            },
            Arc::clone(&resource),
        );
        let nfd_haystack: String = haystack.nfd().collect();
        let nfd_expected: String = expected.nfd().collect();
        for (text, target) in [(haystack, expected), (&nfd_haystack, &nfd_expected)] {
            let start = text.find(target).expect("fixture has the expected surface");
            assert_eq!(
                matcher.find_span_at(text.as_bytes(), 0),
                Some(start..start + target.len()),
                "{text}"
            );
        }
    }
}

#[test]
fn numeric_distributive_accepts_a_decomposed_unit_and_suffix() {
    let matcher = compile_embedded_with_resource(
        "n:개",
        CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        },
        component_resource_from_entries([component_entry("개", "NNBC")]),
    );
    let text: String = "1개씩".nfd().collect();
    let unit: String = "개".nfd().collect();
    let diagnostics = kfind_matcher::SearchDiagnostics::default();
    assert_eq!(
        matcher.find_span_at_with_diagnostics(text.as_bytes(), 0, &diagnostics),
        Some(1..1 + unit.len())
    );
    assert!(!diagnostics.structural_verification_incomplete());
}

#[test]
fn structural_diagnostics_are_scoped_and_preserve_matches() {
    use kfind_matcher::SearchDiagnostics;
    for query in ["n:명사", "n:명사 n:사용자"] {
        let matcher = compile(query, CompileOptions::default());
        let text = format!("{} 복합명사 사용자", "가".repeat(70));
        let diagnostics = SearchDiagnostics::default();
        let matches = matcher
            .find_all_with_meta_limit_and_diagnostics(text.as_bytes(), 10, &diagnostics)
            .unwrap();
        assert_eq!(matches, matcher.find_all_with_meta(text.as_bytes()));
        assert!(diagnostics.structural_verification_incomplete(), "{query}");
        let clean = SearchDiagnostics::default();
        let result = matcher.find_span_at_with_diagnostics("복합명사 사용자".as_bytes(), 0, &clean);
        assert!(result.is_some(), "{query}");
        assert!(!clean.structural_verification_incomplete());
        assert!(diagnostics.structural_verification_incomplete());
    }
    for boundary in [BoundaryPolicy::Any, BoundaryPolicy::Token] {
        let matcher = compile(
            "n:명사",
            CompileOptions {
                boundary,
                ..Default::default()
            },
        );
        let diagnostics = SearchDiagnostics::default();
        assert!(
            matcher
                .find_span_at_with_diagnostics("명사".as_bytes(), 0, &diagnostics)
                .is_some()
        );
        assert!(!diagnostics.structural_verification_incomplete());
    }
}
