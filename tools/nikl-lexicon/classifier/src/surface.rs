use std::collections::{BTreeMap, BTreeSet};

use kfind_data::{DataAlternation, DerivationRule, PredicateRecord};
use kfind_morph::{
    LexicalAlternation, PredicateEntry, PredicateFlags, PredicatePos, generate_predicate_branches,
    verify_predicate_continuation,
};

use crate::model::{CandidateKey, CoreEntries, Evidence, SourceRecord};
use crate::output::{CandidateStatus, candidate_status};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SurfaceKind {
    Conjugation,
    AttestedAdverbial,
    RelatedAdverb,
    RelatedNominal,
}

impl SurfaceKind {
    pub const fn override_key(self) -> &'static str {
        match self {
            Self::Conjugation => "c",
            Self::AttestedAdverbial => "i",
            Self::RelatedAdverb => "a",
            Self::RelatedNominal => "n",
        }
    }

    pub const fn status(self) -> &'static str {
        match self {
            Self::Conjugation => "dictionary-conjugation",
            Self::AttestedAdverbial => "dictionary-adverbial-i",
            Self::RelatedAdverb => "dictionary-related-adverb",
            Self::RelatedNominal => "dictionary-related-nominal",
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SurfaceKey {
    pub lemma: String,
    pub pos: String,
    pub surface: String,
    pub kind: SurfaceKind,
}

#[derive(Clone, Debug)]
pub struct SurfaceCandidate {
    pub key: SurfaceKey,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PredicateDerivationKey {
    pub lemma: String,
    pub pos: String,
    pub target_lemma: String,
}

#[derive(Clone, Debug)]
pub struct PredicateDerivationCandidate {
    pub key: PredicateDerivationKey,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, Default)]
pub struct SurfaceCollection {
    pub homographic_ha: Vec<(String, String, Evidence)>,
    pub candidates: Vec<SurfaceCandidate>,
    pub predicate_derivations: Vec<PredicateDerivationCandidate>,
    pub agreed_conjugation_count: usize,
    pub generated_conjugation_count: usize,
    pub agreed_adverbial_i_count: usize,
    pub related_adverb_count: usize,
    pub surface_related_adverb_count: usize,
    pub related_voice_derivation_count: usize,
}

// 자동 질의는 사전 분석이 있으면 생산적 동사 규칙을 호출하지 않는다.
// 두 사전 모두에 두 품사가 있는 경우에만 빠진 분석을 함께 보강한다.
fn homographic_ha(
    general: &BTreeMap<(String, String, String), BTreeSet<String>>,
    core: &CoreEntries,
) -> Vec<(String, String, Evidence)> {
    let mut output = Vec::new();
    let known: BTreeSet<_> = core.iter().map(|(lemma, pos, _, _)| (lemma, pos)).collect();
    for (source, lemma, pos) in general.keys() {
        if source != "krdict" || pos != "VA" || !lemma.ends_with("하다") {
            continue;
        }
        let pair = ["VV", "VA"].map(|tag| {
            let mut evidence = Evidence::default();
            for name in ["krdict", "stdict", "opendict"] {
                if let Some(ids) = general.get(&(name.into(), lemma.clone(), tag.into())) {
                    evidence.source_ids.insert(name.into(), ids.clone());
                }
            }
            (tag.to_owned(), evidence)
        });
        if pair
            .iter()
            .all(|(_, evidence)| evidence.has_required_sources())
        {
            for (tag, evidence) in pair {
                if !known.contains(&(lemma, &tag)) {
                    output.push((lemma.clone(), tag, evidence));
                }
            }
        }
    }
    output
}

pub fn collect_surfaces(
    records: &[SourceRecord],
    core_records: &[PredicateRecord],
    candidates: &BTreeMap<CandidateKey, Evidence>,
    core: &CoreEntries,
    derivations: &[DerivationRule],
) -> SurfaceCollection {
    let mut conjugations = BTreeMap::<SurfaceKey, Evidence>::new();
    let mut attested_adverbials = BTreeMap::<SurfaceKey, Evidence>::new();
    let mut related_adverbs = BTreeMap::<SurfaceKey, Evidence>::new();
    let mut related_nominals = BTreeMap::<SurfaceKey, Evidence>::new();
    let general_predicates = records
        .iter()
        .filter(|record| record.lexical_status == "일반어")
        .fold(
            BTreeMap::<(String, String, String), BTreeSet<String>>::new(),
            |mut output, record| {
                output
                    .entry((
                        record.source.clone(),
                        record.lemma.clone(),
                        record.pos.clone(),
                    ))
                    .or_default()
                    .insert(record.source_id.clone());
                output
            },
        );
    let mut predicate_derivations = BTreeMap::<PredicateDerivationKey, Evidence>::new();
    for record in records {
        if record.lexical_status != "일반어" || predicate_pos(&record.pos).is_none() {
            continue;
        }
        if matches!(record.source.as_str(), "krdict" | "stdict") {
            for surface in &record.conjugations {
                conjugations
                    .entry(SurfaceKey {
                        lemma: record.lemma.clone(),
                        pos: record.pos.clone(),
                        surface: surface.clone(),
                        kind: SurfaceKind::Conjugation,
                    })
                    .or_default()
                    .add(&record.source, &record.source_id);
            }
        }
        if record.source == "stdict" {
            for (surface, targets) in &record.related_nominals {
                let evidence = related_nominals
                    .entry(SurfaceKey {
                        lemma: record.lemma.clone(),
                        pos: record.pos.clone(),
                        surface: surface.clone(),
                        kind: SurfaceKind::RelatedNominal,
                    })
                    .or_default();
                for target in targets {
                    evidence.add(&record.source, &format!("{}>{target}", record.source_id));
                }
            }
        }
        if record.source == "krdict" {
            for surface in &record.related_adverbs {
                related_adverbs
                    .entry(SurfaceKey {
                        lemma: record.lemma.clone(),
                        pos: record.pos.clone(),
                        surface: surface.clone(),
                        kind: SurfaceKind::RelatedAdverb,
                    })
                    .or_default()
                    .add(&record.source, &record.source_id);
            }
            for (target_lemma, target_ids) in &record.related_voice_derivations {
                let evidence = predicate_derivations
                    .entry(PredicateDerivationKey {
                        lemma: record.lemma.clone(),
                        pos: record.pos.clone(),
                        target_lemma: target_lemma.clone(),
                    })
                    .or_default();
                for target_id in target_ids {
                    evidence.add(&record.source, &format!("{}>{target_id}", record.source_id));
                }
                for source in ["stdict", "opendict"] {
                    let source_ids = general_predicates.get(&(
                        source.to_owned(),
                        record.lemma.clone(),
                        record.pos.clone(),
                    ));
                    let target_ids = general_predicates.get(&(
                        source.to_owned(),
                        target_lemma.clone(),
                        "VV".to_owned(),
                    ));
                    if let (Some(source_ids), Some(target_ids)) = (source_ids, target_ids) {
                        for source_id in source_ids {
                            evidence.add(source, &format!("source:{source_id}"));
                        }
                        for target_id in target_ids {
                            evidence.add(source, &format!("target:{target_id}"));
                        }
                    }
                }
            }
        }
        for (surface, target_ids) in &record.attested_adverbials {
            let evidence = attested_adverbials
                .entry(SurfaceKey {
                    lemma: record.lemma.clone(),
                    pos: record.pos.clone(),
                    surface: surface.clone(),
                    kind: SurfaceKind::AttestedAdverbial,
                })
                .or_default();
            for target_id in target_ids {
                evidence.add(&record.source, &format!("{}>{target_id}", record.source_id));
            }
        }
    }

    conjugations.retain(|_, evidence| evidence.has_required_sources());
    disambiguate_present_adnominals(&mut conjugations, records);
    // 결과 ID를 복원한 부사형의 양쪽 등재 번호를 남긴다. 동형 표제어의
    // 모든 뜻 조합이 서로 파생된다는 주장을 피하기 위해 양끝을 따로 기록한다.
    for (key, proof) in &mut related_adverbs {
        let Some(attested) = attested_adverbials.get(&SurfaceKey {
            kind: SurfaceKind::AttestedAdverbial,
            ..key.clone()
        }) else {
            continue;
        };
        if attested.source_ids.contains_key("krdict")
            || !attested.source_ids.contains_key("stdict")
            || !attested.source_ids.contains_key("opendict")
        {
            continue;
        }
        for (source, links) in &attested.source_ids {
            for link in links {
                if let Some((base, target)) = link.split_once('>') {
                    proof.add(source, &format!("source:{base}"));
                    proof.add(source, &format!("target:{target}"));
                }
            }
        }
    }
    attested_adverbials.retain(|_, evidence| evidence.has_required_sources());
    predicate_derivations.retain(|_, evidence| evidence.has_required_sources());
    for key in attested_adverbials.keys() {
        related_adverbs.remove(&SurfaceKey {
            lemma: key.lemma.clone(),
            pos: key.pos.clone(),
            surface: key.surface.clone(),
            kind: SurfaceKind::RelatedAdverb,
        });
    }
    let dictionary_keys = conjugations
        .keys()
        .map(|key| (key.lemma.clone(), key.pos.clone()))
        .collect::<BTreeSet<_>>();
    let analyses = runtime_predicates(
        core_records,
        candidates,
        core,
        derivations,
        &dictionary_keys,
    );
    let mut generated_conjugation_count = 0;
    let mut output = Vec::new();
    for (key, evidence) in &conjugations {
        // This record attests the adjective's lemma and its admission of present -는.
        // The classifier can test generation with a synthesized lemma, without the full POS lexicon.
        let adjective_present_adnominal = key.pos == "VA"
            && key
                .surface
                .strip_suffix('는')
                .is_some_and(|stem| key.lemma.strip_suffix('다') == Some(stem));
        let entries = analyses.get(&(key.lemma.clone(), key.pos.clone()));
        // ‘와’만으로는 다음 모음이 오인지 우인지 결정되지 않는다.
        // 두 사전에서 오 교체를 확인한 진단형의 출처를 유지한다.
        let attested_o = key.surface.ends_with("오니")
            && entries.is_some_and(|entries| {
                entries
                    .iter()
                    .any(|entry| entry.alternation == LexicalAlternation::BToWa)
            });
        let generated = !adjective_present_adnominal
            && !attested_o
            && entries
                .is_some_and(|entries| entries.iter().any(|entry| generates(entry, &key.surface)));
        if generated {
            generated_conjugation_count += 1;
        } else {
            output.push(SurfaceCandidate {
                key: key.clone(),
                evidence: evidence.clone(),
            });
        }
    }
    output.extend(
        attested_adverbials
            .iter()
            .map(|(key, evidence)| SurfaceCandidate {
                key: key.clone(),
                evidence: evidence.clone(),
            }),
    );
    let surface_related_adverb_count = related_adverbs.len();
    output.extend(
        related_adverbs
            .into_iter()
            .map(|(key, evidence)| SurfaceCandidate { key, evidence }),
    );
    output.extend(
        related_nominals
            .into_iter()
            .map(|(key, evidence)| SurfaceCandidate { key, evidence }),
    );
    output.sort_by(|left, right| left.key.cmp(&right.key));
    let predicate_derivations = predicate_derivations
        .into_iter()
        .map(|(key, evidence)| PredicateDerivationCandidate { key, evidence })
        .collect();
    SurfaceCollection {
        homographic_ha: homographic_ha(&general_predicates, core),
        candidates: output,
        predicate_derivations,
        agreed_conjugation_count: conjugations.len(),
        generated_conjugation_count,
        agreed_adverbial_i_count: attested_adverbials.len(),
        related_adverb_count: records
            .iter()
            .filter(|record| record.source == "krdict")
            .map(|record| record.related_adverbs.len())
            .sum(),
        surface_related_adverb_count,
        related_voice_derivation_count: records
            .iter()
            .filter(|record| record.source == "krdict")
            .map(|record| record.related_voice_derivations.len())
            .sum(),
    }
}

// 표준국어대사전 -는03(407005)은 일반 형용사의 어간에 직접 붙지 않는다.
// 단어 공통 활용이 두 품사에 함께 들어왔을 때 우리말샘의 품사별 활용을 대조한다.
fn disambiguate_present_adnominals(
    conjugations: &mut BTreeMap<SurfaceKey, Evidence>,
    records: &[SourceRecord],
) {
    #[derive(Default)]
    struct Attestation {
        verb_neun: bool,
        adjective_forms: bool,
        adjective_neun: bool,
    }
    let mut shared = BTreeMap::new();
    for (key, adjective) in conjugations.iter() {
        if key.pos != "VA"
            || ["있다", "없다", "계시다"]
                .iter()
                .any(|s| key.lemma.ends_with(s))
        {
            continue;
        }
        if let Some(stem) = key.surface.strip_suffix('는')
            && key.lemma.strip_suffix('다') == Some(stem)
            && let Some(verb) = conjugations.get(&SurfaceKey {
                pos: "VV".to_owned(),
                ..key.clone()
            })
            && let Some(a) = adjective.source_ids.get("stdict")
            && let Some(v) = verb.source_ids.get("stdict")
            && a.iter().any(|id| {
                id.split_once(':').is_some_and(|(word, _)| {
                    v.iter()
                        .any(|other| other.split_once(':').is_some_and(|(base, _)| base == word))
                })
            })
        {
            shared.insert(key.lemma.clone(), (key.clone(), Attestation::default()));
        }
    }
    if shared.is_empty() {
        return;
    }
    for record in records {
        if record.source != "opendict" || record.lexical_status != "일반어" {
            continue;
        }
        if let Some((key, forms)) = shared.get_mut(record.lemma.as_str()) {
            match record.pos.as_str() {
                "VV" => forms.verb_neun |= record.conjugations.contains(&key.surface),
                "VA" => {
                    forms.adjective_forms |= !record.conjugations.is_empty();
                    forms.adjective_neun |= record.conjugations.contains(&key.surface);
                }
                _ => {}
            }
        }
    }
    for (key, forms) in shared.into_values() {
        if forms.verb_neun && forms.adjective_forms && !forms.adjective_neun {
            conjugations.remove(&key);
        }
    }
}

fn runtime_predicates(
    core_records: &[PredicateRecord],
    candidates: &BTreeMap<CandidateKey, Evidence>,
    core: &CoreEntries,
    derivations: &[DerivationRule],
    dictionary_keys: &BTreeSet<(String, String)>,
) -> BTreeMap<(String, String), Vec<PredicateEntry>> {
    let mut entries = BTreeMap::<(String, String), Vec<PredicateEntry>>::new();
    for record in core_records {
        let Some(predicate) = predicate_from_record(record) else {
            continue;
        };
        entries
            .entry((record.lemma.clone(), record.pos.as_str().to_owned()))
            .or_default()
            .push(predicate);
    }
    for (candidate, evidence) in candidates {
        if matches!(
            candidate_status(candidate, evidence, candidates, core, derivations),
            CandidateStatus::Promoted | CandidateStatus::MixedRegular
        ) {
            let Some(pos) = predicate_pos(&candidate.pos) else {
                continue;
            };
            let mut entry = PredicateEntry::new(
                candidate.lemma.as_str(),
                pos,
                candidate.classification.lexical_alternation(),
            );
            entry.flags = candidate.classification.predicate_flags();
            entries
                .entry((candidate.lemma.clone(), candidate.pos.clone()))
                .or_default()
                .push(entry);
        }
    }

    for (lemma, pos_name) in dictionary_keys {
        if entries.contains_key(&(lemma.clone(), pos_name.clone())) {
            continue;
        }
        let Some(pos) = predicate_pos(pos_name) else {
            continue;
        };
        let alternation = productive_alternation(lemma, pos_name, derivations)
            .unwrap_or(LexicalAlternation::Regular);
        entries.insert(
            (lemma.clone(), pos_name.clone()),
            vec![PredicateEntry::new(lemma.as_str(), pos, alternation)],
        );
    }
    entries
}

fn productive_alternation(
    lemma: &str,
    pos: &str,
    derivations: &[DerivationRule],
) -> Option<LexicalAlternation> {
    if lemma.ends_with("하다") {
        return Some(LexicalAlternation::Ha);
    }
    if pos == "VA"
        && ["스럽다", "답다", "롭다"]
            .iter()
            .any(|suffix| lemma.ends_with(suffix))
    {
        return Some(LexicalAlternation::BToWo);
    }
    derivations
        .iter()
        .filter(|rule| rule.result_pos.as_str() == pos)
        .filter(|rule| {
            lemma
                .strip_suffix(&rule.suffix)
                .is_some_and(|base| !base.is_empty())
        })
        .max_by_key(|rule| rule.suffix.len())
        .and_then(|rule| rule.alternation_id.as_deref())
        .and_then(alternation_from_rule_id)
}

fn predicate_from_record(record: &PredicateRecord) -> Option<PredicateEntry> {
    let mut entry = PredicateEntry::new(
        record.lemma.as_str(),
        predicate_pos(record.pos.as_str())?,
        data_alternation(record.alternation),
    );
    entry.flags = record
        .flags
        .iter()
        .fold(PredicateFlags::NONE, |flags, flag| {
            flags
                | match flag.as_str() {
                    "EU_DROP" => PredicateFlags::EU_DROP,
                    "RIEUL_DROP" => PredicateFlags::RIEUL_DROP,
                    "NO_I_EO_CONTRACTION" => PredicateFlags::NO_I_EO_CONTRACTION,
                    _ => PredicateFlags::NONE,
                }
        });
    Some(entry)
}

fn generates(entry: &PredicateEntry, surface: &str) -> bool {
    generate_predicate_branches(entry)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|branch| {
            let following = surface.strip_prefix(branch.anchor.as_ref())?;
            verify_predicate_continuation(
                branch.continuation,
                branch.pos,
                &branch.anchor,
                following,
            )
        })
        .any(|matched| matched.token_end == surface.len())
}

