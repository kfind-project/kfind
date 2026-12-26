use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

use kfind_data::{
    MecabSourceMorphologyEntry, MorphologyExpressionAlignmentKind, align_morphology_expression,
    corrected_mecab_predicate_pos, decode_component_resource, encode_component_resource,
    extract_mecab_source_morphology, parse_sha256,
};

const COMPOUND_COMPONENT_CORRECTIONS: &[(&str, &str, &str)] =
    include!("../../../../data/rules/mecab-compound-component-corrections.rs");
const HAN_PREFIX_COMPOUNDS: &[&str] =
    include!("../../../../data/rules/nikl-han-prefix-compounds.rs");

const CALENDAR_UNIT_SUFFIXES: &[(&str, &[&str])] =
    include!("../../../../data/rules/nikl-calendar-unit-suffixes.rs");

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    if arguments.len() < 4 {
        return Err(
            "usage: kfind-data-build-component OUTPUT SOURCE_SHA256 RULE_SOURCE_DIRECTORY CSV..."
                .into(),
        );
    }
    let output = PathBuf::from(&arguments[0]);
    let source_sha256 = arguments[1]
        .to_str()
        .ok_or("SOURCE_SHA256 must be valid UTF-8")?;
    let source_digest = parse_sha256(source_sha256)?;
    let rule_source_dir = Path::new(&arguments[2]);
    let suffix_source =
        fs::read_to_string(rule_source_dir.join("stdict-nominal-suffix-components.tsv"))?;
    let suffixes = read_nominal_suffixes(&suffix_source)?;
    let source_paths = arguments[3..].iter().map(Path::new).collect::<Vec<_>>();
    let mut prefixes: HashMap<String, Option<String>> = HashMap::new();
    for path in &source_paths {
        if path.file_name().is_some_and(|name| {
            name == "stdict-nominal-prefix-components.csv"
                || name == "attested-nominal-compound-components.csv"
        }) {
            let extraction = extract_mecab_source_morphology(
                &path.display().to_string(),
                BufReader::new(File::open(path)?),
            )?;
            for entry in extraction.entries() {
                if let Some(prefix) = attested_nominal_prefix(entry) {
                    prefixes
                        .entry(entry.surface.clone())
                        .and_modify(|current| {
                            if current.as_deref() != Some(prefix) {
                                *current = None;
                            }
                        })
                        .or_insert_with(|| Some(prefix.to_owned()));
                }
            }
        }
    }
    let mut entries = Vec::new();
    let mut refined_compounds: HashMap<String, HashSet<String>> = HashMap::new();
    let mut refined_noun_suffixes = HashMap::new();
    let mut refined_noun_prefix_count = 0;
    for path in source_paths {
        let extraction = extract_mecab_source_morphology(
            &path.display().to_string(),
            BufReader::new(File::open(path)?),
        )?;
        let is_place_source = path.file_name().is_some_and(|name| name == "Place.csv");
        let is_dependent_source = path.file_name().is_some_and(|name| name == "NNB.csv");
        let is_noun_source = path.file_name().is_some_and(|name| name == "NNG.csv");
        let compound_bases = if is_noun_source {
            let bases = prefixes
                .iter()
                .filter_map(|(word, prefix)| word.strip_prefix(prefix.as_deref()?))
                .collect::<HashSet<_>>();
            extraction
                .entries()
                .iter()
                .filter(|entry| {
                    entry.pos == "NNG"
                        && entry.analysis_type == "Compound"
                        && bases.contains(entry.surface.as_str())
                })
                .map(|entry| (entry.surface.as_str(), entry.expression.as_str()))
                .collect::<HashSet<_>>()
        } else {
            HashSet::new()
        };
        for mut entry in extraction.entries().iter().cloned() {
            if is_dependent_source
                && entry.pos == "NNB"
                && entry.analysis_type == "*"
                && entry.expression == "*"
                && CALENDAR_UNIT_SUFFIXES
                    .iter()
                    .any(|&(suffix, _)| entry.surface == suffix)
            {
                // XSN.csv에 같은 접미사가 있으므로 중복된 의존 명사 행만 제외한다.
                continue;
            }
            // 표준국어대사전 457523. 수사에 -여가 붙을 때 접미사는 생략되지 않는다.
            if entry.pos == "NR+XSN"
                && entry.analysis_type == "Inflect"
                && entry.expression.strip_suffix("/NR/*+여/XSN/*") == Some(entry.surface.as_str())
            {
                entry.surface.push('여');
            }
            correct_adnominal_ending_pos(&mut entry);
            if !apply_source_predicate_pos(&mut entry) {
                continue;
            }
            if matches!(entry.pos.as_str(), "NNG" | "NNP") && entry.analysis_type == "Compound" {
                if entry.pos == "NNG"
                    && let Some(tail) = entry.expression.strip_prefix("한/NNG/*+")
                    && HAN_PREFIX_COMPOUNDS.contains(&entry.surface.as_str())
                {
                    entry.expression = format!("한/XPN/*+{tail}");
                } else if let Some(&(_, _, expression)) = COMPOUND_COMPONENT_CORRECTIONS
                    .iter()
                    .find(|&&(surface, source, _)| {
                        surface == entry.surface && source == entry.expression
                    })
                {
                    entry.expression = expression.to_owned();
                }
            }
            if entry.analysis_type == "RefinedCompound" {
                let alignment = align_morphology_expression(&entry.surface, &entry.expression);
                if !matches!(entry.pos.as_str(), "NNG" | "NNP")
                    || alignment.kind != MorphologyExpressionAlignmentKind::SpanAligned
                    || alignment.components.len() < 2
                {
                    return Err(
                        format!("invalid nominal compound refinement: {}", entry.surface).into(),
                    );
                }
                refined_compounds
                    .entry(entry.surface.clone())
                    .or_default()
                    .insert(entry.pos.clone());
                if entry.pos == "NNG"
                    && let Some(suffix) = alignment.components.last()
                    && suffix.pos == "XSN"
                    && refined_noun_suffixes
                        .insert(entry.surface.clone(), suffix.surface.to_owned())
                        .is_some_and(|previous| previous != suffix.surface)
                {
                    return Err(format!(
                        "conflicting nominal suffix refinement: {}",
                        entry.surface
                    )
                    .into());
                }
                entry.analysis_type = "Compound".to_owned();
            }
            if is_noun_source
                && let Some(Some(prefix)) = prefixes.get(&entry.surface)
                && apply_nominal_prefix(&mut entry, prefix, &suffixes, &compound_bases)
            {
                refined_noun_prefix_count += 1;
            }
            if let Some(&suffix) = suffixes.get(entry.surface.as_str()) {
                apply_nominal_suffix(&mut entry, suffix);
            }
            if is_place_source
                && entry.pos == "NNP"
                && entry.analysis_type == "Preanalysis"
                && entry.end_pos == "XSN"
                && let Some(host) = entry.expression.strip_suffix("+해/XSN/*")
                && let Some(name) = entry.surface.strip_suffix('해')
            {
                // 외래 지명 뒤의 해는 띄어 쓴다(외래어 표기법 제4장 제3절).
                entries.push(MecabSourceMorphologyEntry {
                    surface: format!("{name} 해"),
                    expression: format!("{host}+ /SP/*+해/XSN/*"),
                    ..entry.clone()
                });
            }
            entries.push(entry);
        }
    }
    entries.retain_mut(|entry| {
        if entry.analysis_type == "*"
            && entry.expression == "*"
            && refined_compounds
                .get(entry.surface.as_str())
                .is_some_and(|positions| positions.contains(entry.pos.as_str()))
        {
            return false;
        }
        // 정렬된 접미사 분절은 같은 범위의 기존 일반 명사 태그를 교정한다.
        if let Some(suffix) = refined_noun_suffixes.get(&entry.surface) {
            apply_nominal_suffix(entry, suffix);
        }
        true
    });
    let resource = encode_component_resource(source_digest, &entries)?;
    let decoded =
        decode_component_resource(&output.display().to_string(), resource, &source_digest)?;
    let stats = decoded.stats().clone();
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(&output, decoded.into_bytes())?;
    println!("path={}", output.display());
    println!("surfaces={}", stats.surface_count);
    println!("analyses={}", stats.analysis_count);
    println!("components={}", stats.component_count);
    println!("refined_noun_prefixes={refined_noun_prefix_count}");
    Ok(())
}

