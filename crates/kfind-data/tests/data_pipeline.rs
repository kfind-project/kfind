use std::collections::{BTreeSet, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use kfind_data::{
    DICTIONARY_ADVERBIAL_I_RULE_ID, DICTIONARY_CONJUGATION_RULE_ID,
    DICTIONARY_RELATED_ADVERB_RULE_ID, DICTIONARY_VOICE_DERIVATION_RULE_ID, DataAlternation,
    DataErrorKind, DataFinePos, DataWarning, LexiconSources, NominalRecord, ParticleHost,
    ParticleRuleRole, PosLexiconEntry, PredicateDerivation, RuleSources, SurfaceOverride,
    collect_pos_entries, decode_pos_lexicon, encode_pos_lexicon, extract_mecab_ko_dic,
    extract_mecab_morphology, extract_mecab_source_morphology, load_data_dir, parse_lexicons,
    parse_mecab_connection_matrix, parse_predicates_tsv, parse_rule_set, parse_user_lexicon_toml,
    validate_data, validate_predicates,
};
use sha2::{Digest, Sha256};

fn data_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(data_root().join(relative))
        .expect("repository data must be readable")
        .replace("\r\n", "\n")
}

fn sha256(relative: &str) -> String {
    let bytes = std::fs::read(data_root().join(relative))
        .expect("repository data artifact must be readable");
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn repository_data_is_complete_and_valid() {
    let data = load_data_dir(data_root()).expect("repository data should validate");

    assert!(data.warnings.is_empty());
    assert!(data.fixtures.len() >= 300);
    assert!(
        data.lexicon
            .predicates
            .iter()
            .any(|entry| entry.lemma == "걷다" && entry.alternation == DataAlternation::DToL)
    );
    assert!(
        data.lexicon
            .predicates
            .iter()
            .any(|entry| entry.lemma == "걷다" && entry.alternation == DataAlternation::Regular)
    );

    let ids = data.rules.all_ids().collect::<HashSet<_>>();
    assert_eq!(ids.len(), data.rules.all_ids().count());
    assert_eq!(data.rules.max_continuation_depth, 4);
    assert!(ids.contains("particle.direction"));
    assert!(ids.contains("particle.plural"));
    for verifier_rule in [
        "particle.source.egeseo",
        "particle.source.hanteseo",
        "particle.limit.ggaji",
        "particle.even.jocha",
        "particle.even.majeo",
        "particle.subject.honorific",
        "particle.similarity.gachi",
        "particle.conformance.daero",
        "particle.dative.deoreo",
        "particle.distributive.mada",
        "particle.extent.mankeum",
        "particle.limit.torok",
        "particle.exclusive.bakke",
        "particle.dative.bogo",
        "particle.capacity.roseo",
        "particle.instrument.rosseo",
        "particle.comparison.boda",
        "particle.restrictive.ppun",
        "particle.similarity.cheoreom",
        "particle.contrast.keonyeong",
        "particle.alternative.ina-na",
        "particle.concessive.inama-nama",
        "particle.concessive.irado-rado",
        "particle.comitative.irang-rang",
        "particle.comitative.hago",
    ] {
        assert!(ids.contains(verifier_rule), "missing {verifier_rule}");
    }
    for (rule_id, next_id) in [
        ("particle.limit.ggaji", "particle.topic"),
        ("particle.limit.ggaji", "particle.additive"),
        ("particle.limit.ggaji", "particle.only"),
        ("particle.from", "particle.genitive"),
        ("particle.source", "particle.from"),
        ("particle.dative", "particle.direction"),
        ("particle.locative", "particle.genitive"),
        ("particle.capacity.roseo", "particle.additive"),
        ("particle.capacity.roseo", "particle.genitive"),
        ("particle.dative", "particle.genitive"),
        ("particle.source.egeseo", "particle.genitive"),
        ("particle.instrument.rosseo", "particle.topic"),
    ] {
        let rule = data
            .rules
            .particles
            .iter()
            .find(|rule| rule.id == rule_id)
            .unwrap_or_else(|| panic!("missing {rule_id}"));
        assert!(
            rule.next.iter().any(|next| next == next_id),
            "missing transition {rule_id} -> {next_id}"
        );
    }
    assert!(data.rules.particles.iter().all(|rule| {
        rule.forms
            .iter()
            .all(|form| !["까지도", "까지만", "까지는", "으로부터의"].contains(&form.as_str()))
    }));
    let nominal_topic_contraction = data
        .rules
        .contractions
        .iter()
        .find(|rule| rule.id == "contraction.nominal-topic-neun")
        .expect("nominal topic contraction rule");
    assert_eq!(nominal_topic_contraction.kind, "nominal-particle-compose");
    assert_eq!(nominal_topic_contraction.left, "거");
    assert_eq!(nominal_topic_contraction.right, "는");
    assert_eq!(nominal_topic_contraction.result, "건");
    assert!(nominal_topic_contraction.ending_ids.is_empty());
    for (id, left, result) in [
        ("contraction.pronoun-copula-nuga", "누구", "누군가"),
        ("contraction.pronoun-copula-mueo", "무어", "무언가"),
        ("contraction.pronoun-copula-mueot", "무엇", "무언가"),
    ] {
        let contraction = data
            .rules
            .contractions
            .iter()
            .find(|rule| rule.id == id)
            .unwrap_or_else(|| panic!("missing {id}"));
        assert_eq!(contraction.kind, "nominal-copula-ending-compose");
        assert_eq!(contraction.left, left);
        assert_eq!(contraction.right, "ㄴ가");
        assert_eq!(contraction.result, result);
        assert!(contraction.ending_ids.is_empty());
    }
    let lost_copula = data
        .rules
        .contractions
        .iter()
        .find(|rule| rule.id == "contraction.geos-copula-rieul-kka")
        .expect("dependent-noun copula contraction rule");
    assert_eq!(lost_copula.kind, "copula-host-ending-compose");
    assert_eq!(lost_copula.left, "것");
    assert_eq!(lost_copula.right, "ㄹ까");
    assert_eq!(lost_copula.result, "걸까");
    assert!(lost_copula.ending_ids.is_empty());
    let alternative = data
        .rules
        .particles
        .iter()
        .find(|rule| rule.id == "particle.alternative.ina-na")
        .expect("alternative particle rule");
    assert_eq!(alternative.role, ParticleRuleRole::Auxiliary);
    assert!(alternative.hosts.contains(&ParticleHost::Adverb));
    let contrast = data
        .rules
        .particles
        .iter()
        .find(|rule| rule.id == "particle.contrast.keonyeong")
        .expect("contrast particle rule");
    assert!(!contrast.hosts.contains(&ParticleHost::Adverb));
    assert!(ids.contains("ending.honorific"));
    for continuation in [
        "ending.connective-jiman",
        "ending.connective-neunde",
        "ending.polite-yo",
        "ending.connective-do",
        "ending.connective-ya",
        "ending.imperative-ra",
        "ending.imperative-geora",
        "ending.imperative-neora",
    ] {
        assert!(ids.contains(continuation), "missing {continuation}");
    }
    let nominalizer = data
        .rules
        .endings
        .iter()
        .find(|rule| rule.id == "ending.nominalizer")
        .unwrap();
    assert_eq!(nominalizer.initial, kfind_data::EndingInitial::AttachMieum);

    let pos_entries = collect_pos_entries(&data.lexicon);
    assert!(
        pos_entries
            .entries()
            .iter()
            .any(|entry| { entry.lemma == "으로" && entry.pos == DataFinePos::Jkb })
    );
    assert_eq!(data.lexicon.predicate_analyses("걷다").count(), 2);
    assert_eq!(
        pos_entries
            .entries()
            .iter()
            .filter(|entry| entry.lemma == "걷다" && entry.pos == DataFinePos::Vv)
            .count(),
        1
    );
    assert!(decode_pos_lexicon(&encode_pos_lexicon(&pos_entries).unwrap()).is_ok());

    let metadata = read("SOURCES.toml");
    assert!(metadata.contains("mecab-ko-dic-2.1.1-20180720.tar.gz"));
    assert!(metadata.contains("fd62d3d6d8fa85145528065fabad4d7cb20f6b2201e71be4081a4e9701a5b330"));
    assert!(metadata.contains("Apache-2.0"));
    assert!(metadata.contains("--bin kfind-data-extract-mecab"));
    assert!(metadata.contains("normalized headwords and POS only"));
    assert!(metadata.contains("CC-BY-SA-2.0-KR"));

    for (artifact, expected_sha256) in [
        (
            "enriched/predicates.tsv",
            "851a6910cd3248e829cb21a081467970bde1cf534470f11f9aa75228e2b5bdc1",
        ),
        (
            "enriched/REPORT.tsv",
            "40b7021078a71054353998a1f21617009d6e4458ade963918e07ce449d191641",
        ),
        (
            "rules/nikl-modern-endings.tsv",
            "fc0767b227f9df78dc6d9b920ee13c5fb371ef5cac6b6ff07fae9c1136cb134d",
        ),
        (
            "rules/nikl-modern-particles.tsv",
            "10df73fab3120746e071798663d12bacb8759d8a7e207b5ced12d7233353547f",
        ),
        (
            "rules/nikl-attached-nominal-suffixes.tsv",
            "e18aa638a1f88d2e51f663ce0be621d486fd135968e9d6c104b8cd123dc653f6",
        ),
    ] {
        assert!(
            metadata.contains(artifact),
            "missing metadata for {artifact}"
        );
        assert!(
            metadata.contains(expected_sha256),
            "missing checksum for {artifact}"
        );
        assert_eq!(sha256(artifact), expected_sha256);
    }

    let nikl_notice = read("enriched/NOTICE.md");
    for required in [
        "원자료 저작자·제공자는 국립국어원입니다.",
        "한국어기초사전",
        "표준국어대사전",
        "우리말샘",
        "CC BY-SA 2.0 KR",
        "nikl-modern-endings.tsv",
        "nikl-modern-particles.tsv",
        "nikl-attached-nominal-suffixes.tsv",
        "국립국어원은 kfind를 보증하거나 후원하지 않습니다.",
    ] {
        assert!(nikl_notice.contains(required), "missing notice: {required}");
    }
}

#[test]
fn repository_enriched_predicates_are_valid_and_disjoint_from_core() {
    let data = load_data_dir(data_root()).expect("repository data should validate");
    let (enriched, warnings) = parse_predicates_tsv(
        "data/enriched/predicates.tsv",
        &read("enriched/predicates.tsv"),
    )
    .unwrap();

    assert!(warnings.is_empty());
    validate_predicates("data/enriched/predicates.tsv", &enriched, &data.rules).unwrap();
    let core = data
        .lexicon
        .predicates
        .iter()
        .map(|entry| {
            (
                entry.lemma.as_str(),
                entry.pos,
                entry.alternation,
                &entry.flags,
            )
        })
        .collect::<BTreeSet<_>>();
    assert!(enriched.iter().all(|entry| {
        !core.contains(&(
            entry.lemma.as_str(),
            entry.pos,
            entry.alternation,
            &entry.flags,
        ))
    }));
    for (lemma, pos, alternation) in [
        ("깨닫다", DataFinePos::Vv, DataAlternation::DToL),
        ("결정짓다", DataFinePos::Vv, DataAlternation::DropS),
        ("가깝다", DataFinePos::Va, DataAlternation::BToWo),
        ("곱다", DataFinePos::Va, DataAlternation::BToWa),
        ("노랗다", DataFinePos::Va, DataAlternation::DropH),
    ] {
        assert!(enriched.iter().any(|entry| {
            entry.lemma == lemma && entry.pos == pos && entry.alternation == alternation
        }));
    }
    assert!(enriched.iter().any(|entry| {
        entry.lemma == "곱다"
            && entry.pos == DataFinePos::Va
            && entry.alternation == DataAlternation::Regular
    }));
    let surface_only = enriched
        .iter()
        .filter(|entry| entry.alternation == DataAlternation::SurfaceOnly)
        .collect::<Vec<_>>();
    assert_eq!(surface_only.len(), 1118);
    assert!(read("enriched/predicates.tsv").len() <= 64 * 1024);
    assert_eq!(
        surface_only
            .iter()
            .filter(
                |entry| entry.overrides.first().is_some_and(|override_form| {
                    override_form.rule_id == DICTIONARY_CONJUGATION_RULE_ID
                })
            )
            .count(),
        120
    );
    assert_eq!(
        surface_only
            .iter()
            .filter(
                |entry| entry.overrides.first().is_some_and(|override_form| {
                    override_form.rule_id == DICTIONARY_RELATED_ADVERB_RULE_ID
                })
            )
            .count(),
        114
    );
    assert_eq!(
        surface_only
            .iter()
            .filter(
                |entry| entry.overrides.first().is_some_and(|override_form| {
                    override_form.rule_id == DICTIONARY_ADVERBIAL_I_RULE_ID
                })
            )
            .count(),
        111
    );
    assert_eq!(
        surface_only
            .iter()
            .filter(|entry| entry.derivations.first().is_some_and(|derivation| {
                derivation.rule_id == DICTIONARY_VOICE_DERIVATION_RULE_ID
            }))
            .count(),
        771
    );
    assert!(surface_only.iter().any(|entry| {
        entry.lemma == "밀다"
            && entry.derivations.iter().any(|derivation| {
                derivation.rule_id == DICTIONARY_VOICE_DERIVATION_RULE_ID
                    && derivation.target_lemma == "밀리다"
            })
    }));
}

#[test]
fn alignment_and_correct_answers_have_distinct_causatives() {
    let report = read("enriched/REPORT.tsv");
    let evidence = |target: &str| {
        report
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .filter(|row| row[0] == "맞다" && row[5] == target)
            .map(|row| (row[1], row[8]))
            .collect::<Vec<_>>()
    };
    // 기준과 의견의 일치는 동사 어간에 -추-가 붙은 두 뜻으로 확인한다.
    assert_eq!(
        evidence("맞추다"),
        [(
            "VV",
            "source:444305:1|source:444339:1|target:407329:1|target:410861:1"
        )]
    );
    let answers = evidence("맞히다");
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].0, "VV");
    assert!(answers[0].1.contains("target:145323:1"));
}