fn predicate_pos(pos: &str) -> Option<PredicatePos> {
    match pos {
        "VV" => Some(PredicatePos::Verb),
        "VA" => Some(PredicatePos::Adjective),
        _ => None,
    }
}

fn data_alternation(value: DataAlternation) -> LexicalAlternation {
    match value {
        DataAlternation::Regular => LexicalAlternation::Regular,
        DataAlternation::DToL => LexicalAlternation::DToL,
        DataAlternation::DropS => LexicalAlternation::DropS,
        DataAlternation::BToWa => LexicalAlternation::BToWa,
        DataAlternation::BToWo => LexicalAlternation::BToWo,
        DataAlternation::DropH => LexicalAlternation::DropH,
        DataAlternation::ReuDoubleL => LexicalAlternation::ReuDoubleL,
        DataAlternation::Reo => LexicalAlternation::Reo,
        DataAlternation::Ha => LexicalAlternation::Ha,
        DataAlternation::UToEo => LexicalAlternation::UToEo,
        DataAlternation::Copula => LexicalAlternation::Copula,
        DataAlternation::Suppletive => LexicalAlternation::Suppletive,
        DataAlternation::SurfaceOnly => LexicalAlternation::SurfaceOnly,
    }
}

fn alternation_from_rule_id(id: &str) -> Option<LexicalAlternation> {
    Some(match id {
        "lexical.regular" => LexicalAlternation::Regular,
        "lexical.d-to-l" => LexicalAlternation::DToL,
        "lexical.drop-s" => LexicalAlternation::DropS,
        "lexical.b-to-wa" => LexicalAlternation::BToWa,
        "lexical.b-to-wo" => LexicalAlternation::BToWo,
        "lexical.drop-h" => LexicalAlternation::DropH,
        "lexical.reu-double-l" => LexicalAlternation::ReuDoubleL,
        "lexical.reo" => LexicalAlternation::Reo,
        "lexical.ha" => LexicalAlternation::Ha,
        "lexical.u-to-eo" => LexicalAlternation::UToEo,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(source: &str, source_id: &str, attested: bool) -> SourceRecord {
        SourceRecord {
            source: source.to_owned(),
            source_id: source_id.to_owned(),
            lemma: "같다".to_owned(),
            pos: "VA".to_owned(),
            lexical_status: "일반어".to_owned(),
            conjugations: BTreeSet::new(),
            related_adverbs: (source == "krdict")
                .then(|| "같이".to_owned())
                .into_iter()
                .collect(),
            related_voice_derivations: BTreeMap::new(),
            attested_adverbials: attested
                .then(|| {
                    (
                        "같이".to_owned(),
                        [format!("{source_id}-adverb")].into_iter().collect(),
                    )
                })
                .into_iter()
                .collect(),
            related_nominals: BTreeMap::new(),
        }
    }

    #[test]
    fn homonyms_need_both_sources_for_each_pos_and_preserve_the_core() {
        let mut general = BTreeMap::new();
        for src in ["krdict", "stdict", "opendict"] {
            for pos in ["VV", "VA"] {
                general.insert(
                    (src.into(), "건조하다".into(), pos.into()),
                    BTreeSet::from([format!("{src}-{pos}")]),
                );
            }
        }
        let mut core = CoreEntries::new();
        let pair = homographic_ha(&general, &core);
        assert_eq!(pair.len(), 2);
        assert_eq!(pair[0].2.ids("stdict"), "stdict-VV");
        assert_eq!(pair[1].2.ids("krdict"), "krdict-VA");
        core.insert(("건조하다".into(), "VV".into(), "Ha".into(), String::new()));
        let missing = homographic_ha(&general, &core);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].1, "VA");
        general.remove(&("stdict".into(), "건조하다".into(), "VA".into()));
        assert!(homographic_ha(&general, &core).is_empty());
    }

    fn voice_record(
        source: &str,
        source_id: &str,
        lemma: &str,
        target: Option<(&str, &str)>,
    ) -> SourceRecord {
        SourceRecord {
            source: source.to_owned(),
            source_id: source_id.to_owned(),
            lemma: lemma.to_owned(),
            pos: "VV".to_owned(),
            lexical_status: "일반어".to_owned(),
            conjugations: BTreeSet::new(),
            related_adverbs: BTreeSet::new(),
            related_voice_derivations: target
                .map(|(target_lemma, target_id)| {
                    (
                        target_lemma.to_owned(),
                        [target_id.to_owned()].into_iter().collect(),
                    )
                })
                .into_iter()
                .collect(),
            attested_adverbials: BTreeMap::new(),
            related_nominals: BTreeMap::new(),
        }
    }

    #[test]
    fn preserves_the_attested_o_form_among_wa_alternations() {
        let mut records = Vec::new();
        for (lemma, wa, ni) in [("듣잡다", "듣자와", "듣자오니"), ("돕다", "도와", "도우니")]
        {
            for source in ["krdict", "stdict"] {
                let mut record = voice_record(source, lemma, lemma, None);
                record.conjugations.extend([wa.to_owned(), ni.to_owned()]);
                records.push(record);
            }
        }
        let candidates = crate::classify::collect_candidates(&records);
        let surfaces = collect_surfaces(&records, &[], &candidates, &CoreEntries::new(), &[]);
        assert_eq!(surfaces.generated_conjugation_count, 3);
        assert_eq!(surfaces.candidates.len(), 1);
        assert_eq!(surfaces.candidates[0].key.surface, "듣자오니");
    }

    #[test]
    fn disambiguates_shared_present_adnominals_with_pos_specific_forms() {
        let mut records = Vec::new();
        for (lemma, stem) in [("굳다", "굳"), ("밝다", "밝"), ("있다", "있")] {
            for source in ["krdict", "stdict", "opendict"] {
                for pos in ["VV", "VA"] {
                    let mut record = voice_record(source, &format!("{lemma}:{pos}"), lemma, None);
                    record.pos = pos.to_owned();
                    let ending = if stem == "밝" { "아" } else { "어" };
                    record.conjugations.insert(format!("{stem}{ending}"));
                    // 두 판본에 공동으로 실린 동사 활용을 품사별 기록에서 구별한다.
                    if source != "opendict" || pos == "VV" || lemma == "있다" {
                        record.conjugations.insert(format!("{stem}는"));
                    }
                    records.push(record);
                }
            }
        }
        let surfaces = collect_surfaces(&records, &[], &BTreeMap::new(), &CoreEntries::new(), &[]);
        let present = surfaces
            .candidates
            .iter()
            .filter(|c| c.key.pos == "VA" && c.key.surface.ends_with('는'))
            .map(|c| c.key.surface.as_str())
            .collect::<Vec<_>>();
        assert_eq!(present, ["있는"]);
    }

    #[test]
    fn keeps_present_adnominal_evidence_for_adjectives() {
        let mut records = Vec::new();
        for (source, id) in [("krdict", "k1"), ("stdict", "s1")] {
            let mut adjective = voice_record(source, id, "채신없다", None);
            adjective.pos = "VA".to_owned();
            adjective.conjugations.insert("채신없는".to_owned());
            records.push(adjective);

            let mut verb = voice_record(source, id, "먹다", None);
            verb.conjugations.insert("먹는".to_owned());
            records.push(verb);
        }

        let surfaces = collect_surfaces(&records, &[], &BTreeMap::new(), &CoreEntries::new(), &[]);

        assert_eq!(surfaces.agreed_conjugation_count, 2);
        assert_eq!(surfaces.generated_conjugation_count, 1);
        assert_eq!(surfaces.candidates.len(), 1);
        assert_eq!(surfaces.candidates[0].key.lemma, "채신없다");
        assert_eq!(surfaces.candidates[0].key.surface, "채신없는");
    }

    #[test]
    fn promotes_only_cross_dictionary_adverbials_and_prefers_them_to_relations() {
        let records = vec![record("krdict", "k1", true), record("stdict", "s1", true)];
        let surfaces = collect_surfaces(&records, &[], &BTreeMap::new(), &CoreEntries::new(), &[]);

        assert_eq!(surfaces.candidates.len(), 1);
        assert_eq!(
            surfaces.candidates[0].key.kind,
            SurfaceKind::AttestedAdverbial
        );
        assert_eq!(surfaces.agreed_adverbial_i_count, 1);
        assert_eq!(surfaces.related_adverb_count, 1);
        assert_eq!(surfaces.surface_related_adverb_count, 0);

        let single_source = collect_surfaces(
            &[record("krdict", "k1", true)],
            &[],
            &BTreeMap::new(),
            &CoreEntries::new(),
            &[],
        );
        assert_eq!(single_source.candidates.len(), 1);
        assert_eq!(
            single_source.candidates[0].key.kind,
            SurfaceKind::RelatedAdverb
        );
        assert_eq!(single_source.agreed_adverbial_i_count, 0);
    }

    #[test]
    fn reviewed_senses_require_both_dictionaries_and_keep_homonyms() {
        let mut records = [
            voice_record("stdict", "386082:1", "가로물다", None),
            voice_record("stdict", "1131:1", "가로물리다", None),
            voice_record("stdict", "1132:1", "가로물리다", None),
            voice_record("opendict", "74023:1", "가로물다", None),
            voice_record("opendict", "485947:1", "가로물리다", None),
            voice_record("opendict", "485948:1", "가로물리다", None),
        ];
        let lines = include_str!("../../reviewed-voice-senses.tsv")
            .lines()
            .filter(|line| line.starts_with("원형\t") || line.starts_with("가로물다\t"))
            .collect::<Vec<_>>();
        let first = [lines[0], lines[1]].join("\n");
        let second = [lines[0], lines[2]].join("\n");
        let tables = [first.as_str(), second.as_str()];
        let mut output = Vec::new();
        crate::reviewed_voice::extend(&records, &mut output, &tables).unwrap();
        assert_eq!(output.len(), 1);
        assert_eq!(
            output[0].evidence.ids("stdict"),
            "source:386082:1|target:1131:1|target:1132:1"
        );
        // 같은 뜻 쌍이 두 표에 겹치면 중복 승격을 거절한다.
        let error = crate::reviewed_voice::extend(&records, &mut Vec::new(), &[&first, &first])
            .unwrap_err();
        assert!(error.contains("중복된 관계"));
        // 다른 품사와 지역어는 검토한 일반어 동사 ID를 대신할 수 없다.
        records[4].pos = "VA".into();
        records[2].lexical_status = "방언".into();
        let error = crate::reviewed_voice::extend(&records, &mut Vec::new(), &tables).unwrap_err();
        assert!(error.contains("485947") && error.contains("1132"));
    }

    #[test]
    fn promotes_voice_derivation_only_when_both_lemmas_exist_in_required_sources() {
        let records = vec![
            voice_record("krdict", "k1", "밀다", Some(("밀리다", "k2"))),
            voice_record("krdict", "k2", "밀리다", None),
            voice_record("stdict", "s1", "밀다", None),
            voice_record("stdict", "s2", "밀리다", None),
        ];
        let surfaces = collect_surfaces(&records, &[], &BTreeMap::new(), &CoreEntries::new(), &[]);

        assert_eq!(surfaces.predicate_derivations.len(), 1);
        assert_eq!(surfaces.predicate_derivations[0].key.lemma, "밀다");
        assert_eq!(surfaces.predicate_derivations[0].key.target_lemma, "밀리다");

        let without_stdict_target = collect_surfaces(
            &records[..3],
            &[],
            &BTreeMap::new(),
            &CoreEntries::new(),
            &[],
        );
        assert!(without_stdict_target.predicate_derivations.is_empty());
    }
}
