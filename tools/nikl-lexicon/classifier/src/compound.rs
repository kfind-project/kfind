use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::{collect_candidates, parse_source_records};
use kfind_data::{COMPONENT_RESOURCE_SOURCE_DIGEST, ComponentPos, decode_component_resource};
use kfind_morph::{
    ContinuationState, LexicalAlternation, PredicateEntry, PredicatePos,
    generate_predicate_branches, verify_predicate_continuation,
};

pub fn write_forms(dir: &Path, resource: &Path) -> Result<(), Box<dyn Error>> {
    let component = decode_component_resource(
        "component",
        fs::read(resource)?,
        &COMPONENT_RESOURCE_SOURCE_DIGEST,
    )?;
    let mut supported = BufWriter::new(fs::File::create(dir.join("whole-vv.tsv"))?);
    writeln!(supported, "lemma")?;
    let records = parse_source_records(&fs::read_to_string(dir.join("records.tsv"))?)?;
    let mut classes = BTreeMap::<_, BTreeSet<_>>::new();
    for key in collect_candidates(&records).into_keys() {
        classes
            .entry(key.lemma)
            .or_default()
            .insert(key.classification);
    }
    let input = fs::read_to_string(dir.join("evidence.tsv"))?;
    let lemmas: BTreeSet<_> = input
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t').map(|(lemma, _)| lemma))
        .filter(|lemma| lemma.len() > 3 && lemma.chars().all(|c| ('가'..='힣').contains(&c)))
        .collect();
    let mut out = BufWriter::new(fs::File::create(dir.join("forms.tsv"))?);
    let mut complete = BufWriter::new(fs::File::create(dir.join("complete.tsv"))?);
    writeln!(complete, "lemma\tclass\tstate\tsurface")?;
    writeln!(out, "lemma\tclass\tstate\tsurface\trules")?;
    for lemma in lemmas {
        let stem = lemma.strip_suffix('다').ok_or("missing predicate suffix")?;
        let mut matched = false;
        component.common_prefix_positions(stem.as_bytes(), |len, pos| {
            matched |= len == stem.len() && pos == [ComponentPos::VV];
        });
        if matched {
            writeln!(supported, "{lemma}")?;
        }
        let mut entries = Vec::new();
        if let Some(options) = classes.get(lemma) {
            for class in options {
                let mut entry =
                    PredicateEntry::new(lemma, PredicatePos::Verb, class.lexical_alternation());
                entry.flags = class.predicate_flags();
                entries.push((class.name(), entry));
            }
        } else {
            let alt = if lemma.ends_with("하다") {
                LexicalAlternation::Ha
            } else {
                LexicalAlternation::Regular
            };
            entries.push((
                "inferred",
                PredicateEntry::new(lemma, PredicatePos::Verb, alt),
            ));
        }
        let mut rows = BTreeSet::new();
        for (class, entry) in entries {
            let mut verified = BTreeSet::new();
            for form in generate_predicate_branches(&entry)? {
                if !form
                    .rule_path
                    .iter()
                    .any(|rule| rule.as_str() == "ending.honorific")
                {
                    let surface = form.anchor.as_ref();
                    match form.continuation {
                        ContinuationState::Past => {
                            if verify_predicate_continuation(
                                form.continuation,
                                form.pos,
                                surface,
                                "다",
                            )
                            .is_some_and(|m| m.token_end == surface.len() + "다".len())
                            {
                                verified.insert(("past", format!("{surface}다")));
                            }
                        }
                        ContinuationState::AOrEo => {
                            verified.insert(("link", surface.to_owned()));
                        }
                        _ if surface == lemma => {
                            verified.insert(("base", surface.to_owned()));
                        }
                        _ if form
                            .rule_path
                            .iter()
                            .any(|rule| rule.as_str() == "ending.present-adnominal") =>
                        {
                            verified.insert(("modifier", surface.to_owned()));
                        }
                        _ => {}
                    }
                }
                if matches!(
                    form.continuation,
                    ContinuationState::AOrEo | ContinuationState::Past
                ) {
                    let path = form
                        .rule_path
                        .iter()
                        .map(|r| r.as_str())
                        .collect::<Vec<_>>()
                        .join("+");
                    rows.insert(format!(
                        "{lemma}\t{class}\t{:?}\t{}\t{path}",
                        form.continuation, form.anchor
                    ));
                }
            }
            for (state, surface) in verified {
                writeln!(complete, "{lemma}\t{class}\t{state}\t{surface}")?;
            }
        }
        for row in rows {
            writeln!(out, "{row}")?;
        }
    }
    out.flush()?;
    complete.flush()?;
    supported.flush()?;
    Ok(())
}