#[test]
fn phenomenon_causative_preserves_both_sources() {
    let report = read("enriched/REPORT.tsv");
    let pairs: Vec<_> = report
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|row| row[0] == "일다" && row[5] == "일구다")
        .map(|row| (row[1], row[8]))
        .collect();
    assert_eq!(
        pairs,
        [("VV", "source:20811:1|source:51896:1|target:593677:1")]
    );
}

#[test]
fn heating_causatives_keep_distinct_verb_senses() {
    let report = read("enriched/REPORT.tsv");
    for (target, evidence) in [
        ("달구다", "source:1476:1|target:30096:1"),
        ("달이다", "source:37131:1|target:551246:1"),
    ] {
        // 맛을 나타내는 형용사와 약재를 우려내는 뜻은 이 사동에 속하지 않는다.
        let pairs: Vec<_> = report
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .filter(|row| row[0] == "달다" && row[5] == target)
            .map(|row| (row[1], row[8]))
            .collect();
        assert_eq!(pairs, [("VV", evidence)], "달다 → {target}");
    }
}

#[test]
fn reviewed_short_passives_keep_only_the_linked_senses() {
    let report = read("enriched/REPORT.tsv");
    let evidence = |lemma: &str, target: &str| {
        let prefix = format!("{lemma}\tVV\tSurfaceOnly\t\t\t{target}\t");
        report
            .lines()
            .find(|line| line.starts_with(&prefix))
            .and_then(|line| line.split('\t').nth(8))
    };
    for (lemma, target, count) in [
        ("모다", "모이다", 7),
        ("모다", "뫼다", 7),
        ("모으다", "뫼다", 7),
        ("짜다", "째다", 5),
        ("도두보다", "도두뵈다", 1),
        ("돋보다", "돋뵈다", 1),
    ] {
        let sources = evidence(lemma, target).unwrap_or_else(|| panic!("{lemma} → {target}"));
        assert_eq!(sources.matches("source:").count(), count);
        assert_eq!(sources.matches("target:").count(), count);
        // 숨을 들이쉬는 뜻과 독립적인 조화·두드러짐은 피동으로 지시되지 않는다.
        for unrelated in [
            "source:71012:",
            "source:375214:",
            "target:72365:",
            "target:589122:",
        ] {
            assert!(!sources.contains(unrelated));
        }
    }
}

