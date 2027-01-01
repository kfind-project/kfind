use std::collections::BTreeSet;

use crate::tsv::parse_rows;
use crate::validation::{require_nfc, require_rule_id};
use crate::{DataError, DataErrorKind, DataWarning};

use super::{
    DataAlternation, DataFinePos, LexiconData, ModifierRecord, NominalRecord, ParticleRecord,
    PredicateDerivation, PredicateRecord, SurfaceOverride,
};

#[derive(Clone, Copy, Debug)]
pub struct LexiconSources<'a> {
    pub predicates: &'a str,
    pub nominals: &'a str,
    pub modifiers: &'a str,
    pub particles: &'a str,
}

pub fn parse_lexicons(
    sources: LexiconSources<'_>,
) -> Result<(LexiconData, Vec<DataWarning>), DataError> {
    let (predicates, mut warnings) =
        parse_predicates_tsv("data/lexicon/predicates.tsv", sources.predicates)?;
    let (nominals, nominal_warnings) =
        parse_nominals_tsv("data/lexicon/nominals.tsv", sources.nominals)?;
    warnings.extend(nominal_warnings);
    let (modifiers, modifier_warnings) =
        parse_modifiers_tsv("data/lexicon/modifiers.tsv", sources.modifiers)?;
    warnings.extend(modifier_warnings);
    let (particles, particle_warnings) =
        parse_particles_tsv("data/lexicon/particles.tsv", sources.particles)?;
    warnings.extend(particle_warnings);
    Ok((
        LexiconData {
            predicates,
            nominals,
            modifiers,
            particles,
        },
        warnings,
    ))
}

pub fn parse_predicates_tsv(
    source: &str,
    input: &str,
) -> Result<(Vec<PredicateRecord>, Vec<DataWarning>), DataError> {
    let has_derivations = input
        .lines()
        .next()
        .is_some_and(|header| header == "lemma\tpos\talternation\tflags\toverrides\tderivations");
    let columns = if has_derivations {
        &[
            "lemma",
            "pos",
            "alternation",
            "flags",
            "overrides",
            "derivations",
        ][..]
    } else {
        &["lemma", "pos", "alternation", "flags", "overrides"][..]
    };
    let parsed = parse_rows(source, input, columns)?;
    let count = parsed
        .rows
        .iter()
        .map(|row| match row.fields.as_slice() {
            [stems, "VV+VA", "Ha", "", "", ""] => 2 * stems.split(';').count(),
            _ => 1,
        })
        .sum();
    let mut records: Vec<PredicateRecord> = Vec::with_capacity(count);
    for row in parsed.rows {
        if let [stems, "VV+VA", "Ha", "", "", ""] = row.fields.as_slice() {
            for (index, stem) in stems.split(';').enumerate() {
                let lemma = format!("{stem}하다");
                if stem.is_empty()
                    || (index > 0 && records.last().is_some_and(|last| last.lemma >= lemma))
                {
                    return Err(invalid_value(
                        source,
                        row.line,
                        "lemma",
                        stem,
                        "어기가 비었거나 표제어 순서가 올바르지 않습니다",
                    ));
                }
                require_nfc(source, Some(row.line), "lemma", stem)?;
                for (pos, lemma) in [(DataFinePos::Vv, lemma.clone()), (DataFinePos::Va, lemma)] {
                    records.push(PredicateRecord {
                        lemma,
                        pos,
                        alternation: DataAlternation::Ha,
                        flags: BTreeSet::new(),
                        overrides: Vec::new(),
                        derivations: Vec::new(),
                    });
                }
            }
            continue;
        }
        let lemma = parse_nfc(source, row.line, "lemma", row.fields[0])?;
        if lemma.strip_suffix('다').is_none_or(str::is_empty) {
            return Err(DataError::line(
                source,
                row.line,
                DataErrorKind::InvalidPredicateLemma(lemma),
            ));
        }
        let pos = parse_pos(source, row.line, row.fields[1])?;
        if !pos.is_predicate() {
            return Err(invalid_value(
                source,
                row.line,
                "pos",
                row.fields[1],
                "predicate POS가 아닙니다",
            ));
        }
        let compact = row.fields[2] == "S" && has_derivations && row.fields[3].is_empty();
        let tag = if compact {
            let (surface, target) = (row.fields[4], row.fields[5]);
            if surface.is_empty() == target.is_empty()
                || surface.contains(';')
                || target.contains(';')
            {
                return Err(invalid_value(
                    source,
                    row.line,
                    "alternation",
                    "S",
                    "결과 하나가 필요합니다",
                ));
            }
            "SurfaceOnly"
        } else {
            row.fields[2]
        };
        let alternation = DataAlternation::parse(tag).ok_or_else(|| {
            invalid_value(
                source,
                row.line,
                "alternation",
                row.fields[2],
                "알려진 lexical alternation이 아닙니다",
            )
        })?;
        records.push(PredicateRecord {
            lemma,
            pos,
            alternation,
            flags: parse_flags(source, row.line, row.fields[3])?,
            overrides: parse_overrides(
                source,
                row.line,
                row.fields[4],
                Some(alternation),
                compact,
            )?,
            derivations: if has_derivations {
                parse_derivations(source, row.line, row.fields[5], alternation, compact)?
            } else {
                Vec::new()
            },
        });
    }
    Ok((records, parsed.warnings))
}