fn attested_nominal_prefix(entry: &MecabSourceMorphologyEntry) -> Option<&str> {
    if entry.pos != "XPN+XR" || entry.analysis_type != "Compound" {
        return None;
    }
    let alignment = align_morphology_expression(&entry.surface, &entry.expression);
    match alignment.components.as_slice() {
        [head, tail]
            if alignment.kind == MorphologyExpressionAlignmentKind::SpanAligned
                && head.pos == "XPN"
                && tail.pos == "XR" =>
        {
            Some(head.surface)
        }
        _ => None,
    }
}

fn invalid_eo_contraction(stem: &str, surface: &str) -> bool {
    // ㅣ + 어 may contract to ㅕ, not unchanged ㅣ. 러 + 어 does not yield 레.
    if surface == stem {
        return stem.nfd().last() == Some('ᅵ');
    }
    if let Some(base) = stem.strip_suffix("러")
        && surface.strip_suffix("레") == Some(base)
    {
        return true;
    }
    // Liaison of the second consonant of ㄺ is phonetic only.
    if let Some(before) = surface.strip_suffix("거") {
        let source = stem.nfd().collect::<String>();
        if let Some(base) = source.strip_suffix('ᆰ') {
            return before.nfd().eq(base.chars().chain(['ᆯ']));
        }
    }
    false
}