#[test]
fn shortened_passive_keeps_the_sting_sense() {
    let report = read("enriched/REPORT.tsv");
    let evidence: Vec<_> = report
        .lines()
        .filter(|line| line.starts_with("쏘다\tVV\tSurfaceOnly\t\t\t쐬다\t"))
        .filter_map(|line| line.split('\t').nth(8))
        .collect();
    // 바람을 쐬는 동사와 말로 공격하는 뜻은 이 피동의 근거에서 제외한다.
    assert_eq!(evidence, ["source:334132:1|target:212965:1"]);
}

#[test]
fn reviewed_causatives_keep_the_source_part_of_speech_and_senses() {
    let report = read("enriched/REPORT.tsv");
    for (lemma, target, pos, evidence) in [
        ("걸다", "걸우다", "VA", "source:3155:1|target:82764:1"),
        ("벌다", "벌기다", "VV", "source:10292:1|target:167477:1"),
        ("검다", "검기다", "VA", "source:331183:1|target:514895:1"),
        ("들다", "들추다", "VV", "source:31051:1|target:2099:1"),
    ] {
        let pairs: Vec<_> = report
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .filter(|row| row[0] == lemma && row[5] == target)
            .map(|row| (row[1], row[8]))
            .collect();
        assert_eq!(pairs, [(pos, evidence)], "{lemma} → {target}");
    }
}

#[test]
fn causatives_shared_by_verbs_and_adjectives_keep_both_sources() {
    let report = read("enriched/REPORT.tsv");
    for (base, target, evidence) in [
        ("크다", "키우다", "source:338523:1|target:1458187:1"),
        ("차다", "채우다", "source:31040:1|target:288287:1"),
    ] {
        let rows: Vec<_> = report
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .filter(|r| r[0] == base && r[5] == target)
            .collect();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r[1] == "VA" && r[8] == evidence));
        assert!(rows.iter().any(|r| r[1] == "VV" && !r[6].is_empty()));
    }
}

#[test]
fn shoulder_passive_uses_the_corresponding_open_dictionary_sense() {
    // 표준의 책임 피동과 번호가 같은 우리말샘 408296은 장소가 차는 뜻이다.
    let report = read("enriched/REPORT.tsv");
    let evidence: Vec<_> = report
        .lines()
        .filter(|line| line.starts_with("메다\tVV\tSurfaceOnly\t\t\t메이다\t"))
        .filter_map(|line| line.split('\t').nth(8))
        .collect();
    assert_eq!(evidence, ["source:6383:1|target:404512:1"]);
}

#[test]
fn dictionary_adverb_shorthand_is_scoped_to_surface_overrides() {
    let resource = read("enriched/predicates.tsv");
    let expanded =
        expand_generated(&resource).replace("\tadverb=", "\tlexical.dictionary-related-adverb=");
    assert_ne!(resource, expanded);
    assert_eq!(
        parse_predicates_tsv("predicates.tsv", &resource).unwrap(),
        parse_predicates_tsv("predicates.tsv", &expanded).unwrap(),
    );
    let header = "lemma\tpos\talternation\tflags\toverrides\tderivations\n";
    let parse = |row: &str| parse_predicates_tsv("predicates.tsv", &format!("{header}{row}\n"));
    let row = "갑작스럽다\tVA\tSurfaceOnly\t\tadverb=갑작스레";
    let compact = parse(&format!("{row}\t")).unwrap();
    let full = "lexical.dictionary-related-adverb";
    assert_eq!(compact, parse(&format!("{row};{full}=갑작스레\t")).unwrap());
    // 같은 출처의 두 표기에 서로 다른 표면형을 주면 기존 충돌 검사를 거쳐야 한다.
    let conflict = parse(&format!("{row};{full}=갑작스럽게\t")).unwrap_err();
    assert!(matches!(
        *conflict.kind,
        DataErrorKind::OverrideConflict { .. }
    ));
    // 일반 활용과 파생 열에는 표면형 단축 이름을 허용하지 않는다.
    for invalid in [
        "갑작스럽다\tVA\tRegular\t\tadverb=갑작스레\t",
        "갑작스럽다\tVA\tSurfaceOnly\t\t\tadverb=갑작스럽다",
    ] {
        let error = parse(invalid).unwrap_err();
        assert!(
            matches!(*error.kind, DataErrorKind::InvalidValue { ref field, ref value, .. }
            if field == "id" && value == "adverb")
        );
    }
}

