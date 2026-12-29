use std::collections::BTreeSet;

use super::*;
use crate::{PredicateFlags, PredicatePos};

#[test]
fn embedded_forms_match_the_full_generated_dictionary() {
    let parse = |text| {
        kfind_data::parse_predicates_tsv("enriched", text)
            .unwrap()
            .0
    };
    let all = parse(include_str!("../../../../data/enriched/predicates.tsv"));
    let mut adjectives = BTreeSet::new();
    let mut stems = BTreeSet::new();
    for record in &all {
        let base = record.lemma.strip_suffix('다').unwrap();
        if record.pos == kfind_data::DataFinePos::Va
            && record.overrides.iter().any(|form| {
                form.rule_id == kfind_data::DICTIONARY_CONJUGATION_RULE_ID
                    && form.surface.strip_suffix('는') == Some(base)
            })
        {
            adjectives.insert(record.lemma.as_str());
            let entry = PredicateEntry::from_lexicon_record(record).unwrap();
            let branches = generate_predicate_branches(&entry).unwrap();
            let form = branches
                .iter()
                .find(|branch| {
                    branch.anchor.strip_suffix('는') == Some(base)
                        && branch
                            .rule_path
                            .iter()
                            .any(|rule| rule.as_str() == kfind_data::DICTIONARY_CONJUGATION_RULE_ID)
                })
                .expect("dictionary adnominal");
            assert_eq!(form.core_len, base.len(), "{}", record.lemma);
        }
        if record.pos == kfind_data::DataFinePos::Vv && base.chars().count() == 1 {
            for form in &record.derivations {
                if form.rule_id == kfind_data::DICTIONARY_VOICE_DERIVATION_RULE_ID
                    && let Some(target) = form.target_lemma.strip_suffix('다')
                    && target.starts_with(base)
                {
                    stems.insert(target);
                }
            }
        }
    }
    assert_eq!(
        PRESENT_ADNOMINALS,
        adjectives.into_iter().collect::<Vec<_>>()
    );
    assert_eq!(VOICE_STEMS, stems.into_iter().collect::<Vec<_>>());
    let mut remaining = all;
    remaining.retain(|record| {
        if record.alternation != kfind_data::DataAlternation::SurfaceOnly {
            return true;
        }
        let entry = PredicateEntry::from_lexicon_record(record).unwrap();
        assert!(vowel_connectives(&entry).is_none_or(|forms| forms.is_empty()));
        false
    });
    assert_eq!(
        remaining,
        parse(include_str!(concat!(env!("OUT_DIR"), "/lexical.tsv")))
    );
}

fn entry(lemma: &str, pos: PredicatePos, alternation: LexicalAlternation) -> PredicateEntry {
    PredicateEntry {
        lemma: lemma.into(),
        pos,
        alternation,
        flags: PredicateFlags::NONE,
        overrides: Box::new([]),
        derivations: Box::new([]),
    }
}

fn surfaces(entry: &PredicateEntry) -> BTreeSet<String> {
    generate_predicate_branches(entry)
        .expect("valid fixture")
        .iter()
        .flat_map(test_surfaces)
        .collect()
}

#[test]
fn action_ja_keeps_connective_and_propositive_paths_separate() {
    for (lemma, form) in [("가다", "가자"), ("먹다", "먹자")] {
        let verb = entry(lemma, PredicatePos::Verb, LexicalAlternation::Regular);
        let branches = generate_predicate_branches(&verb).unwrap();
        for id in ["ending.connective-ja", "ending.propositive-ja"] {
            assert!(
                branches.iter().any(|branch| branch.anchor.as_ref() == form
                    && branch.rule_path.iter().any(|rule| rule.as_str() == id)),
                "{form} {id}"
            );
        }
        let quoted = format!("{form}고");
        assert!(!branches.iter().any(|branch| {
            branch.anchor.as_ref() == quoted
                && branch
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "ending.connective-ja")
        }));
    }
    let adjective = entry("좁다", PredicatePos::Adjective, LexicalAlternation::Regular);
    assert!(!surfaces(&adjective).contains("좁자"));
}

#[test]
fn surface_only_does_not_supply_productive_fallback_stems() {
    for (lemma, target) in [("벌다", "벌리다"), ("들어맞다", "들어맞히다")] {
        let surface = entry(lemma, PredicatePos::Verb, LexicalAlternation::SurfaceOnly);
        assert!(surfaces(&surface).contains(lemma));
        assert!(
            generate_predicate_fallback_stems(&surface)
                .unwrap()
                .is_empty()
        );
        for productive in [lemma, target] {
            let regular = entry(productive, PredicatePos::Verb, LexicalAlternation::Regular);
            let stem = productive.strip_suffix('다').unwrap();
            assert!(
                generate_predicate_fallback_stems(&regular)
                    .unwrap()
                    .iter()
                    .any(|(form, _)| form.anchor.as_ref() == stem)
            );
        }
    }
}