fn apply_source_predicate_pos(entry: &mut MecabSourceMorphologyEntry) -> bool {
    if entry.analysis_type == "Inflect"
        && entry.pos == "VV+EC"
        && let Some(stem) = entry.expression.strip_suffix("/VV/*+어/EC/*")
        && invalid_eo_contraction(stem, &entry.surface)
    {
        return false;
    }
    // The negative contraction contains an auxiliary between two endings.
    if entry.expression == "지/EC/*+않/VA/*+아/EF/*" && entry.pos == "EC+VA+EF" {
        entry.pos = "EC+VX+EF".into();
        entry.expression = "지/EC/*+않/VX/*+아/EF/*".into();
        return true;
    }
    if entry.analysis_type == "Inflect"
        && matches!(entry.start_pos.as_str(), "VV" | "VA")
        && let Some((stem, fields)) = entry.expression.split_once('/')
        && let Some((tag, tail)) = fields.split_once('/')
        && tag == entry.start_pos
        && entry.pos.split('+').next() == Some(tag)
        && let Some(replacement) = corrected_mecab_predicate_pos(stem, tag)
        && replacement != tag
    {
        // Present declarative -ㄴ다 cannot attach directly to an adjective.
        if replacement == "VA" && tail.starts_with("*+ᆫ다") {
            return false;
        }
        entry.pos.replace_range(..tag.len(), replacement);
        entry.start_pos = replacement.into();
        if !entry.pos.contains('+') {
            entry.end_pos = replacement.into();
        }
        entry.expression = format!("{stem}/{replacement}/{tail}");
        return true;
    }
    let Some(pos) = corrected_mecab_predicate_pos(&entry.surface, &entry.pos) else {
        return false;
    };
    if pos != entry.pos {
        let previous = entry
            .pos
            .split_once('+')
            .map_or(entry.pos.as_str(), |(first, _)| first);
        let replacement = pos.split_once('+').map_or(pos, |(first, _)| first);
        if entry.start_pos == previous {
            entry.start_pos = replacement.to_owned();
        }
        if let Some((stem, fields)) = entry.expression.split_once('/')
            && let Some((initial, tail)) = fields.split_once('/')
            && initial == previous
        {
            entry.expression = format!("{stem}/{replacement}/{tail}");
        }
        entry.pos = pos.to_owned();
    }
    true
}

fn correct_adnominal_ending_pos(entry: &mut MecabSourceMorphologyEntry) {
    // These adnominal endings cannot nominalize a predicate by themselves.
    // 국립국어원 온라인가나다 333403.
    let is_adnominal = |surface: &str| matches!(surface, "는" | "던" | "은" | "을");
    if entry.pos == "ETN" && entry.analysis_type == "*" && is_adnominal(&entry.surface) {
        entry.pos = "ETM".to_owned();
        return;
    }
    if entry.analysis_type != "Inflect" || entry.end_pos != "ETN" {
        return;
    }
    if let Some(pos_prefix) = entry.pos.strip_suffix("+ETN")
        && let Some((host, ending)) = entry.expression.rsplit_once('+')
        && let Some((surface, features)) = ending.split_once("/ETN/")
        && is_adnominal(surface)
    {
        entry.pos = format!("{pos_prefix}+ETM");
        entry.end_pos = "ETM".to_owned();
        entry.expression = format!("{host}+{surface}/ETM/{features}");
    }
}