fn expand_generated(resource: &str) -> String {
    resource
        .replace("\tS\t", "\tSurfaceOnly\t")
        .replace("\tc=", "\tlexical.dictionary-conjugation=")
        .replace("\ti=", "\tlexical.dictionary-adverbial-i=")
        .replace("\ta=", "\tadverb=")
        .replace("\tn=", "\tlexical.dictionary-related-nominal=")
        .replace("\tv=", "\tvoice=")
}

#[test]
fn grouped_predicates_preserve_lemma_order_and_both_positions() {
    let header = "lemma\tpos\talternation\tflags\toverrides\tderivations\n";
    let parse = |body: &str| parse_predicates_tsv("grouped", &format!("{header}{body}"));
    let explicit = ["가중하다", "가하다", "건조하다"]
        .map(|lemma| format!("{lemma}\tVV\tHa\t\t\t\n{lemma}\tVA\tHa\t\t\t\n"))
        .concat();
    assert_eq!(
        parse("가중;가;건조\tVV+VA\tHa\t\t\t\n").unwrap(),
        parse(&explicit).unwrap()
    );
    // 빈 어기, 중복, 역순과 공유할 수 없는 속성을 거절한다.
    for malformed in [
        "가;;건조\tVV+VA\tHa\t\t\t",
        "가;가\tVV+VA\tHa\t\t\t",
        "가;가중\tVV+VA\tHa\t\t\t",
        "가\tVV+VA\tS\t\tv=가다\t",
        "가\tVV+VA\tHa\t\t\tv=가다",
    ] {
        assert!(parse(malformed).is_err(), "{malformed}");
    }
}

#[test]
fn generated_tags_require_one_result_in_the_correct_column() {
    let header = "lemma\tpos\talternation\tflags\toverrides\tderivations\n";
    // 잘린 행, 잘못된 열과 태그, 여러 결과 및 일반 분석의 단축 표기를 거절한다.
    for fields in [
        "S\t\t",
        "S\t\t\t",
        "S\t\tv=밀리다\t",
        "S\t\t\ta=밀리다",
        "S\t\tx=밀려\t",
        "S\t\tc=밀려\tv=밀리다",
        "S\t\t\tv=밀리다;v=밀다",
        "Regular\t\tc=밀려\t",
        "SurfaceOnly\t\t\tv=밀리다",
    ] {
        let input = format!("{header}밀다\tVV\t{fields}\n");
        let err = parse_predicates_tsv("predicates.tsv", &input).unwrap_err();
        if fields.starts_with('S') && !fields.starts_with("SurfaceOnly") {
            assert_eq!(err.location.line, Some(2));
        } else {
            assert!(
                matches!(*err.kind, DataErrorKind::InvalidValue { ref field, .. } if field == "id")
            );
        }
    }
}

#[test]
fn dictionary_voice_shorthand_is_scoped_to_surface_derivations() {
    let compact = read("enriched/predicates.tsv");
    let expanded = expand_generated(&compact).replace("\tvoice=", "\tlexical.dictionary-voice=");
    assert_ne!(compact, expanded);
    let parsed = |text: &str| parse_predicates_tsv("predicates.tsv", text).unwrap();
    assert_eq!(parsed(&compact), parsed(&expanded));

    // 같은 출처를 두 표기로 써도 파생 후보는 하나다.
    let header = "lemma\tpos\talternation\tflags\toverrides\tderivations\n";
    let both = format!(
        "{header}밀다\tVV\tSurfaceOnly\t\t\tvoice=밀리다;lexical.dictionary-voice=밀리다\n"
    );
    assert_eq!(parsed(&both).0[0].derivations.len(), 1);
    // 일반 활용과 표면형 열에서는 짧은 이름을 규칙 ID로 인정하지 않는다.
    for row in [
        "밀다\tVV\tRegular\t\t\tvoice=밀리다",
        "밀다\tVV\tSurfaceOnly\t\tvoice=밀려\t",
    ] {
        let error =
            parse_predicates_tsv("predicates.tsv", &format!("{header}{row}\n")).unwrap_err();
        assert!(
            matches!(*error.kind, DataErrorKind::InvalidValue { ref field, ref value, .. }
            if field == "id" && value == "voice")
        );
    }
}

#[test]
fn duplicate_tsv_rows_warn_and_are_deduplicated() {
    let source = concat!(
        "lemma\tpos\talternation\tflags\toverrides\n",
        "걷다\tVV\tDToL\t\t\n",
        "걷다\tVV\tDToL\t\t\n",
    );
    let (records, warnings) = parse_predicates_tsv("predicates.tsv", source).unwrap();

    assert_eq!(records.len(), 1);
    assert!(matches!(
        warnings.as_slice(),
        [DataWarning::DuplicateRow { first_line: 2, .. }]
    ));
}

#[test]
fn non_nfc_and_invalid_predicate_lemmas_are_rejected() {
    let non_nfc = "lemma\tpos\talternation\tflags\toverrides\n가다\tVV\tRegular\t\t\n";
    let error = parse_predicates_tsv("predicates.tsv", non_nfc).unwrap_err();
    assert!(matches!(*error.kind, DataErrorKind::NonNfc { .. }));

    let missing_da = "lemma\tpos\talternation\tflags\toverrides\n걷\tVV\tDToL\t\t\n";
    let error = parse_predicates_tsv("predicates.tsv", missing_da).unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidPredicateLemma(ref lemma) if lemma == "걷"
    ));
}

#[test]
fn cross_validation_rejects_unknown_rules_and_override_conflicts() {
    let valid = load_data_dir(data_root()).unwrap();
    let mut unknown = valid.lexicon.clone();
    unknown.particles[0].rule_id = "particle.missing".to_owned();
    let error = validate_data(
        unknown,
        valid.rules.clone(),
        valid.fixtures.clone(),
        Vec::new(),
    )
    .unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::UnknownRuleId(ref id) if id == "particle.missing"
    ));

    let mut conflicting = valid.lexicon.clone();
    conflicting.nominals.push(NominalRecord {
        lemma: "나".to_owned(),
        pos: DataFinePos::Np,
        flags: BTreeSet::new(),
        overrides: vec![SurfaceOverride {
            rule_id: "particle.subject".to_owned(),
            surface: "나가".to_owned(),
        }],
    });
    let error = validate_data(
        conflicting,
        valid.rules.clone(),
        valid.fixtures.clone(),
        Vec::new(),
    )
    .unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::OverrideConflict { .. }
    ));

    let mut misplaced_derivation = valid.lexicon.clone();
    let predicate = misplaced_derivation
        .predicates
        .iter_mut()
        .find(|predicate| predicate.alternation != DataAlternation::SurfaceOnly)
        .unwrap();
    predicate.derivations.push(PredicateDerivation {
        rule_id: DICTIONARY_VOICE_DERIVATION_RULE_ID.to_owned(),
        target_lemma: "밀리다".to_owned(),
    });
    let error = validate_data(
        misplaced_derivation,
        valid.rules,
        valid.fixtures,
        Vec::new(),
    )
    .unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "derivations"
    ));
}

