use crate::expert::{EngineExt, Lexicons};
use crate::{
    BoundaryPolicy, CandidateExpr, CompileOptions, Engine, ExpandMode, InputScope,
    SearchDiagnostics, SearchMode, SearchQueryOptions, SourceOptions,
};
use kfind_data::{
    DataFinePos, LexiconData, NominalRecord, collect_pos_entries, encode_pos_lexicon,
    parse_user_lexicon_toml,
};

use super::component_resource;

#[test]
fn mixed_prefix_filter_preserves_spellings_and_chunk_boundaries() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let raw = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..Default::default()
    };
    for (query, forms) in [
        ("v:걷다", ["걸었다", "걸었다", "걸었다", "걸었다"]),
        ("v:읽다", ["읽었다", "읽었다", "읽었다", "읽었다"]),
    ] {
        let matcher = engine.compile(query, Default::default()).unwrap();
        for form in forms {
            for width in [0, 35, 36, 37, 127, 128, 129, 255, 256, 257, 8192] {
                let prefix = format!("{}{} ", "길을".repeat(width / 12), "x".repeat(width % 12));
                let text = format!("{prefix}{form}\r\n");
                let result = matcher.search(&text, raw);
                assert_eq!(result.matches.len(), 1, "{query} {form} {width}");
                let hit = &result.matches[0];
                assert_eq!(
                    hit.routed.matched.span,
                    prefix.len()..prefix.len() + form.len()
                );
                if width <= 37 {
                    for cut in text.char_indices().map(|(i, _)| i).chain([text.len()]) {
                        let mut session = matcher.session(raw, 1024 * 1024);
                        let mut found = Vec::new();
                        for (chunk, eof) in [(&text[..cut], false), (&text[cut..], true)] {
                            session
                                .push(chunk, eof, |offset, _, m| {
                                    assert_eq!(offset, 0);
                                    found.push(m);
                                    true
                                })
                                .unwrap();
                        }
                        assert_eq!(found, result.matches);
                        assert_eq!(session.progress(), result.progress);
                    }
                }
            }
        }
        for text in ["", "길을", "거 ᆯ었다", "ᄀᆯ", "🙂e\u{301}\u{300}ᄀ"] {
            assert!(
                matcher.search(text, raw).matches.is_empty(),
                "{query} {text}"
            );
        }
    }
}

#[test]
fn mixed_blocks_preserve_offsets_across_overlap_and_long_anchors() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let raw = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..Default::default()
    };
    for repeats in [1, 12] {
        let lemma = "사용자".repeat(repeats);
        let form = "사용자".repeat(repeats);
        let matcher = engine
            .compile(&format!("n:{lemma}"), Default::default())
            .unwrap();
        for n in [0, 1, 10, 11, 16, 1024] {
            let prefix = format!("{} ", "길을".repeat(n));
            let text = format!("{prefix}{form} {form}");
            let result = matcher.search(&text, raw);
            let starts = [prefix.len(), prefix.len() + form.len() + 1];
            assert_eq!(
                result
                    .matches
                    .iter()
                    .map(|m| m.routed.matched.span.clone())
                    .collect::<Vec<_>>(),
                starts.map(|at| at..at + form.len()),
                "{repeats} {n}"
            );
        }
    }
}