fn parse_derivations(
    source: &str,
    line: usize,
    value: &str,
    alternation: DataAlternation,
    compact: bool,
) -> Result<Vec<PredicateDerivation>, DataError> {
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    for item in value.split(';').filter(|item| !item.is_empty()) {
        let Some((rule_id, target_lemma)) = item.split_once('=') else {
            return Err(invalid_value(
                source,
                line,
                "derivations",
                item,
                "`rule.id=target-lemma` 형식이어야 합니다",
            ));
        };
        let rule_id = match (alternation, rule_id) {
            (_, "v") if compact => super::DICTIONARY_VOICE_DERIVATION_RULE_ID,
            _ if compact => {
                return Err(invalid_value(
                    source,
                    line,
                    "derivations",
                    item,
                    "잘못된 파생 태그입니다",
                ));
            }
            (DataAlternation::SurfaceOnly, "voice") => super::DICTIONARY_VOICE_DERIVATION_RULE_ID,
            _ => rule_id,
        };
        require_rule_id(source, rule_id)?;
        require_nfc(source, Some(line), "derivation target lemma", target_lemma)?;
        if target_lemma.strip_suffix('다').is_none_or(str::is_empty) {
            return Err(invalid_value(
                source,
                line,
                "derivations",
                item,
                "target lemma는 `다`로 끝나는 용언 기본형이어야 합니다",
            ));
        }
        if seen.insert((rule_id, target_lemma)) {
            records.push(PredicateDerivation {
                rule_id: rule_id.to_owned(),
                target_lemma: target_lemma.to_owned(),
            });
        }
    }
    Ok(records)
}

pub fn parse_nominals_tsv(
    source: &str,
    input: &str,
) -> Result<(Vec<NominalRecord>, Vec<DataWarning>), DataError> {
    let parsed = parse_rows(source, input, &["lemma", "pos", "flags", "overrides"])?;
    let mut records = Vec::with_capacity(parsed.rows.len());
    for row in parsed.rows {
        let pos = parse_pos(source, row.line, row.fields[1])?;
        if !pos.is_nominal() {
            return Err(invalid_value(
                source,
                row.line,
                "pos",
                row.fields[1],
                "nominal POS가 아닙니다",
            ));
        }
        records.push(NominalRecord {
            lemma: parse_nfc(source, row.line, "lemma", row.fields[0])?,
            pos,
            flags: parse_flags(source, row.line, row.fields[2])?,
            overrides: parse_overrides(source, row.line, row.fields[3], None, false)?,
        });
    }
    Ok((records, parsed.warnings))
}

pub fn parse_modifiers_tsv(
    source: &str,
    input: &str,
) -> Result<(Vec<ModifierRecord>, Vec<DataWarning>), DataError> {
    let parsed = parse_rows(source, input, &["lemma", "pos", "flags"])?;
    let mut records = Vec::with_capacity(parsed.rows.len());
    for row in parsed.rows {
        let pos = parse_pos(source, row.line, row.fields[1])?;
        if !pos.is_modifier() {
            return Err(invalid_value(
                source,
                row.line,
                "pos",
                row.fields[1],
                "modifier POS가 아닙니다",
            ));
        }
        records.push(ModifierRecord {
            lemma: parse_nfc(source, row.line, "lemma", row.fields[0])?,
            pos,
            flags: parse_flags(source, row.line, row.fields[2])?,
        });
    }
    Ok((records, parsed.warnings))
}