#[test]
fn predicate_flags_must_be_declared_and_covered_by_fixtures() {
    let valid = load_data_dir(data_root()).unwrap();
    let mut undeclared = valid.lexicon.clone();
    undeclared.predicates[0].flags.insert("UNKNOWN".to_owned());
    let error = validate_data(
        undeclared,
        valid.rules.clone(),
        valid.fixtures.clone(),
        Vec::new(),
    )
    .unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "flags"
    ));

    let mut fixtures = valid.fixtures.clone();
    fixtures.retain(|case| case.feature != "eu-drop");
    let error = validate_data(valid.lexicon, valid.rules, fixtures, Vec::new()).unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::MissingFixtureCoverage(ref feature) if feature == "eu-drop"
    ));
}

#[test]
fn user_lexicon_toml_supports_replace_and_reports_semantic_lines() {
    let rules = load_data_dir(data_root()).unwrap().rules;
    let source = concat!(
        "[[predicate]]\n",
        "lemma = \"플러그인하다\"\n",
        "pos = \"verb\"\n",
        "alternation = \"Ha\"\n",
        "replace = true\n",
        "\n",
        "[[nominal]]\n",
        "surface = \"LLM\"\n",
    );
    let lexicon = parse_user_lexicon_toml("user.toml", source, &rules).unwrap();
    assert_eq!(lexicon.predicates[0].entry.lemma, "플러그인하다");
    assert!(lexicon.predicates[0].replace);
    assert_eq!(lexicon.nominals[0].entry.pos, DataFinePos::Nng);
    assert!(!lexicon.nominals[0].replace);

    let invalid = concat!(
        "[[predicate]]\n",
        "lemma = \"플러그인하\"\n",
        "pos = \"verb\"\n",
        "alternation = \"Ha\"\n",
    );
    let error = parse_user_lexicon_toml("user.toml", invalid, &rules).unwrap_err();
    assert_eq!(error.location.line, Some(2));
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidPredicateLemma(_)
    ));

    let invalid_second_record = concat!(
        "[[predicate]]\n",
        "lemma = \"걷다\"\n",
        "pos = \"verb\"\n",
        "alternation = \"Regular\"\n",
        "\n",
        "[[predicate]]\n",
        "lemma = \"듣다\"\n",
        "pos = \"not-a-predicate\"\n",
        "alternation = \"DToL\"\n",
    );
    let error = parse_user_lexicon_toml("user.toml", invalid_second_record, &rules).unwrap_err();
    assert_eq!(error.location.line, Some(8));
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "pos"
    ));
}

#[test]
fn user_lexicon_append_and_replace_preserve_duplicate_lemma_analyses() {
    let valid = load_data_dir(data_root()).unwrap();
    let append_source = concat!(
        "[[predicate]]\n",
        "lemma = \"걷다\"\n",
        "pos = \"verb\"\n",
        "alternation = \"Regular\"\n",
        "\n",
        "[[predicate]]\n",
        "lemma = \"걷다\"\n",
        "pos = \"verb\"\n",
        "alternation = \"DToL\"\n",
    );
    let user = parse_user_lexicon_toml("user.toml", append_source, &valid.rules).unwrap();
    let mut appended = valid.lexicon.clone();
    appended.apply_user_lexicon(user);
    assert_eq!(appended.predicate_analyses("걷다").count(), 4);

    let replace_source = append_source.replacen(
        "alternation = \"Regular\"",
        "alternation = \"Regular\"\nreplace = true",
        1,
    );
    let user = parse_user_lexicon_toml("user.toml", &replace_source, &valid.rules).unwrap();
    let mut replaced = valid.lexicon;
    replaced.apply_user_lexicon(user);
    let analyses = replaced.predicate_analyses("걷다").collect::<Vec<_>>();
    assert_eq!(analyses.len(), 2);
    assert!(
        analyses
            .iter()
            .any(|entry| entry.alternation == DataAlternation::Regular)
    );
    assert!(
        analyses
            .iter()
            .any(|entry| entry.alternation == DataAlternation::DToL)
    );
}

#[test]
fn rule_parser_rejects_duplicate_and_unknown_rule_ids() {
    let endings = read("rules/endings.toml");
    let alternations = read("rules/alternations.toml");
    let contractions = read("rules/contractions.toml");
    let derivations = read("rules/derivations.toml");
    let particles = format!(
        "{}\n[[particle]]\nid = \"particle.subject\"\nrole = \"case\"\nhosts = [\"nominal\"]\nforms = [\"이\", \"가\"]\nselection = \"final-pair\"\nnext = []\nterminal = true\n",
        read("rules/particles.toml")
    );
    let error = parse_rule_set(RuleSources {
        endings: &endings,
        alternations: &alternations,
        contractions: &contractions,
        derivations: &derivations,
        particles: &particles,
    })
    .unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::DuplicateRuleId(ref id) if id == "particle.subject"
    ));

    let endings = format!(
        "{}\n[[ending]]\nid = \"ending.extra\"\ncategory = \"final\"\ninitial = \"consonant\"\nforms = [\"요\"]\nnext = [\"ending.missing\"]\nterminal = true\n",
        read("rules/endings.toml")
    );
    let particles = read("rules/particles.toml");
    let error = parse_rule_set(RuleSources {
        endings: &endings,
        alternations: &alternations,
        contractions: &contractions,
        derivations: &derivations,
        particles: &particles,
    })
    .unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::UnknownRuleId(ref id) if id == "ending.missing"
    ));
    assert!(error.location.line.is_some());
}

#[test]
fn rule_parser_locates_non_nfc_forms_on_the_rule_id_line() {
    let endings = read("rules/endings.toml");
    let extra_rule = "\n[[ending]]\nid = \"ending.non-nfc\"\ncategory = \"final\"\ninitial = \"consonant\"\nforms = [\"\\u110B\\u116D\"]\nnext = []\nterminal = true\n";
    let error = parse_rule_set(RuleSources {
        endings: &format!("{endings}{extra_rule}"),
        alternations: &read("rules/alternations.toml"),
        contractions: &read("rules/contractions.toml"),
        derivations: &read("rules/derivations.toml"),
        particles: &read("rules/particles.toml"),
    })
    .unwrap_err();
    assert!(matches!(*error.kind, DataErrorKind::NonNfc { ref field, .. } if field == "forms"));
    assert_eq!(error.location.line, Some(endings.lines().count() + 3));
}