#[test]
fn canonical_mixed_anchors_retain_cores_and_ending_paths() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let raw = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..Default::default()
    };
    for (query, text, core) in [
        ("v:걷다", "걸었다", "걸"),
        ("v:걷다", "걸었다", "걸"),
        ("v:걷다", "걸었다", "걸"),
        ("v:잘리다", "잘리고", "잘리"),
        ("n:사용자", "사용자들에게", "사용자"),
    ] {
        let matcher = engine.compile(query, Default::default()).unwrap();
        assert!(matcher.candidate_plan(raw).accepts(text.as_bytes()));
        let result = matcher.search(text, raw);
        assert_eq!(result.matches.len(), 1, "{text}");
        let atom = &result.matches[0].routed.matched.atoms[0];
        assert_eq!(atom.token, 0..text.len());
        assert_eq!(atom.core, 0..core.len());
        if query == "v:걷다" {
            assert!(
                atom.origins
                    .iter()
                    .any(|o| o.rule_path.iter().any(|r| r.as_str() == "ending.past"))
            );
        }
    }
    let literal = engine
        .compile(
            "걸었다",
            SearchQueryOptions {
                mode: SearchMode::Literal,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(literal.search("걸었다", raw).matches.is_empty());
}

#[test]
fn embedded_auto_predicates_retain_token_ranges_and_retrieval_anchors() {
    let engine = Engine::new().unwrap();
    let exact = SearchQueryOptions {
        mode: SearchMode::Exact,
        ..Default::default()
    };
    let raw = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..Default::default()
    };
    for (lemma, form, contrast) in [
        ("없다", "없는", "없은"),
        ("뽑다", "뽑아서", "뽑히다"),
        ("쏟다", "쏟았다", "쏟었다"),
        ("쏟다", "쏟아지다", "쏟다발"),
        ("씹다", "씹으면", "씹히다"),
        ("씻다", "씻고", "씻기다"),
    ] {
        let text = format!("{lemma} {form} {contrast}");
        let matcher = engine.compile(lemma, exact).unwrap();
        let result = matcher.search(&text, raw);
        let spans: Vec<_> = result
            .matches
            .iter()
            .map(|hit| hit.routed.matched.span.clone())
            .collect();
        assert_eq!(
            spans,
            [
                0..lemma.len(),
                lemma.len() + 1..lemma.len() + 1 + form.len()
            ],
            "{lemma}"
        );
        assert!(matcher.candidate_plan(raw).accepts(form.as_bytes()));
    }
    let matcher = engine.compile("(없다|좋다) lit:과일", exact).unwrap();
    for text in ["없는 과일", "없는 과일", "좋은 과일"] {
        assert_eq!(matcher.search(text, raw).matches.len(), 1);
        assert!(matcher.candidate_plan(raw).accepts(text.as_bytes()));
    }
}

#[cfg(feature = "robust")]
#[test]
fn raw_fuzzy_keeps_only_required_standard_atoms() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let raw = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..Default::default()
    };
    let options = SearchQueryOptions {
        mode: SearchMode::Exact,
        fuzzy: true,
        ..Default::default()
    };
    for (query, text, required) in [
        ("lit:TAG n:안내소", "TAG 아낸소에서 기다렸다.", true),
        (
            "lit:TAG lit:TAG n:안내소",
            "TAG TAG 아낸소에서 기다렸다.",
            true,
        ),
        (
            "(lit:TAG|lit:REF) n:안내소",
            "REF 아낸소에서 기다렸다.",
            true,
        ),
        ("(lit:TAG n:안내소|n:안내소)", "아낸소에서 기다렸다.", false),
    ] {
        let matcher = engine.compile(query, options).unwrap();
        let result = matcher.search(text, raw);
        assert!(result.matches.iter().any(|hit| hit.recovered), "{query}");
        let plan = matcher.candidate_plan(raw);
        assert!(plan.accepts(text.as_bytes()));
        assert_eq!(plan.accepts("아낸소에서 기다렸다.".as_bytes()), !required);
        let projected = SourceOptions {
            scope: InputScope::Text,
            ..raw
        };
        assert_eq!(
            matcher.candidate_plan(projected).nodes(),
            &[CandidateExpr::All]
        );
    }
}