#[test]
fn surface_only_keeps_lemma_terminal_without_generating_other_endings() {
    for (lemma, pos, extra) in [
        ("듣다", PredicatePos::Verb, "듣건대"),
        ("보다", PredicatePos::Verb, "보건대"),
        ("같다", PredicatePos::Adjective, "같다고"),
        ("있다", PredicatePos::Verb, "있다고"),
    ] {
        let stored = entry(lemma, pos, LexicalAlternation::SurfaceOnly);
        let branches = generate_predicate_branches(&stored).unwrap();
        assert_eq!(branches.len(), 1, "{lemma}");
        assert_eq!(branches[0].anchor.as_ref(), lemma);
        assert_eq!(branches[0].continuation, ContinuationState::Terminal);
        let alternation = if lemma == "듣다" {
            LexicalAlternation::DToL
        } else {
            LexicalAlternation::Regular
        };
        assert!(
            surfaces(&entry(lemma, pos, alternation)).contains(extra),
            "{extra}"
        );
    }
}

#[test]
fn attested_we_contractions_keep_both_stems() {
    for (stem, past) in [("꿰", "뀄다"), ("내리꿰", "내리뀄다")] {
        let forms = surfaces(&entry(
            &format!("{stem}다"),
            PredicatePos::Verb,
            LexicalAlternation::Regular,
        ));
        for suffix in ["어", "", "었다"] {
            let expected = format!("{stem}{suffix}");
            assert!(forms.contains(&expected), "{expected}");
        }
        assert!(forms.contains(past));
    }
    // 방언 동사에 표준어 준말을 일괄 적용하지 않는다.
    let other = surfaces(&entry(
        "쉐다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert!(other.contains("쉐어"));
    assert!(!other.contains("쉐"));
}

#[test]
fn honorific_suffixes_preserve_their_paths_after_rieul_drop() {
    for (lemma, base, pos, eu) in [
        ("살다", "사", PredicatePos::Verb, "먹으"),
        ("만들다", "만드", PredicatePos::Verb, "읽으"),
        ("길다", "기", PredicatePos::Adjective, "좋으"),
    ] {
        let branches =
            generate_predicate_branches(&entry(lemma, pos, LexicalAlternation::Regular)).unwrap();
        for ending in ["시다", "시고", "시면", "시면서", "신", "실"] {
            let verified = verify_predicate_continuation(ContinuationState::Eu, pos, eu, ending)
                .expect("complete honorific");
            assert_eq!(verified.consumed_bytes, ending.len());
            let expected = format!("{base}{ending}");
            assert!(
                branches
                    .iter()
                    .any(|branch| branch.anchor.as_ref() == expected
                        && branch.core_len == base.len()
                        && branch.rule_path == verified.rule_path),
                "{expected} {verified:?}"
            );
        }
    }
}

#[test]
fn contracted_eoji_stems_keep_productive_endings() {
    for (lemma, full, contracted) in [
        ("이루어지다", "이루어지고", "이뤄지고"),
        ("다루어지다", "다루어졌다", "다뤄졌다"),
    ] {
        let forms = surfaces(&entry(
            lemma,
            PredicatePos::Verb,
            LexicalAlternation::Regular,
        ));
        assert!(forms.contains(full));
        assert!(forms.contains(contracted));
    }
    let forms = surfaces(&entry(
        "굳어지다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert!(forms.contains("굳어지고"));
    assert!(!forms.contains("궈지고"));
}

fn test_surfaces(branch: &SurfaceBranchSpec) -> Vec<String> {
    match branch.continuation {
        ContinuationState::Terminal | ContinuationState::AOrEo => {
            vec![branch.anchor.to_string()]
        }
        ContinuationState::Past => {
            vec![branch.anchor.to_string(), format!("{}다", branch.anchor)]
        }
        ContinuationState::Future => {
            vec![branch.anchor.to_string(), format!("{}다", branch.anchor)]
        }
        ContinuationState::Declarative => {
            ["", "고", "는", "던", "면", "니", "며", "면서", "는데", "지"]
                .into_iter()
                .map(|suffix| format!("{}{suffix}", branch.anchor))
                .collect()
        }
        ContinuationState::Eu => vec![
            format!("{}면", branch.anchor),
            format!("{}며", branch.anchor),
            format!("{}니", branch.anchor),
            format!("{}니까", branch.anchor),
            format!("{}니까는", branch.anchor),
            format!("{}니깐", branch.anchor),
            format!("{}리라", branch.anchor),
            format!("{}리라고", branch.anchor),
            format!("{}셨다", branch.anchor),
            format!("{}시다", branch.anchor),
            format!("{}십니다", branch.anchor),
        ],
        ContinuationState::BieupFinal => ["니다", "니까", "디까", "디다"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
        ContinuationState::Prospective => ["리", "리라", "리라고", "리다", "리니"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
        ContinuationState::RieulFinal => ["세", "지", "는지", "걸"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
        ContinuationState::NieunEnding => ["데", "데요", "데도", "고", "걸", "바"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
        ContinuationState::CompletedNieunEnding => ["걸", "걸요", "바"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
        ContinuationState::ReportEnding => {
            let endings = if branch.pos.is_action()
                && branch
                    .anchor
                    .chars()
                    .next_back()
                    .is_some_and(crate::has_final)
            {
                &["대", "대요"][..]
            } else if branch.pos.is_action() {
                &["냬", "냬요", "느냬", "느냬요"][..]
            } else {
                &["냬", "냬요"][..]
            };
            endings
                .iter()
                .map(|suffix| format!("{}{suffix}", branch.anchor))
                .collect()
        }
        ContinuationState::Interrogative => ["", "고", "고요"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
        ContinuationState::CopulaRa => ["", "고", "는", "나", "네", "니", "니까", "면", "서", "지"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
        ContinuationState::StemEnding => ["거든", "거든요", "거들랑", "건", "냐", "냐고", "던데"]
            .into_iter()
            .map(|suffix| format!("{}{suffix}", branch.anchor))
            .collect(),
    }
}

#[test]
fn dictionary_origins_reuse_registry_names_without_changing_rule_identity() {
    use kfind_data::{DataAlternation, DataFinePos, PredicateRecord};
    let record = PredicateRecord {
        lemma: "밀다".into(),
        pos: DataFinePos::Vv,
        alternation: DataAlternation::SurfaceOnly,
        flags: BTreeSet::new(),
        overrides: vec![],
        derivations: vec![kfind_data::PredicateDerivation {
            rule_id: kfind_data::DICTIONARY_VOICE_DERIVATION_RULE_ID.into(),
            target_lemma: "밀리다".into(),
        }],
    };
    let predicate = PredicateEntry::from_lexicon_record(&record).unwrap();
    let rule = predicate.derivations[0].rule_id.clone();
    assert_eq!(rule, RuleId::from(record.derivations[0].rule_id.clone()));
    assert_eq!(rule.owned_capacity(), 0);
}

#[test]
fn dictionary_derivation_clones_share_generated_forms() {
    let derivation = PredicateDerivation::new(
        "밀리다",
        PredicatePos::Verb,
        RuleId::from("lexical.dictionary-voice"),
    );
    let cloned = derivation.clone();

    let branches = derivation.generated_branches().expect("valid derivation");
    let cloned_branches = cloned.generated_branches().expect("valid clone");
    assert!(std::ptr::eq(branches, cloned_branches));
    assert!(
        branches
            .iter()
            .any(|branch| branch.anchor.as_ref() == "밀려")
    );

    let fallback_stems = derivation
        .generated_fallback_stems()
        .expect("valid fallback stems");
    let cloned_fallback_stems = cloned
        .generated_fallback_stems()
        .expect("valid cloned fallback stems");
    assert!(std::ptr::eq(fallback_stems, cloned_fallback_stems));
}

fn assert_has_all(actual: &BTreeSet<String>, expected: &[&str]) {
    for expected in expected {
        assert!(
            actual.contains(*expected),
            "missing {expected} from {actual:?}"
        );
    }
}

#[test]
fn regular_stems_cover_consonant_and_vowel_endings() {
    let eat = surfaces(&entry(
        "먹다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&eat, &["먹어", "먹었다", "먹는", "먹은", "먹을"]);

    let go = surfaces(&entry(
        "가다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(
        &go,
        &[
            "가",
            "갔다",
            "가는",
            "간",
            "갈",
            "가시다",
            "가셨다",
            "가십니다",
        ],
    );

    let live = surfaces(&entry(
        "살다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&live, &["살며", "사시다", "사셨다", "사십니다", "사시면"]);

    let rare = surfaces(&entry(
        "드물다",
        PredicatePos::Adjective,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&rare, &["드물며"]);
}

#[test]
fn mieum_nominalizer_uses_stem_environment_and_lexical_alternation() {
    for (predicate, expected) in [
        (
            entry("먹다", PredicatePos::Verb, LexicalAlternation::Regular),
            "먹음",
        ),
        (
            entry("가다", PredicatePos::Verb, LexicalAlternation::Regular),
            "감",
        ),
        (
            entry("알다", PredicatePos::Verb, LexicalAlternation::Regular),
            "앎",
        ),
        (
            entry("걷다", PredicatePos::Verb, LexicalAlternation::DToL),
            "걸음",
        ),
        (
            entry("짓다", PredicatePos::Verb, LexicalAlternation::DropS),
            "지음",
        ),
        (
            entry("돕다", PredicatePos::Verb, LexicalAlternation::BToWa),
            "도움",
        ),
        (
            entry(
                "아름답다",
                PredicatePos::Adjective,
                LexicalAlternation::BToWo,
            ),
            "아름다움",
        ),
        (
            entry("파랗다", PredicatePos::Adjective, LexicalAlternation::DropH),
            "파람",
        ),
        (
            entry(
                "빠르다",
                PredicatePos::Adjective,
                LexicalAlternation::ReuDoubleL,
            ),
            "빠름",
        ),
        (
            entry("푸르다", PredicatePos::Adjective, LexicalAlternation::Reo),
            "푸름",
        ),
        (
            entry("하다", PredicatePos::Verb, LexicalAlternation::Ha),
            "함",
        ),
        (
            entry("푸다", PredicatePos::Verb, LexicalAlternation::UToEo),
            "품",
        ),
        (
            entry("이다", PredicatePos::Copula, LexicalAlternation::Copula),
            "임",
        ),
    ] {
        assert!(
            surfaces(&predicate).contains(expected),
            "missing {expected}"
        );
    }
}

#[test]
fn action_predicates_cover_intentive_connectives() {
    for (predicate, expected) in [
        (
            entry("꾀하다", PredicatePos::Verb, LexicalAlternation::Ha),
            "꾀하려고",
        ),
        (
            entry("먹다", PredicatePos::Verb, LexicalAlternation::Regular),
            "먹으려고",
        ),
        (
            entry("듣다", PredicatePos::Verb, LexicalAlternation::DToL),
            "들으려고",
        ),
        (
            entry("돕다", PredicatePos::Verb, LexicalAlternation::BToWa),
            "도우려고",
        ),
    ] {
        assert!(surfaces(&predicate).contains(expected));
    }

    let adjective = entry("좋다", PredicatePos::Adjective, LexicalAlternation::Regular);
    assert!(!surfaces(&adjective).contains("좋으려고"));
}

#[test]
fn action_predicates_cover_geora_and_o_final_neora_imperatives() {
    for (predicate, expected) in [
        (
            entry("가다", PredicatePos::Verb, LexicalAlternation::Regular),
            "가거라",
        ),
        (
            entry("먹다", PredicatePos::Verb, LexicalAlternation::Regular),
            "먹거라",
        ),
        (
            entry("걷다", PredicatePos::Verb, LexicalAlternation::DToL),
            "걷거라",
        ),
        (
            entry("오다", PredicatePos::Verb, LexicalAlternation::Regular),
            "오너라",
        ),
        (
            entry("들어오다", PredicatePos::Verb, LexicalAlternation::Regular),
            "들어오너라",
        ),
    ] {
        assert!(surfaces(&predicate).contains(expected));
    }

    let go = surfaces(&entry(
        "가다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert!(!go.contains("가너라"));

    let adjective = surfaces(&entry(
        "좋다",
        PredicatePos::Adjective,
        LexicalAlternation::Regular,
    ));
    assert!(!adjective.contains("좋거라"));
}

#[test]
fn productive_predicates_cover_reason_connectives() {
    for (predicate, expected) in [
        (
            entry(
                "바쁘다",
                PredicatePos::Adjective,
                LexicalAlternation::Regular,
            ),
            ["바쁘니", "바쁘니까", "바쁘니까는", "바쁘니깐"],
        ),
        (
            entry("먹다", PredicatePos::Verb, LexicalAlternation::Regular),
            ["먹으니", "먹으니까", "먹으니까는", "먹으니깐"],
        ),
        (
            entry("살다", PredicatePos::Verb, LexicalAlternation::Regular),
            ["사니", "사니까", "사니까는", "사니깐"],
        ),
        (
            entry("듣다", PredicatePos::Verb, LexicalAlternation::DToL),
            ["들으니", "들으니까", "들으니까는", "들으니깐"],
        ),
        (
            entry("돕다", PredicatePos::Verb, LexicalAlternation::BToWa),
            ["도우니", "도우니까", "도우니까는", "도우니깐"],
        ),
    ] {
        assert_has_all(&surfaces(&predicate), &expected);
    }
}

#[test]
fn productive_predicates_cover_concessive_connectives() {
    for predicate in [
        entry("먹다", PredicatePos::Verb, LexicalAlternation::Regular),
        entry("듣다", PredicatePos::Verb, LexicalAlternation::DToL),
        entry("돕다", PredicatePos::Verb, LexicalAlternation::BToWa),
        entry("파랗다", PredicatePos::Adjective, LexicalAlternation::DropH),
    ] {
        let stem = predicate.lemma.strip_suffix('다').expect("predicate lemma");
        assert!(surfaces(&predicate).contains(&format!("{stem}더라도")));
    }
}

#[test]
fn productive_predicates_cover_prospective_endings() {
    for (predicate, expected) in [
        (
            entry("얻다", PredicatePos::Verb, LexicalAlternation::Regular),
            ["얻으리라", "얻으리라고"],
        ),
        (
            entry("가다", PredicatePos::Verb, LexicalAlternation::Regular),
            ["가리라", "가리라고"],
        ),
        (
            entry("듣다", PredicatePos::Verb, LexicalAlternation::DToL),
            ["들으리라", "들으리라고"],
        ),
        (
            entry("돕다", PredicatePos::Verb, LexicalAlternation::BToWa),
            ["도우리라", "도우리라고"],
        ),
        (
            entry("살다", PredicatePos::Verb, LexicalAlternation::Regular),
            ["살리라", "살리라고"],
        ),
    ] {
        assert_has_all(&surfaces(&predicate), &expected);
    }
}

#[test]
fn contractions_keep_the_required_uncontracted_forms() {
    let see = surfaces(&entry(
        "보다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&see, &["보아", "봐", "보았다", "봤다"]);

    let changed = surfaces(&entry(
        "되다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&changed, &["되어", "돼", "되었다", "됐다"]);

    let validate = surfaces(&entry(
        "검증하다",
        PredicatePos::Verb,
        LexicalAlternation::Ha,
    ));
    assert_has_all(&validate, &["검증하여", "검증해", "검증하였다", "검증했다"]);

    let turn_on = surfaces(&entry(
        "켜다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&turn_on, &["켜어", "켜", "켜었다", "켰다"]);
}

#[test]
fn d_irregular_is_computed_from_each_input_stem() {
    let walk = surfaces(&entry("걷다", PredicatePos::Verb, LexicalAlternation::DToL));
    assert_has_all(&walk, &["걸어", "걸었", "걸으면", "걸으셨다"]);

    let listen = surfaces(&entry("듣다", PredicatePos::Verb, LexicalAlternation::DToL));
    assert_has_all(&listen, &["들어", "들었", "들으면"]);
    assert!(!listen.contains("걸어"));

    let load = surfaces(&entry("싣다", PredicatePos::Verb, LexicalAlternation::DToL));
    assert!(load.contains("실어"));
}

#[test]
fn productive_endings_cover_retrospective_intentive_and_propositive_forms() {
    let walk = surfaces(&entry("걷다", PredicatePos::Verb, LexicalAlternation::DToL));
    assert_has_all(
        &walk,
        &[
            "걷던",
            "걷더니",
            "걷자",
            "걷자고",
            "걷곤",
            "걷느냐",
            "걷도록",
            "걸으려는",
            "걸읍시다",
        ],
    );

    for (lemma, alternation, expected) in [
        ("가다", LexicalAlternation::Regular, "갑시다"),
        ("먹다", LexicalAlternation::Regular, "먹읍시다"),
        ("살다", LexicalAlternation::Regular, "삽시다"),
    ] {
        assert!(surfaces(&entry(lemma, PredicatePos::Verb, alternation)).contains(expected));
    }
}

#[test]
fn multiple_lexicon_analyses_form_a_union() {
    let mut ask = surfaces(&entry("묻다", PredicatePos::Verb, LexicalAlternation::DToL));
    ask.extend(surfaces(&entry(
        "묻다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    )));
    assert_has_all(&ask, &["물어", "묻어", "물었다", "묻었다", "묻고"]);
}

#[test]
fn wa_verbs_distinguish_o_and_u_before_vowel_endings() {
    for prefix in ["받", "듣", "묻", "좇"] {
        let forms = surfaces(&entry(
            &format!("{prefix}잡다"),
            PredicatePos::Verb,
            LexicalAlternation::BToWa,
        ));
        for suffix in ["자와", "자오니", "자오리라고", "잡는"] {
            assert!(
                forms.contains(&format!("{prefix}{suffix}")),
                "{prefix}{suffix}"
            );
        }
        assert!(
            !forms
                .iter()
                .any(|s| s.starts_with(&format!("{prefix}자우")))
        );
    }
    let regular = surfaces(&entry(
        "붙잡다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&regular, &["붙잡아", "붙잡으니"]);
    assert!(!regular.contains("붙자오니"));
}

#[test]
fn s_and_b_irregulars_are_lexical() {
    let build = surfaces(&entry(
        "짓다",
        PredicatePos::Verb,
        LexicalAlternation::DropS,
    ));
    assert!(build.contains("지어"));
    let improve = surfaces(&entry(
        "낫다",
        PredicatePos::Verb,
        LexicalAlternation::DropS,
    ));
    assert!(improve.contains("나아"));
    let connect = surfaces(&entry(
        "잇다",
        PredicatePos::Verb,
        LexicalAlternation::DropS,
    ));
    assert!(connect.contains("이어"));

    let help = surfaces(&entry(
        "돕다",
        PredicatePos::Verb,
        LexicalAlternation::BToWa,
    ));
    assert_has_all(&help, &["도와", "도우며"]);
    let lie = surfaces(&entry(
        "눕다",
        PredicatePos::Verb,
        LexicalAlternation::BToWo,
    ));
    assert!(lie.contains("누워"));
    let beautiful = surfaces(&entry(
        "아름답다",
        PredicatePos::Adjective,
        LexicalAlternation::BToWo,
    ));
    assert!(beautiful.contains("아름다워"));
}

#[test]
fn h_reu_reo_eu_and_u_rules_stay_distinct() {
    let blue = surfaces(&entry(
        "파랗다",
        PredicatePos::Adjective,
        LexicalAlternation::DropH,
    ));
    assert_has_all(&blue, &["파래", "파란"]);
    let so = surfaces(&entry(
        "그렇다",
        PredicatePos::Adjective,
        LexicalAlternation::DropH,
    ));
    assert_has_all(&so, &["그래", "그런"]);

    let fast = surfaces(&entry(
        "빠르다",
        PredicatePos::Adjective,
        LexicalAlternation::ReuDoubleL,
    ));
    assert!(fast.contains("빨라"));
    let call = surfaces(&entry(
        "부르다",
        PredicatePos::Verb,
        LexicalAlternation::ReuDoubleL,
    ));
    assert!(call.contains("불러"));
    let green = surfaces(&entry(
        "푸르다",
        PredicatePos::Adjective,
        LexicalAlternation::Reo,
    ));
    assert!(green.contains("푸르러"));

    let pretty = surfaces(&entry(
        "예쁘다",
        PredicatePos::Adjective,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&pretty, &["예뻐", "예뻤다", "예쁜", "예쁠"]);
    assert!(!pretty.contains("예쁘어"));
    let scoop = surfaces(&entry(
        "푸다",
        PredicatePos::Verb,
        LexicalAlternation::UToEo,
    ));
    assert!(scoop.contains("퍼"));
}

#[test]
fn ha_rieul_and_copula_rules_cover_required_forms() {
    let validate = surfaces(&entry(
        "검증하다",
        PredicatePos::Verb,
        LexicalAlternation::Ha,
    ));
    assert_has_all(&validate, &["검증해", "검증했다"]);

    let live = surfaces(&entry(
        "살다",
        PredicatePos::Verb,
        LexicalAlternation::Regular,
    ));
    assert_has_all(&live, &["사는", "삽니다", "살고"]);

    let copula = surfaces(&entry(
        "이다",
        PredicatePos::Copula,
        LexicalAlternation::Copula,
    ));
    assert_has_all(
        &copula,
        &[
            "이고",
            "이어",
            "여서",
            "인",
            "일",
            "입니다",
            "이라고",
            "이라는",
            "이지",
            "이며",
        ],
    );

    let negative = surfaces(&entry(
        "아니다",
        PredicatePos::Adjective,
        LexicalAlternation::Regular,
    ));
    assert!(negative.contains("아닐세"));
}

#[test]
fn gi_nominalization_uses_the_lexical_stem() {
    for (predicate, expected) in [
        (
            entry("걷다", PredicatePos::Verb, LexicalAlternation::DToL),
            "걷기",
        ),
        (
            entry("검증하다", PredicatePos::Verb, LexicalAlternation::Ha),
            "검증하기",
        ),
        (
            entry("이다", PredicatePos::Copula, LexicalAlternation::Copula),
            "이기",
        ),
    ] {
        assert!(surfaces(&predicate).contains(expected));
    }
}

#[test]
fn action_present_declarative_and_copula_past_are_compiled() {
    let action = entry("검증하다", PredicatePos::Verb, LexicalAlternation::Ha);
    let action_surfaces = surfaces(&action);
    assert!(action_surfaces.contains("검증한다"));
    assert!(action_surfaces.contains("검증한다고"));

    let declarative = generate_predicate_branches(&action)
        .expect("valid fixture")
        .into_iter()
        .find(|branch| branch.anchor.as_ref() == "검증한다")
        .expect("present declarative branch");
    assert_eq!(declarative.continuation, ContinuationState::Declarative);

    let copula = entry("이다", PredicatePos::Copula, LexicalAlternation::Copula);
    let copula_surfaces = surfaces(&copula);
    assert!(copula_surfaces.contains("이었"));
}

#[test]
fn enumerative_copula_uses_the_separator_without_consuming_it() {
    for separator in [" ", ", ", "\t", "\u{3000}"] {
        assert!(super::verifies_enumerative_copula("이요", separator));
    }
    // Missing and cross-line separators do not license this connective.
    for separator in ["", ",", ".", "\r", "\n", ",\n"] {
        assert!(!super::verifies_enumerative_copula("이요", separator));
    }
    assert!(!super::verifies_enumerative_copula("이에요", " "));
}

#[test]
fn complete_copula_surface_requires_an_exact_generated_inflection() {
    for surface in [
        "이다",
        "입니다",
        "이었다",
        "인",
        "다",
        "였다",
        "여서",
        "이므로",
        "이시므로",
        "이셨으므로",
        "이시겠으므로",
    ] {
        assert!(verify_complete_copula_surface(surface), "{surface}");
    }
    for surface in ["이", "입", "이어", "이었", "였", "이기는", "이다른"] {
        assert!(!verify_complete_copula_surface(surface), "{surface}");
    }
}

#[test]
fn omitted_copula_initials_preserve_the_ending_catalog() {
    let mut endings: Vec<_> = kfind_data::COPULA_STEM_ENDINGS
        .iter()
        .map(|entry| entry.suffix.surface.to_owned())
        .chain(
            kfind_data::COPULA_RA_SUFFIXES
                .iter()
                .map(|suffix| format!("라{}", suffix.surface)),
        )
        .chain(
            kfind_data::COPULA_REPORTING_AND_RO_ENDINGS
                .iter()
                .map(|suffix| suffix.surface.to_owned()),
        )
        .collect();
    endings.extend(
        [
            "란",
            "더군",
            "더군요",
            "냐",
            "지만",
            "지마는",
            "예요",
            "여요",
            "러라",
            "런가",
            "던고",
            "던걸",
            "던걸요",
            "던바",
            "",
            "이",
            "이는",
            "거리는",
        ]
        .map(str::to_owned),
    );
    for ending in endings {
        for surface in [format!("시{ending}"), ending] {
            assert_eq!(
                is_omitted_copula_ending(&surface),
                matches_omitted_copula_ending(&surface),
                "{surface}"
            );
        }
    }
}

#[test]
fn copula_prefix_filter_covers_every_generated_branch() {
    let entry = PredicateEntry::new("이다", PredicatePos::Copula, LexicalAlternation::Copula);
    for branch in generate_predicate_branches(&entry).unwrap() {
        let anchor = branch.anchor.as_ref();
        assert!(starts_copula_branch(anchor), "{anchor}");
        assert_eq!(
            verify_complete_copula_surface(anchor),
            verify_complete_copula_surface_matching(anchor, anchor.len(), |_| true),
            "{anchor}"
        );
    }
    // 동사 접미사와 조사 표면은 지정사 활용을 시작하지 않는다.
    for tail in ["거리는", "댔다", "하는", "부터", ""] {
        assert!(!starts_copula_branch(tail));
        assert!(!verify_complete_copula_surface_matching(
            tail,
            tail.len(),
            |_| true
        ));
    }
}

#[test]
fn copula_verification_preserves_the_ordered_ending_rules() {
    let entry = PredicateEntry::new("이다", PredicatePos::Copula, LexicalAlternation::Copula);
    let branches = generate_predicate_branches(&entry).unwrap();
    for base in &branches {
        for tail in [
            "",
            "다",
            "고",
            "요",
            "지만",
            "까요",
            "습니다",
            "는",
            "서",
            "다른",
        ] {
            let surface = format!("{}{tail}", base.anchor);
            let expected: Vec<_> = branches
                .iter()
                .filter_map(|branch| {
                    let following = surface.strip_prefix(branch.anchor.as_ref())?;
                    let result = verify_predicate_continuation(
                        branch.continuation,
                        branch.pos,
                        &branch.anchor,
                        following,
                    )?;
                    (result.token_end == surface.len()
                        && (branch.continuation == ContinuationState::Terminal
                            || !result.rule_path.is_empty()
                            || result.consumed_bytes > 0))
                        .then(|| {
                            result
                                .rule_path
                                .last()
                                .or_else(|| branch.rule_path.last())
                                .cloned()
                        })
                })
                .collect();
            let actual = std::cell::RefCell::new(Vec::new());
            // 모든 경쟁 경로를 관찰하기 위해 각 어미를 기록한 뒤 다음 분기로 진행한다.
            assert!(!verify_complete_copula_surface_matching(
                &surface,
                surface.len(),
                |ending| {
                    actual.borrow_mut().push(ending.cloned());
                    false
                }
            ));
            assert_eq!(actual.into_inner(), expected, "{surface}");
        }
    }
}

#[test]
fn past_copula_verification_matches_generated_branches() {
    for anchor in super::COPULA_PAST_ANCHORS {
        for ending in [
            "",
            "다",
            "으므로",
            "지만",
            "다가",
            "는지",
            "었다",
            "다른",
            "고서",
        ] {
            let surface = format!("{anchor}{ending}");
            assert_eq!(
                verify_complete_copula_surface(&surface),
                super::verify_complete_copula_surface_matching(&surface, surface.len(), |_| true),
                "{surface}"
            );
        }
    }
}

#[test]
fn nominal_copula_contraction_depends_on_the_preceding_syllable() {
    for surface in ["다", "였다", "였고", "여서", "야"] {
        assert!(
            verify_copula_surface_after_nominal('표', surface),
            "{surface}"
        );
        assert!(
            !verify_copula_surface_after_nominal('학', surface),
            "{surface}"
        );
    }
    for preceding in ['표', '학'] {
        for surface in ["이다", "이었다", "인", "일", "이야"] {
            assert!(
                verify_copula_surface_after_nominal(preceding, surface),
                "{preceding}{surface}"
            );
        }
    }
    assert!(!verify_copula_surface_after_nominal('A', "다"));
    assert!(!verify_copula_surface_after_nominal('표', "였"));
}

#[test]
fn descriptive_final_da_uses_declarative_continuations() {
    let descriptive = entry(
        "나쁘다",
        PredicatePos::Adjective,
        LexicalAlternation::Regular,
    );
    let final_da = generate_predicate_branches(&descriptive)
        .expect("valid fixture")
        .into_iter()
        .find(|branch| branch.anchor.as_ref() == "나쁘다")
        .expect("final declarative branch");
    assert_eq!(final_da.continuation, ContinuationState::Declarative);

    let action = entry("가다", PredicatePos::Verb, LexicalAlternation::Regular);
    let action_final_da = generate_predicate_branches(&action)
        .expect("valid fixture")
        .into_iter()
        .find(|branch| branch.anchor.as_ref() == "가다")
        .expect("dictionary form branch");
    assert_eq!(action_final_da.continuation, ContinuationState::Terminal);

    let mut negative_copula = entry(
        "아니다",
        PredicatePos::Adjective,
        LexicalAlternation::Regular,
    );
    negative_copula.flags = PredicateFlags::NO_DECLARATIVE_CONTINUATION;
    let negative_final_da = generate_predicate_branches(&negative_copula)
        .expect("valid fixture")
        .into_iter()
        .find(|branch| branch.anchor.as_ref() == "아니다")
        .expect("negative copula dictionary form branch");
    assert_eq!(negative_final_da.continuation, ContinuationState::Terminal);
}

#[test]
fn lexical_flag_can_forbid_i_eo_contraction() {
    let mut negative = entry(
        "아니다",
        PredicatePos::Adjective,
        LexicalAlternation::Regular,
    );
    negative.flags = PredicateFlags::NO_I_EO_CONTRACTION;
    let surfaces = surfaces(&negative);
    assert!(surfaces.contains("아니어"));
    assert!(!surfaces.contains("아녀"));
}

#[test]
fn branches_stop_before_productive_suffix_chains() {
    let branches =
        generate_predicate_branches(&entry("걷다", PredicatePos::Verb, LexicalAlternation::DToL))
            .expect("valid fixture");
    assert!(branches.iter().any(|branch| {
        branch.anchor.as_ref() == "걸었" && branch.continuation == ContinuationState::Past
    }));
    assert!(branches.iter().any(|branch| {
        branch.anchor.as_ref() == "걸으" && branch.continuation == ContinuationState::Eu
    }));
    assert!(
        !branches
            .iter()
            .any(|branch| branch.anchor.as_ref() == "걸으셨다")
    );
    assert!(branches.iter().any(|branch| {
        branch.anchor.as_ref() == "걷겠" && branch.continuation == ContinuationState::Future
    }));
    assert!(
        branches
            .iter()
            .any(|branch| branch.anchor.as_ref() == "걷지")
    );
    assert!(
        branches
            .iter()
            .any(|branch| branch.anchor.as_ref() == "걷게")
    );
}

#[test]
fn copula_rejects_noncanonical_stems() {
    let error = generate_predicate_branches(&entry(
        "보이다",
        PredicatePos::Copula,
        LexicalAlternation::Copula,
    ))
    .expect_err("copula morphology is defined only for 이다");
    assert!(matches!(error, GenerateError::AlternationMismatch { .. }));
}