#[test]
fn rule_parser_rejects_unknown_features_and_nonterminal_leaves() {
    let endings = read("rules/endings.toml").replacen(
        "required = []",
        "required = [\"not-a-morphology-feature\"]",
        1,
    );
    let parse = |endings: &str| {
        parse_rule_set(RuleSources {
            endings,
            alternations: &read("rules/alternations.toml"),
            contractions: &read("rules/contractions.toml"),
            derivations: &read("rules/derivations.toml"),
            particles: &read("rules/particles.toml"),
        })
    };
    let error = parse(&endings).unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "required"
    ));
    assert!(error.location.line.is_some());

    let endings = format!(
        "{}\n[[ending]]\nid = \"ending.nonterminal-leaf\"\ncategory = \"final\"\ninitial = \"other\"\nforms = [\"테스트\"]\nrequired = []\nforbidden = []\nnext = []\nterminal = false\n",
        read("rules/endings.toml")
    );
    let error = parse(&endings).unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "terminal"
    ));
    assert!(error.location.line.is_some());
}

#[test]
fn nominal_particle_contraction_requires_a_nominal_host_particle() {
    let contractions = read("rules/contractions.toml").replacen(
        "right = \"는\"",
        "right = \"등록되지않은조사\"",
        1,
    );
    let error = parse_rule_set(RuleSources {
        endings: &read("rules/endings.toml"),
        alternations: &read("rules/alternations.toml"),
        contractions: &contractions,
        derivations: &read("rules/derivations.toml"),
        particles: &read("rules/particles.toml"),
    })
    .unwrap_err();

    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "right"
    ));
    assert!(error.location.line.is_some());
}

#[test]
fn particle_graph_rejects_cycles_without_rejecting_long_bounded_paths() {
    let particles = read("rules/particles.toml").replacen(
        concat!(
            "id = \"particle.additive\"\n",
            "role = \"auxiliary\"\n",
            "hosts = [\"nominal\", \"adverb\", \"predicate-ending\"]\n",
            "forms = [\"도\"]\n",
            "selection = \"literal\"\n",
            "next = []",
        ),
        concat!(
            "id = \"particle.additive\"\n",
            "role = \"auxiliary\"\n",
            "hosts = [\"nominal\", \"adverb\", \"predicate-ending\"]\n",
            "forms = [\"도\"]\n",
            "selection = \"literal\"\n",
            "next = [\"particle.limit.ggaji\"]",
        ),
        1,
    );
    let error = parse_rule_set(RuleSources {
        endings: &read("rules/endings.toml"),
        alternations: &read("rules/alternations.toml"),
        contractions: &read("rules/contractions.toml"),
        derivations: &read("rules/derivations.toml"),
        particles: &particles,
    })
    .unwrap_err();

    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue {
            ref field,
            ref reason,
            ..
        } if field == "continuation" && reason == "순환 전이는 허용하지 않습니다"
    ));
}

#[test]
fn first_nominal_particle_state_cannot_be_reached_from_another_particle() {
    let particles = read("rules/particles.toml").replacen(
        "next = [\"particle.contrast.keonyeong\"]",
        "next = [\"particle.only.nominal-initial\"]",
        1,
    );
    let error = parse_rule_set(RuleSources {
        endings: &read("rules/endings.toml"),
        alternations: &read("rules/alternations.toml"),
        contractions: &read("rules/contractions.toml"),
        derivations: &read("rules/derivations.toml"),
        particles: &particles,
    })
    .unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, ref reason, .. }
            if field == "next" && reason == "첫 체언 결합 상태는 다른 조사에서 시작할 수 없습니다"
    ));
}

#[test]
fn particle_lexicon_variants_must_match_their_rule_forms() {
    let valid = load_data_dir(data_root()).unwrap();
    let mut lexicon = valid.lexicon.clone();
    let subject = lexicon
        .particles
        .iter_mut()
        .find(|record| record.rule_id == "particle.subject")
        .unwrap();
    subject.variants = vec!["이".to_owned()];

    let error = validate_data(lexicon, valid.rules, valid.fixtures, Vec::new()).unwrap_err();
    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "variants"
    ));
}

#[test]
fn compact_pos_binary_round_trips_sorted_deduplicated_entries() {
    let csv = concat!(
        "사용자,1,1,1,NNG,*,T,사용자,*,*,*,*\n",
        "걷,1,1,1,VV,*,T,걷,*,*,*,*\n",
        "걷,1,1,1,VV,*,T,걷,*,*,*,*\n",
        "걷다,1,1,1,NNG,*,T,걷다,*,*,*,*\n",
    );
    let extraction = extract_mecab_ko_dic("test.csv", Cursor::new(csv)).unwrap();
    let input = extraction.into_pos_lexicon();
    let encoded = encode_pos_lexicon(&input).unwrap();
    let decoded = decode_pos_lexicon(&encoded).unwrap();
    assert_eq!(decoded.entries().len(), 3);
    assert_eq!(decoded.entries()[0].lemma, "걷다");
    assert_eq!(decoded.lookup("걷다").len(), 2);
    assert!(decoded.lookup("없다").is_empty());

    let mut corrupt = encoded;
    corrupt.push(0);
    assert!(matches!(
        *decode_pos_lexicon(&corrupt).unwrap_err().kind,
        DataErrorKind::Binary(_)
    ));
}

#[test]
fn mecab_extractor_preserves_predicate_pos_candidates() {
    let csv = concat!(
        "가,1,1,1,VV,*,F,가,*,*,*,*\n",
        "가까워,1,1,1,VV,*,F,가까워,*,*,*,*\n",
        "활용,1,1,1,VV,*,F,활용,Inflect,*,*,*\n",
        "사용자,1,1,1,NNG,*,T,사용자,*,*,*,*\n",
        "기호,1,1,1,SY,*,F,기호,*,*,*,*\n",
    );
    let extraction = extract_mecab_ko_dic("VV.csv", Cursor::new(csv)).unwrap();

    assert!(extraction.candidates().contains(&PosLexiconEntry {
        lemma: "가다".to_owned(),
        pos: DataFinePos::Vv,
    }));
    assert!(extraction.candidates().contains(&PosLexiconEntry {
        lemma: "가까워다".to_owned(),
        pos: DataFinePos::Vv,
    }));
    assert_eq!(extraction.skipped_analysis_rows, 1);
    assert_eq!(extraction.skipped_unsupported_pos, 1);
    assert_eq!(extraction.predicate_candidates, 2);

    let pos_lexicon = extraction.into_pos_lexicon();
    assert!(
        pos_lexicon
            .entries()
            .iter()
            .any(|entry| entry.lemma == "가다")
    );
    assert!(
        pos_lexicon
            .entries()
            .iter()
            .any(|entry| entry.lemma == "가까워다")
    );
    assert!(
        pos_lexicon
            .entries()
            .iter()
            .any(|entry| entry.lemma == "사용자")
    );
}