#[test]
fn public_candidate_plan_preserves_physical_and_projected_matches() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let raw = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..SourceOptions::default()
    };
    let exact = SearchQueryOptions {
        mode: SearchMode::Exact,
        ..SearchQueryOptions::default()
    };
    let query = "(n:권한 | n:사용자) v:검증하다";
    let matcher = engine.compile(query, exact).unwrap();
    let physical = matcher.candidate_plan(raw);
    assert!(!physical.accepts("사용자가 걸었다.".as_bytes()));
    for source in ["권한을 검증했다.", "권한을 검증했다.", "사용자를 검증했다."]
    {
        assert_eq!(matcher.search(source, raw).matches.len(), 1, "{source}");
        assert!(physical.accepts(source.as_bytes()), "{source}");
    }

    let source = "권한을 검**증**했다.";
    let encoded = "권한을 &#44160;&#51613;했다.";
    assert!(!physical.accepts(encoded.as_bytes()));
    let text = SourceOptions {
        scope: InputScope::Text,
        ..raw
    };
    assert_eq!(matcher.search(encoded, text).matches.len(), 1);
    assert!(matcher.candidate_plan(text).accepts(encoded.as_bytes()));
    assert!(!physical.accepts(source.as_bytes()));
    for scope in [InputScope::Auto, InputScope::Text, InputScope::Comments] {
        let options = SourceOptions {
            scope,
            extension: "rs",
            ..raw
        };
        let input = if scope == InputScope::Comments {
            "// 권한을 검**증**했다."
        } else {
            source
        };
        assert_eq!(matcher.search(input, options).matches.len(), 1, "{scope:?}");
        assert_eq!(
            matcher.candidate_plan(options).nodes(),
            &[CandidateExpr::All]
        );
    }

    let literal = engine
        .compile(
            "검**증**",
            SearchQueryOptions {
                mode: SearchMode::Literal,
                ..SearchQueryOptions::default()
            },
        )
        .unwrap();
    for scope in [
        InputScope::Auto,
        InputScope::Text,
        InputScope::Comments,
        InputScope::Raw,
    ] {
        let options = SourceOptions {
            scope,
            extension: "rs",
            ..raw
        };
        let plan = literal.candidate_plan(options);
        let input = "// 권한을 검**증**했다.";
        assert_eq!(literal.search(input, options).matches.len(), 1, "{scope:?}");
        assert!(plan.accepts(input.as_bytes()));
        assert!(!plan.accepts("검증을 마쳤다.".as_bytes()));
    }
}

#[cfg(feature = "robust")]
#[test]
fn public_fuzzy_plan_includes_recovery_without_a_standard_anchor() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let query = "n:안내소";
    let exact = SearchQueryOptions {
        mode: SearchMode::Exact,
        ..SearchQueryOptions::default()
    };
    let raw = SourceOptions {
        scope: InputScope::Raw,
        ..SourceOptions::default()
    };
    let source = "아낸소에서 기다렸다.";
    assert!(
        !engine
            .compile(query, exact)
            .unwrap()
            .candidate_plan(raw)
            .accepts(source.as_bytes())
    );
    let fuzzy = engine
        .compile(
            query,
            SearchQueryOptions {
                fuzzy: true,
                ..exact
            },
        )
        .unwrap();
    let result = fuzzy.search(source, raw);
    assert!(result.matches.iter().any(|hit| hit.recovered));
    assert_eq!(fuzzy.candidate_plan(raw).nodes(), &[CandidateExpr::All]);
}

#[cfg(all(feature = "robust", feature = "contextual-evidence"))]
#[test]
fn raw_precise_search_uses_standard_anchors_for_single_and_grouped_queries() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let raw = SourceOptions {
        scope: InputScope::Raw,
        details: true,
        ..SourceOptions::default()
    };
    let exact = SearchQueryOptions {
        mode: SearchMode::Exact,
        ..SearchQueryOptions::default()
    };
    for query in ["v:검증하다", "(n:권한 | n:사용자) v:검증하다"] {
        let standard = engine.compile(query, exact).unwrap();
        let precise = engine
            .compile(
                query,
                SearchQueryOptions {
                    precise: true,
                    ..exact
                },
            )
            .unwrap();
        let plan = precise.candidate_plan(raw);
        assert_eq!(plan.nodes(), standard.candidate_plan(raw).nodes());
        assert!(!plan.accepts("사용자가 걸었다.".as_bytes()));
        for source in ["권한을 검증했다.", "권한을 검증했다.", "사용자를 검증했다."]
        {
            assert!(plan.accepts(source.as_bytes()));
            let found = precise.search(source, raw);
            assert_eq!(found.matches.len(), 1);
            assert!(found.progress.precision_profile.is_some());
        }
        let text = SourceOptions {
            scope: InputScope::Text,
            ..raw
        };
        let projected = "권한을 검**증**했다.";
        assert!(!plan.accepts(projected.as_bytes()));
        let found = precise.search(projected, text);
        assert_eq!(found.matches.len(), 1);
        assert_eq!(precise.candidate_plan(text).nodes(), &[CandidateExpr::All]);
    }
}