pub fn parse_particles_tsv(
    source: &str,
    input: &str,
) -> Result<(Vec<ParticleRecord>, Vec<DataWarning>), DataError> {
    let parsed = parse_rows(
        source,
        input,
        &["lemma", "pos", "rule_id", "variants", "flags"],
    )?;
    let mut records = Vec::with_capacity(parsed.rows.len());
    for row in parsed.rows {
        let pos = parse_pos(source, row.line, row.fields[1])?;
        if !pos.is_particle() {
            return Err(invalid_value(
                source,
                row.line,
                "pos",
                row.fields[1],
                "particle POS가 아닙니다",
            ));
        }
        require_rule_id(source, row.fields[2])?;
        let variants = parse_nfc_list(source, row.line, "variants", row.fields[3], '|')?;
        if variants.is_empty() {
            return Err(invalid_value(
                source,
                row.line,
                "variants",
                row.fields[3],
                "하나 이상의 표면형이 필요합니다",
            ));
        }
        records.push(ParticleRecord {
            lemma: parse_nfc(source, row.line, "lemma", row.fields[0])?,
            pos,
            rule_id: row.fields[2].to_owned(),
            variants,
            flags: parse_flags(source, row.line, row.fields[4])?,
        });
    }
    Ok((records, parsed.warnings))
}

fn parse_pos(source: &str, line: usize, value: &str) -> Result<DataFinePos, DataError> {
    DataFinePos::parse(value)
        .ok_or_else(|| invalid_value(source, line, "pos", value, "지원하는 세부 품사가 아닙니다"))
}

fn parse_flags(source: &str, line: usize, value: &str) -> Result<BTreeSet<String>, DataError> {
    let flags = value
        .split('|')
        .filter(|flag| !flag.is_empty())
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    for flag in &flags {
        if !flag
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(invalid_value(
                source,
                line,
                "flags",
                flag,
                "대문자 ASCII identifier여야 합니다",
            ));
        }
    }
    Ok(flags)
}

fn parse_overrides(
    source: &str,
    line: usize,
    value: &str,
    alternation: Option<DataAlternation>,
    compact: bool,
) -> Result<Vec<SurfaceOverride>, DataError> {
    let mut records = Vec::new();
    let mut seen = std::collections::BTreeMap::<&str, &str>::new();
    for item in value.split(';').filter(|item| !item.is_empty()) {
        let Some((rule_id, surface)) = item.split_once('=') else {
            return Err(invalid_value(
                source,
                line,
                "overrides",
                item,
                "`rule.id=surface` 형식이어야 합니다",
            ));
        };
        let rule_id = match (alternation, rule_id) {
            (_, "c") if compact => super::DICTIONARY_CONJUGATION_RULE_ID,
            (_, "i") if compact => super::DICTIONARY_ADVERBIAL_I_RULE_ID,
            (_, "a") if compact => super::DICTIONARY_RELATED_ADVERB_RULE_ID,
            (_, "n") if compact => super::DICTIONARY_RELATED_NOMINAL_RULE_ID,
            _ if compact => {
                return Err(invalid_value(
                    source,
                    line,
                    "overrides",
                    item,
                    "잘못된 표면형 태그입니다",
                ));
            }
            (Some(DataAlternation::SurfaceOnly), "adverb") => {
                super::DICTIONARY_RELATED_ADVERB_RULE_ID
            }
            _ => rule_id,
        };
        require_rule_id(source, rule_id)?;
        require_nfc(source, Some(line), "override surface", surface)?;
        if surface.is_empty() {
            return Err(invalid_value(
                source,
                line,
                "overrides",
                item,
                "surface가 비어 있습니다",
            ));
        }
        if let Some(first) = seen.insert(rule_id, surface) {
            if first != surface {
                return Err(DataError::line(
                    source,
                    line,
                    DataErrorKind::OverrideConflict {
                        lemma: "현재 행".to_owned(),
                        rule_id: rule_id.to_owned(),
                        first: first.to_owned(),
                        second: surface.to_owned(),
                    },
                ));
            }
            continue;
        }
        records.push(SurfaceOverride {
            rule_id: rule_id.to_owned(),
            surface: surface.to_owned(),
        });
    }
    Ok(records)
}

fn parse_nfc_list(
    source: &str,
    line: usize,
    field: &str,
    value: &str,
    separator: char,
) -> Result<Vec<String>, DataError> {
    value
        .split(separator)
        .filter(|entry| !entry.is_empty())
        .map(|entry| parse_nfc(source, line, field, entry))
        .collect()
}

fn parse_nfc(source: &str, line: usize, field: &str, value: &str) -> Result<String, DataError> {
    require_nfc(source, Some(line), field, value)?;
    if value.is_empty() {
        return Err(invalid_value(source, line, field, value, "비어 있습니다"));
    }
    Ok(value.to_owned())
}

fn invalid_value(source: &str, line: usize, field: &str, value: &str, reason: &str) -> DataError {
    DataError::line(
        source,
        line,
        DataErrorKind::InvalidValue {
            field: field.to_owned(),
            value: value.to_owned(),
            reason: reason.to_owned(),
        },
    )
}