#[test]
fn corrected_stems_deduplicate_without_changing_other_tags() {
    let rows = concat!(
        "피곤하,2420,3577,1234,VV,*,F,피곤하,*,*,*,*\n",
        "피곤하,2420,3577,5678,VV,*,F,피곤하,*,*,*,*\n",
        "피곤하,1,1,0,NNP,*,F,피곤하,*,*,*,*\n",
        "재끼,2420,3577,4456,VV,*,F,재끼,*,*,*,*\n",
        "재끼,2421,3579,4511,VX,*,F,재끼,*,*,*,*\n",
        "기,1804,3571,6656,VA,*,F,기,*,*,*,*\n",
        "기,2420,3577,6534,VV,*,F,기,*,*,*,*\n",
    );
    let data = extract_mecab_ko_dic("source.csv", Cursor::new(rows)).unwrap();
    assert_eq!(data.duplicate_entries, 2);
    let binary = encode_pos_lexicon(&data.into_pos_lexicon()).unwrap();
    let decoded = decode_pos_lexicon(&binary).unwrap();
    for (lemma, pos) in [
        ("피곤하다", DataFinePos::Va),
        ("피곤하", DataFinePos::Nnp),
        ("재끼다", DataFinePos::Vx),
        ("기다", DataFinePos::Vv),
    ] {
        assert!(decoded.lookup_fine_pos(lemma).eq([pos]), "{lemma}");
    }
}

#[test]
fn mecab_extractor_does_not_promote_reviewed_inflected_aliases() {
    let csv = concat!(
        "지,1804,3571,8581,VA,*,F,지,*,*,*,*\n",
        "지,1804,3571,8581,VA,*,F,지,Inflect,VA,VA,질/VA/*\n",
        "질,1804,3572,6294,VA,*,T,질,*,*,*,*\n",
        "지,2420,3577,5935,VV,*,F,지,*,*,*,*\n",
        "지,2421,3579,4082,VX,*,F,지,*,*,*,*\n",
        "그,2420,3577,8137,VV,*,F,그,*,*,*,*\n",
        "그,2420,3577,8137,VV,*,F,그,Inflect,VV,VV,긋/VV/*\n",
        "그,1,1,0,NP,*,F,그,*,*,*,*\n",
        "긋,1,1,0,VV,*,T,긋,*,*,*,*\n",
        "그렇,2420,3578,7845,VV,*,T,그렇,*,*,*,*\n",
        "그렇,1,1,0,VA,*,T,그렇,*,*,*,*\n",
        "가,1,1,0,VV,*,F,가,*,*,*,*\n",
        "가,1,1,0,VV,*,F,가,Inflect,VV,VV,갈/VV/*\n",
    );
    let lexicon = extract_mecab_ko_dic("mecab-ko-dic.csv", Cursor::new(csv))
        .unwrap()
        .into_pos_lexicon();
    let decoded = decode_pos_lexicon(&encode_pos_lexicon(&lexicon).unwrap()).unwrap();

    assert!(
        decoded
            .lookup_fine_pos("지다")
            .eq([DataFinePos::Vv, DataFinePos::Vx])
    );
    assert!(decoded.lookup_fine_pos("질다").eq([DataFinePos::Va]));
    assert!(decoded.lookup("그다").is_empty());
    assert!(decoded.lookup_fine_pos("그").eq([DataFinePos::Np]));
    assert!(decoded.lookup_fine_pos("긋다").eq([DataFinePos::Vv]));
    assert!(decoded.lookup_fine_pos("그렇다").eq([DataFinePos::Va]));
    assert!(decoded.lookup_fine_pos("가다").eq([DataFinePos::Vv]));
}

#[test]
fn mecab_extractor_corrects_attested_verb_stems_and_keeps_homographs() {
    let csv = concat!(
        "늙,1804,3572,5494,VA,*,T,늙,*,*,*,*\n",
        "늙,2420,3578,3468,VV,*,T,늙,*,*,*,*\n",
        "듣,1804,3572,5702,VA,*,T,듣,*,*,*,*\n",
        "듣,2420,3578,3238,VV,*,T,듣,*,*,*,*\n",
        "웃,1804,3572,7042,VA,*,T,웃,*,*,*,*\n",
        "웃,2420,3578,4605,VV,*,T,웃,*,*,*,*\n",
        "읽,1804,3572,4967,VA,*,T,읽,*,*,*,*\n",
        "읽,2420,3578,2127,VV,*,T,읽,*,*,*,*\n",
        "적,1804,3572,3832,VA,*,T,적,*,*,*,*\n",
        "적,2420,3578,4880,VV,*,T,적,*,*,*,*\n",
        "익,1804,3572,6091,VA,*,T,익,*,*,*,*\n",
        "익,2420,3578,5768,VV,*,T,익,*,*,*,*\n",
    );
    let lexicon = extract_mecab_ko_dic("predicate.csv", Cursor::new(csv))
        .unwrap()
        .into_pos_lexicon();
    let decoded = decode_pos_lexicon(&encode_pos_lexicon(&lexicon).unwrap()).unwrap();

    for lemma in ["늙다", "듣다", "웃다", "읽다"] {
        assert!(
            decoded.lookup_fine_pos(lemma).eq([DataFinePos::Vv]),
            "{lemma}"
        );
    }
    for lemma in ["적다", "익다"] {
        let positions: Vec<_> = decoded.lookup_fine_pos(lemma).collect();
        assert_eq!(positions, [DataFinePos::Vv, DataFinePos::Va], "{lemma}");
    }
}

#[test]
fn mecab_extractor_rejects_contextual_copula_surfaces() {
    let csv = concat!(
        "이,1,1,1,VCP,*,F,이,*,*,*,*\n",
        "보이,1,1,1,VCP,*,F,보이,*,*,*,*\n",
        "아니,1,1,1,VCN,*,F,아니,*,*,*,*\n",
        "아닌,1,1,1,VCN,*,T,아닌,*,*,*,*\n",
    );
    let extraction = extract_mecab_ko_dic("copula.csv", Cursor::new(csv)).unwrap();

    assert_eq!(extraction.skipped_noncanonical_copula_rows, 2);
    assert_eq!(
        extraction.candidates(),
        &[
            PosLexiconEntry {
                lemma: "아니다".to_owned(),
                pos: DataFinePos::Vcn,
            },
            PosLexiconEntry {
                lemma: "이다".to_owned(),
                pos: DataFinePos::Vcp,
            },
        ]
    );
}

#[test]
fn mecab_morphology_extractor_preserves_context_and_surface_entries() {
    let csv = concat!(
        "이,11,12,-120,VCP,*,F,이,*,*,*,*\n",
        "보이,21,22,340,VCP,*,F,보이,Preanalysis,*,*,*\n",
        "걸어,31,32,450,VV,*,F,걷,Inflect,*,*,*\n",
        "기호,1,1,1,SY,*,F,기호,*,*,*,*\n",
    );
    let extraction = extract_mecab_morphology("morph.csv", Cursor::new(csv)).unwrap();

    assert_eq!(extraction.rows_read, 4);
    assert_eq!(extraction.skipped_unsupported_pos, 1);
    assert_eq!(extraction.entries().len(), 3);
    assert!(extraction.entries().iter().any(|entry| {
        entry.surface == "보이"
            && entry.pos == DataFinePos::Vcp
            && entry.left_id == 21
            && entry.right_id == 22
            && entry.word_cost == 340
    }));
    assert!(extraction.entries().iter().any(|entry| {
        entry.surface == "걸어"
            && entry.pos == DataFinePos::Vv
            && entry.left_id == 31
            && entry.right_id == 32
            && entry.word_cost == 450
    }));
}