fn apply_nominal_prefix(
    entry: &mut MecabSourceMorphologyEntry,
    prefix: &str,
    suffixes: &HashMap<&str, &str>,
    compound_bases: &HashSet<(&str, &str)>,
) -> bool {
    if entry.pos != "NNG" || entry.analysis_type != "Compound" {
        return false;
    }
    let alignment = align_morphology_expression(&entry.surface, &entry.expression);
    let [first, rest @ ..] = alignment.components.as_slice() else {
        return false;
    };
    if alignment.kind != MorphologyExpressionAlignmentKind::SpanAligned
        || first.surface != prefix
        || first.pos != "NNG"
        || !rest.iter().all(|part| part.pos == "NNG")
    {
        return false;
    }
    let Some((head, tail)) = entry.expression.split_once('+') else {
        return false;
    };
    let suffix = match rest {
        [_] => None,
        [_, last] => {
            let base = &entry.surface[prefix.len()..];
            match suffixes.get(base) {
                Some(&suffix) if last.surface == suffix => Some(suffix),
                None if compound_bases.contains(&(base, tail)) => None,
                _ => return false,
            }
        }
        _ => return false,
    };
    let Some((surface, feature)) = head.split_once("/NNG/") else {
        return false;
    };
    entry.expression = format!("{surface}/XPN/{feature}+{tail}");
    if entry.start_pos == "NNG" {
        entry.start_pos = "XPN".to_owned();
    }
    if let Some(suffix) = suffix {
        apply_nominal_suffix(entry, suffix);
    }
    true
}