#[test]
fn grouped_conditions_share_prefixes_and_keep_alternative_paths() {
    let matcher = Engine::new()
        .unwrap()
        .compile_morphology(
            "(A | B) (C | (D E)) | F",
            &CompileOptions {
                expand: ExpandMode::Literal,
                boundary: BoundaryPolicy::Any,
                ..CompileOptions::default()
            },
        )
        .unwrap();
    let plan = matcher.candidate_plan();
    assert_eq!(
        plan.nodes()
            .iter()
            .filter(|node| matches!(node, CandidateExpr::Contains(_)))
            .count(),
        6
    );
    let mut doc = Vec::new();
    for bits in 0..64 {
        doc.clear();
        for (index, character) in b"ABCDEF".iter().enumerate() {
            if bits & (1 << index) != 0 {
                doc.extend([*character, b' ']);
            }
        }
        let contains = |byte| doc.contains(&byte);
        let expected = ((contains(b'A') || contains(b'B'))
            && (contains(b'C') || (contains(b'D') && contains(b'E'))))
            || contains(b'F');
        assert_eq!(plan.accepts(&doc), expected, "{doc:?}");

        let diagnostics = SearchDiagnostics::default();
        let direct = matcher.find_all_with_routes_with_diagnostics(&doc, &diagnostics);
        let filtered = if plan.accepts(&doc) {
            matcher.find_all_with_routes(&doc)
        } else {
            Vec::new()
        };
        assert_eq!(filtered, direct, "{doc:?}");
    }
}

#[test]
fn active_fused_copula_does_not_require_a_fixed_anchor() {
    let engine = Engine::with_component_resource(component_resource()).unwrap();
    let options = CompileOptions {
        boundary: BoundaryPolicy::Any,
        ..CompileOptions::default()
    };
    let standalone = engine.compile_morphology("이다", &options).unwrap();
    let input = "의사야.".as_bytes();
    assert!(
        standalone
            .find_all_with_routes(input)
            .iter()
            .any(|hit| { &input[hit.matched.span.clone()] == "의사야".as_bytes() })
    );
    assert_eq!(standalone.candidate_plan().nodes(), &[CandidateExpr::All]);

    let phrase = engine.compile_morphology("n:사과 이다", &options).unwrap();
    let plan = phrase.candidate_plan();
    assert!(plan.accepts("사과".as_bytes()));
    assert!(!plan.accepts(input));
}

#[test]
fn optional_component_anchors_follow_the_installed_resource() {
    let options = CompileOptions {
        boundary: BoundaryPolicy::Any,
        ..CompileOptions::default()
    };
    let query = "pro:저";
    let input = "전 약간 비린 느낌이었어요.".as_bytes();
    let bare = Engine::new()
        .unwrap()
        .compile_morphology(query, &options)
        .unwrap();
    let component = Engine::with_component_resource(component_resource())
        .unwrap()
        .compile_morphology(query, &options)
        .unwrap();
    assert!(!bare.candidate_plan().accepts(input));
    assert!(!component.find_all_with_routes(input).is_empty());
    assert!(component.candidate_plan().accepts(input));
}

#[test]
fn full_pos_and_user_lexicon_share_the_string_candidate_contract() {
    let full_pos = encode_pos_lexicon(&collect_pos_entries(&LexiconData {
        nominals: vec![NominalRecord {
            lemma: "기록모음집".to_owned(),
            pos: DataFinePos::Nng,
            flags: Default::default(),
            overrides: Vec::new(),
        }],
        ..LexiconData::default()
    }))
    .unwrap();
    let mut lexicons = Lexicons::embedded_with(Some(&full_pos), None).unwrap();
    let user = parse_user_lexicon_toml(
        "candidate test",
        "[[predicate]]\nlemma = '꿈묻다'\npos = 'verb'\nalternation = 'DToL'\n",
        lexicons.rules(),
    )
    .unwrap();
    lexicons.merge_user(&user);
    let engine = <Engine as EngineExt>::from_lexicons(lexicons);
    let options = CompileOptions {
        boundary: BoundaryPolicy::Any,
        ..CompileOptions::default()
    };
    let matcher = engine
        .compile_morphology("기록모음집 v:꿈묻다", &options)
        .unwrap();
    let text = "기록모음집에 꿈물었다.";
    let matches = matcher.find_all_with_routes(text.as_bytes());
    assert_eq!(matches.len(), 1);
    assert_eq!(
        &text[matches[0].matched.span.clone()],
        "기록모음집에 꿈물었다"
    );
    assert!(matcher.candidate_plan().accepts(text.as_bytes()));
}
