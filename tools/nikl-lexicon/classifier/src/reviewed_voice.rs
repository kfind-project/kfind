use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Evidence, SourceRecord};
use crate::surface::{PredicateDerivationCandidate, PredicateDerivationKey};

pub fn extend(
    records: &[SourceRecord],
    output: &mut Vec<PredicateDerivationCandidate>,
    tables: &[&str],
) -> Result<(), String> {
    let mut requested = BTreeMap::new();
    let mut pairs = BTreeSet::new();
    for table in tables {
        let mut lines = table.lines();
        if lines.next()
            != Some("원형\t품사\t결과\t표준원형\t표준결과\t우리말샘원뜻\t우리말샘결과뜻\t관계")
        {
            return Err("피·사동 검토 목록의 열이 일치하지 않습니다".into());
        }
        for line in lines {
            let fields: Vec<_> = line.split('\t').collect();
            let &[lemma, pos, target, s, t, a, b, voice] = fields.as_slice() else {
                return Err(format!("열 누락 {line}"));
            };
            if !matches!(pos, "VV" | "VA")
                || !matches!(voice, "피동" | "사동")
                || !pairs.insert((a, b))
            {
                return Err(format!("잘못되거나 중복된 관계 {line}"));
            }
            let key = PredicateDerivationKey {
                lemma: lemma.into(),
                pos: pos.into(),
                target_lemma: target.into(),
            };
            for (source, id, word, tag, role) in [
                ("stdict", s, lemma, pos, "source"),
                ("stdict", t, target, "VV", "target"),
                ("opendict", a, lemma, pos, "source"),
                ("opendict", b, target, "VV", "target"),
            ] {
                requested
                    .entry((source, id, word, tag))
                    .or_insert_with(BTreeSet::new)
                    .insert((key.clone(), role));
            }
        }
    }
    let mut reviewed = BTreeMap::<_, Evidence>::new();
    for row in records.iter().filter(|r| r.lexical_status == "일반어") {
        let id = row.source_id.split(':').next().unwrap();
        let source = row.source.as_str();
        if let Some(uses) = requested.remove(&(source, id, row.lemma.as_str(), row.pos.as_str())) {
            for (key, role) in uses {
                reviewed
                    .entry(key)
                    .or_default()
                    .add(source, &format!("{role}:{}", row.source_id));
            }
        }
    }
    if !requested.is_empty() {
        return Err(format!("검토한 일반어 원천 행 누락 {:?}", requested.keys()));
    }
    if let Some(dup) = output.iter().find(|c| reviewed.contains_key(&c.key)) {
        return Err(format!("자동 승격과 중복된 관계 {:?}", dup.key));
    }
    output.extend(
        reviewed
            .into_iter()
            .map(|(key, evidence)| PredicateDerivationCandidate { key, evidence }),
    );
    output.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(())
}