fn read_nominal_suffixes(source: &str) -> Result<HashMap<&str, &str>, Box<dyn Error>> {
    let mut lines = source.lines();
    if lines.next() != Some("surface\tsuffix\tstdict_ids") {
        return Err("invalid nominal suffix source header".into());
    }
    let mut suffixes = HashMap::new();
    for line in lines {
        let mut columns = line.split('\t');
        let (Some(word), Some(suffix), Some(references), None) = (
            columns.next(),
            columns.next(),
            columns.next(),
            columns.next(),
        ) else {
            return Err("invalid nominal suffix source row".into());
        };
        if suffix.is_empty()
            || word.strip_suffix(suffix).is_none_or(str::is_empty)
            || !references
                .split('|')
                .all(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
            || suffixes.insert(word, suffix).is_some()
        {
            return Err("invalid nominal suffix source row".into());
        }
    }
    Ok(suffixes)
}

fn apply_nominal_suffix(entry: &mut MecabSourceMorphologyEntry, suffix: &str) {
    if entry.pos != "NNG" || entry.analysis_type != "Compound" {
        return;
    }
    let alignment = align_morphology_expression(&entry.surface, &entry.expression);
    if alignment.kind != MorphologyExpressionAlignmentKind::SpanAligned
        || !matches!(alignment.components.as_slice(), [_, .., last]
            if last.surface == suffix && last.pos == "NNG")
    {
        return;
    }
    let Some((head, tail)) = entry.expression.rsplit_once('+') else {
        return;
    };
    let Some((surface, feature)) = tail.split_once("/NNG/") else {
        return;
    };
    entry.expression = format!("{head}+{surface}/XSN/{feature}");
    if entry.end_pos == "NNG" {
        entry.end_pos = "XSN".to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eo_contraction_preserves_spelling_and_other_analyses() {
        for (stem, invalid, valid) in [
            ("그러", "그레", "그래"),
            ("이러", "이레", "이래"),
            ("얽", "얼거", "얽어"),
            ("읽", "일거", "읽어"),
            ("내리", "내리", "내려"),
            ("살피", "살피", "살피어"),
        ] {
            assert!(invalid_eo_contraction(stem, invalid));
            assert!(!invalid_eo_contraction(stem, valid));
        }
        assert!(!invalid_eo_contraction("건너", "건너"));
        assert!(!invalid_eo_contraction("설레", "설레"));
    }

    #[test]
    fn corrects_only_the_attested_stem_in_a_fused_analysis() {
        let mut row = MecabSourceMorphologyEntry {
            surface: "우울해질".into(),
            pos: "VV+EC+VX+ETM".into(),
            left_id: 2420,
            right_id: 10,
            word_cost: 1219,
            analysis_type: "Inflect".into(),
            start_pos: "VV".into(),
            end_pos: "ETM".into(),
            expression: "우울하/VV/*+아/EC/*+지/VX/*+ᆯ/ETM/*".into(),
        };
        assert!(apply_source_predicate_pos(&mut row));
        assert_eq!(row.pos, "VA+EC+VX+ETM");
        assert_eq!(row.start_pos, "VA");
        assert_eq!(row.end_pos, "ETM");
        assert_eq!(row.expression, "우울하/VA/*+아/EC/*+지/VX/*+ᆯ/ETM/*");
    }

    #[test]
    fn corrected_inflection_keeps_the_row_and_stem_tags_in_agreement() {
        let mut entry = MecabSourceMorphologyEntry {
            surface: "깨끗해".to_owned(),
            pos: "VV+EF".to_owned(),
            left_id: 2420,
            right_id: 5,
            word_cost: 1849,
            analysis_type: "Inflect".to_owned(),
            start_pos: "VV".to_owned(),
            end_pos: "EF".to_owned(),
            expression: "깨끗하/VV/*+ㅕ/EF/*".to_owned(),
        };
        assert!(apply_source_predicate_pos(&mut entry));
        assert_eq!(entry.pos, "VA+EF");
        assert_eq!(entry.start_pos, "VA");
        assert_eq!(entry.end_pos, "EF");
        assert_eq!(entry.expression, "깨끗하/VA/*+ㅕ/EF/*");
    }

    #[test]
    fn corrects_adnominal_tags_in_atomic_and_inflected_analyses() {
        let source = concat!(
            "는,195,12,6783,ETN,*,T,는,*,*,*,*\n",
            "던,195,12,5728,ETN,*,T,던,*,*,*,*\n",
            "은,195,12,5308,ETN,*,T,은,*,*,*,*\n",
            "을,195,12,5261,ETN,*,T,을,*,*,*,*\n",
            "기,195,11,1097,ETN,*,F,기,*,*,*,*\n",
            "음,195,12,3084,ETN,*,T,음,*,*,*,*\n",
            "는,588,1919,1047,JX,*,T,는,*,*,*,*\n",
            "무거운,1804,12,2711,VA+ETN,*,T,무거운,Inflect,VA,ETN,무겁/VA/*+은/ETN/*\n",
            "읽음,0,0,0,VV+ETN,*,T,읽음,Inflect,VV,ETN,읽/VV/*+음/ETN/*\n",
        );
        let extracted = extract_mecab_source_morphology("source.csv", source.as_bytes()).unwrap();
        for mut entry in extracted.entries().iter().cloned() {
            let before = entry.clone();
            correct_adnominal_ending_pos(&mut entry);
            match (before.surface.as_str(), before.pos.as_str()) {
                ("는" | "던" | "은" | "을", "ETN") => {
                    assert_eq!(
                        entry,
                        MecabSourceMorphologyEntry {
                            pos: "ETM".to_owned(),
                            ..before
                        }
                    );
                }
                ("무거운", "VA+ETN") => {
                    assert_eq!(
                        entry,
                        MecabSourceMorphologyEntry {
                            pos: "VA+ETM".to_owned(),
                            end_pos: "ETM".to_owned(),
                            expression: "무겁/VA/*+은/ETM/*".to_owned(),
                            ..before
                        }
                    );
                }
                _ => assert_eq!(entry, before),
            }
        }
    }

    #[test]
    fn a_prefix_and_a_derived_noun_require_both_boundaries() {
        let suffixes = HashMap::from([("흡연자", "자"), ("유권자", "자")]);
        for (word, prefix, expression, expected) in [
            (
                "비흡연자",
                "비",
                "비/NNG/*+흡연/NNG/행위+자/NNG/*",
                "비/XPN/*+흡연/NNG/행위+자/XSN/*",
            ),
            (
                "총유권자",
                "총",
                "총/NNG/*+유권/NNG/*+자/NNG/*",
                "총/XPN/*+유권/NNG/*+자/XSN/*",
            ),
        ] {
            let mut entry = MecabSourceMorphologyEntry {
                surface: word.to_owned(),
                pos: "NNG".to_owned(),
                left_id: 0,
                right_id: 0,
                word_cost: 0,
                analysis_type: "Compound".to_owned(),
                start_pos: "NNG".to_owned(),
                end_pos: "NNG".to_owned(),
                expression: expression.to_owned(),
            };
            let mut independent = entry.clone();
            assert!(!apply_nominal_prefix(
                &mut independent,
                prefix,
                &HashMap::new(),
                &HashSet::new()
            ));
            assert_eq!(independent, entry);
            assert!(apply_nominal_prefix(
                &mut entry,
                prefix,
                &suffixes,
                &HashSet::new()
            ));
            assert_eq!(entry.expression, expected);
            assert_eq!(entry.start_pos, "XPN");
            assert_eq!(entry.end_pos, "XSN");
        }
    }

    #[test]
    fn prefix_preserves_the_independent_compound_analysis() {
        let mut entry = MecabSourceMorphologyEntry {
            surface: "여주인공".to_owned(),
            pos: "NNG".to_owned(),
            left_id: 0,
            right_id: 0,
            word_cost: 0,
            analysis_type: "Compound".to_owned(),
            start_pos: "NNG".to_owned(),
            end_pos: "NNG".to_owned(),
            expression: "여/NNG/*+주인/NNG/*+공/NNG/*".to_owned(),
        };
        // 같은 표기라도 뒤 명사의 분절이 다르면 원래 분석을 보존한다.
        let other = HashSet::from([("주인공", "주/NNG/*+인공/NNG/*")]);
        let original = entry.clone();
        assert!(!apply_nominal_prefix(
            &mut entry,
            "여",
            &HashMap::new(),
            &other
        ));
        assert_eq!(entry, original);
        let bases = HashSet::from([("주인공", "주인/NNG/*+공/NNG/*")]);
        assert!(apply_nominal_prefix(
            &mut entry,
            "여",
            &HashMap::new(),
            &bases
        ));
        assert_eq!(entry.expression, "여/XPN/*+주인/NNG/*+공/NNG/*");
        assert_eq!(entry.start_pos, "XPN");
        assert_eq!(entry.end_pos, "NNG");
    }

    #[test]
    fn changes_only_the_source_aligned_first_noun_component() {
        let noun = MecabSourceMorphologyEntry {
            surface: "대법원".to_owned(),
            pos: "NNG".to_owned(),
            left_id: 0,
            right_id: 0,
            word_cost: 0,
            analysis_type: "Compound".to_owned(),
            start_pos: "NNG".to_owned(),
            end_pos: "NNG".to_owned(),
            expression: "대/NNG/*+법원/NNG/기관".to_owned(),
        };
        let mut corrected = noun.clone();
        assert!(apply_nominal_prefix(
            &mut corrected,
            "대",
            &HashMap::new(),
            &HashSet::new()
        ));
        assert_eq!(corrected.expression, "대/XPN/*+법원/NNG/기관");
        assert_eq!(corrected.start_pos, "XPN");
        assert_eq!(corrected.end_pos, "NNG");
        for mut entry in [
            MecabSourceMorphologyEntry {
                pos: "NNP".to_owned(),
                ..noun.clone()
            },
            MecabSourceMorphologyEntry {
                expression: "대법/NNG/*+원/NNG/*".to_owned(),
                ..noun.clone()
            },
            MecabSourceMorphologyEntry {
                expression: "대/NNG/*+법/NNG/*+원/NNG/*".to_owned(),
                ..noun
            },
        ] {
            let before = entry.clone();
            assert!(!apply_nominal_prefix(
                &mut entry,
                "대",
                &HashMap::new(),
                &HashSet::new()
            ));
            assert_eq!(entry, before);
        }
    }

    #[test]
    fn changes_only_the_attested_aligned_final_component() {
        let noun = MecabSourceMorphologyEntry {
            surface: "근로자".to_owned(),
            pos: "NNG".to_owned(),
            left_id: 0,
            right_id: 0,
            word_cost: 0,
            analysis_type: "Compound".to_owned(),
            start_pos: "NNG".to_owned(),
            end_pos: "NNG".to_owned(),
            expression: "근로/NNG/*+자/NNG/*".to_owned(),
        };
        let mut corrected = noun.clone();
        apply_nominal_suffix(&mut corrected, "자");
        assert_eq!(
            corrected,
            MecabSourceMorphologyEntry {
                end_pos: "XSN".to_owned(),
                expression: "근로/NNG/*+자/XSN/*".to_owned(),
                ..noun.clone()
            }
        );

        for mut entry in [
            MecabSourceMorphologyEntry {
                pos: "NNP".to_owned(),
                ..noun.clone()
            },
            MecabSourceMorphologyEntry {
                expression: "노동/NNG/*+자/NNG/*".to_owned(),
                ..noun.clone()
            },
            MecabSourceMorphologyEntry {
                expression: "근로/NNG/*+자/NNB/*".to_owned(),
                ..noun
            },
        ] {
            let original = entry.clone();
            apply_nominal_suffix(&mut entry, "자");
            assert_eq!(entry, original);
        }
    }
}