#[test]
fn mecab_morphology_extractor_rejects_invalid_context_fields() {
    let csv = "사용자,left,1,1,NNG,*,T,사용자,*,*,*,*\n";
    let error = extract_mecab_morphology("morph.csv", Cursor::new(csv)).unwrap_err();

    assert!(matches!(
        *error.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "left_id"
    ));
}

#[test]
fn mecab_source_morphology_preserves_all_pos_and_analysis_fields() {
    let csv = concat!(
        "다,3,5,2700,EF,*,F,다,*,*,*,*\n",
        "인,2240,10,894,VCP+ETM,*,T,인,Inflect,VCP,ETM,이/VCP/*+ᆫ/ETM/*\n",
        "기호,1,1,1,SY,*,F,기호,*,*,*,*\n",
    );
    let extraction = extract_mecab_source_morphology("source.csv", Cursor::new(csv)).unwrap();

    assert_eq!(extraction.rows_read, 3);
    assert_eq!(extraction.entries().len(), 3);
    assert!(
        extraction.entries().iter().any(|entry| {
            entry.surface == "다" && entry.pos == "EF" && entry.word_cost == 2700
        })
    );
    assert!(extraction.entries().iter().any(|entry| {
        entry.surface == "인"
            && entry.pos == "VCP+ETM"
            && entry.analysis_type == "Inflect"
            && entry.start_pos == "VCP"
            && entry.end_pos == "ETM"
            && entry.expression == "이/VCP/*+ᆫ/ETM/*"
    }));
    assert!(extraction.entries().iter().any(|entry| entry.pos == "SY"));
}

#[test]
fn mecab_source_morphology_keeps_transliterated_place_names_atomic() {
    let csv = concat!(
        "콜로라도,1789,3552,5497,NNP,지명,F,콜로라도,Compound,*,*,콜로라/NNP/지명+도/NNG/*\n",
        "콜로라도주,1789,3541,5497,NNP,지명,F,콜로라도주,Preanalysis,NNP,NNG,콜로라도/NNP/지명+주/NNG/*\n",
        "강원도,1789,3552,3377,NNP,지명,F,강원도,Compound,*,*,강원/NNG/*+도/NNG/*\n",
    );
    let extraction = extract_mecab_source_morphology("Place.csv", Cursor::new(csv)).unwrap();
    assert_eq!(extraction.entries().len(), 3);
    assert!(extraction.entries().iter().any(|entry| {
        entry.surface == "콜로라도"
            && entry.pos == "NNP"
            && entry.analysis_type == "*"
            && entry.expression == "*"
            && entry.word_cost == 5497
    }));
    assert!(extraction.entries().iter().any(|entry| {
        entry.surface == "콜로라도주" && entry.expression == "콜로라도/NNP/지명+주/NNG/*"
    }));
    assert!(extraction.entries().iter().any(|entry| {
        entry.surface == "강원도" && entry.expression == "강원/NNG/*+도/NNG/*"
    }));
}

#[test]
fn mecab_source_morphology_corrects_the_aligned_sea_name_suffix() {
    let csv = concat!(
        "지중해,1789,3552,2402,NNP,지명,F,지중해,Compound,*,*,지중/NNG/*+해/NNG/*\n",
        "카리브해,1789,3541,5497,NNP,지명,F,카리브해,Preanalysis,NNP,NNG,카리브/NNP/지명+해/NNG/*\n",
        "카리브해,1789,3541,5497,NNP,지명,F,카리브해,Preanalysis,NNP,NNG,카리보/NNP/지명+해/NNG/*\n",
        "새해,1782,3537,5497,NNG,*,F,새해,Compound,*,*,새/MM/*+해/NNG/*\n",
        "김해평야,1789,3552,5497,NNP,지명,F,김해평야,Compound,*,*,김해/NNG/*+평야/NNG/장소\n",
    );
    let extraction = extract_mecab_source_morphology("source/Place.csv", Cursor::new(csv)).unwrap();
    let actual: Vec<_> = extraction
        .entries()
        .iter()
        .map(|entry| (entry.expression.as_str(), entry.end_pos.as_str()))
        .collect();
    assert_eq!(
        actual,
        [
            ("김해/NNG/*+평야/NNG/장소", "*"),
            ("새/MM/*+해/NNG/*", "*"),
            ("지중/NNG/*+해/XSN/*", "*"),
            ("카리보/NNP/지명+해/NNG/*", "NNG"),
            ("카리브/NNP/지명+해/XSN/*", "XSN"),
        ]
    );
}

#[test]
fn mecab_connection_matrix_preserves_unordered_costs() {
    let matrix = "2 3\n1 2 -7\n0 0 1\n1 0 5\n0 2 3\n0 1 -2\n1 1 4\n";
    let parsed = parse_mecab_connection_matrix("matrix.def", Cursor::new(matrix)).unwrap();

    assert_eq!(parsed.right_contexts(), 2);
    assert_eq!(parsed.left_contexts(), 3);
    assert_eq!(parsed.connection_cost(0, 1), Some(-2));
    assert_eq!(parsed.connection_cost(1, 2), Some(-7));
    assert_eq!(parsed.connection_cost(2, 0), None);
}

#[test]
fn mecab_connection_matrix_rejects_missing_and_duplicate_costs() {
    let missing =
        parse_mecab_connection_matrix("matrix.def", Cursor::new("1 2\n0 0 1\n")).unwrap_err();
    assert!(matches!(
        *missing.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "matrix_entries"
    ));

    let duplicate = parse_mecab_connection_matrix("matrix.def", Cursor::new("1 1\n0 0 1\n0 0 2\n"))
        .unwrap_err();
    assert!(matches!(
        *duplicate.kind,
        DataErrorKind::InvalidValue { ref field, .. } if field == "duplicate_context"
    ));
}

#[test]
fn individual_lexicon_sources_parse_with_repository_schema() {
    let (lexicon, warnings) = parse_lexicons(LexiconSources {
        predicates: &read("lexicon/predicates.tsv"),
        nominals: &read("lexicon/nominals.tsv"),
        modifiers: &read("lexicon/modifiers.tsv"),
        particles: &read("lexicon/particles.tsv"),
    })
    .unwrap();
    assert!(warnings.is_empty());
    assert!(!lexicon.predicates.is_empty());
    assert!(!lexicon.particles.is_empty());
}
