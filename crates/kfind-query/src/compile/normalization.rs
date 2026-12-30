use std::collections::{HashMap, hash_map::Entry};

use unicode_normalization::{UnicodeNormalization, char::decompose_canonical, is_nfc};

use crate::{
    Analysis, BoundaryPolicy, BoundaryProof, CandidateConsumption, CandidateDecision,
    CandidateProgram, CompileError, CompileErrorKind, CoreMapping, NormalizationMode, Origin,
    QueryAtom,
};
use kfind_morph::ComponentCapability;

#[derive(Clone)]
pub(super) struct DraftBranch {
    pub anchor: String,
    pub consumption: CandidateConsumption,
    pub core_mapping: CoreMapping,
    pub origins: Vec<Origin>,
    pub smart_left: bool,
    pub decision: DraftDecision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum DraftDecision {
    Boundary,
    Structural(ComponentCapability),
}

pub(super) fn normalize_and_merge(
    drafts: Vec<DraftBranch>,
    analyses: &[Analysis],
    options: &crate::CompileOptions,
    one_scalar_atom: bool,
    atom_index: usize,
    previous_programs: usize,
) -> Result<Vec<CandidateProgram>, CompileError> {
    let mode = options.normalization;
    // 완성형 한글만 있으면 NFC와 NFD 사이에 충돌이 없고 서로 다른
    // 음절 경계도 분해 뒤에 구별된다. 같은 후보는 분해 전에 한 번만 합친다.
    let paired = mode == NormalizationMode::Canonical
        && drafts.iter().all(|d| {
            !matches!(d.consumption, CandidateConsumption::FusedCopulaEnding)
                && !d.anchor.is_empty()
                && !matches!(d.core_mapping, CoreMapping::PrefixBytes(n) if !d.anchor.is_char_boundary(n))
                && d.anchor.chars().all(|c| ('가'..='힣').contains(&c))
        });
    let mut drafts = if paired {
        drafts
    } else {
        expand_forms(drafts, mode, atom_index)?
    };
    let merges = merge_indices(&drafts, options.boundary, one_scalar_atom);
    let count = (drafts.len() - merges.len()) * if paired { 2 } else { 1 };
    let limit = options.limits.max_programs;
    let actual = previous_programs + count;
    if actual > limit {
        return Err(CompileError::new(
            Some(atom_index),
            CompileErrorKind::TooManyPrograms { actual, limit },
        ));
    }
    for &(target, source) in &merges {
        let (prior, rest) = drafts.split_at_mut(source);
        let dst = &mut prior[target];
        dst.consumption.merge_source_positions(&rest[0].consumption);
        for origin in rest[0].origins.drain(..) {
            if !dst.origins.contains(&origin) {
                dst.origins.push(origin);
            }
        }
        dst.origins.sort();
    }
    let defaults = if options.boundary == BoundaryPolicy::Smart {
        analyses
            .iter()
            .map(Analysis::structural_pattern_defaults)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut programs = Vec::with_capacity(count);
    let mut skip = merges.into_iter().peekable();
    for (i, m) in drafts.into_iter().enumerate() {
        if skip.next_if(|&(_, source)| source == i).is_some() {
            continue;
        }
        let decision = candidate_decision(options.boundary, m.decision);
        let proof = m.proof(options.boundary, one_scalar_atom);
        let decomposed = paired.then(|| decompose_hangul(&m.anchor, m.core_mapping));
        let mut nfc = CandidateProgram {
            anchor: m.anchor.into_bytes().into_boxed_slice(),
            core_mapping: m.core_mapping,
            consumption: m.consumption,
            origins: m.origins,
            decision: CandidateDecision::Boundary(proof),
        };
        let uses_anchor = if let DraftDecision::Structural(capability) = decision {
            nfc.apply_structural_pattern_defaults(&defaults, capability)
        } else {
            false
        };
        let Some((text, mapping)) = decomposed else {
            programs.push(nfc);
            continue;
        };
        let mut nfd = CandidateProgram {
            anchor: text.into_bytes().into_boxed_slice(),
            core_mapping: mapping,
            consumption: nfc.consumption.clone(),
            origins: nfc.origins.clone(),
            decision: CandidateDecision::Boundary(nfc.boundary()),
        };
        if let DraftDecision::Structural(capability) = decision {
            // 앵커 표기에서 만든 어휘형은 분해형의 바이트로 다시 구성한다.
            if uses_anchor {
                nfd.apply_structural_pattern_defaults(&defaults, capability);
            } else {
                nfd.decision = nfc.decision.clone();
            }
        }
        programs.push(nfc);
        programs.push(nfd);
    }
    Ok(programs)
}

impl DraftBranch {
    fn proof(&self, policy: BoundaryPolicy, one_scalar_atom: bool) -> BoundaryProof {
        boundary_proof(
            policy,
            self.smart_left,
            one_scalar_atom,
            matches!(
                self.consumption,
                CandidateConsumption::DirectParticleHost { .. }
            ),
        )
    }
}

fn expand_forms(
    mut drafts: Vec<DraftBranch>,
    mode: NormalizationMode,
    atom_index: usize,
) -> Result<Vec<DraftBranch>, CompileError> {
    let normalize = |draft: &mut DraftBranch| {
        let anchor_mode = if matches!(draft.consumption, CandidateConsumption::FusedCopulaEnding) {
            NormalizationMode::Nfc
        } else {
            mode
        };
        normalized_forms(
            std::mem::take(&mut draft.anchor),
            draft.core_mapping,
            anchor_mode,
            atom_index,
        )
    };
    if mode != NormalizationMode::Canonical {
        for draft in &mut drafts {
            let (first, second) = normalize(draft)?;
            debug_assert!(second.is_none());
            (draft.anchor, draft.core_mapping) = first;
        }
        return Ok(drafts);
    }
    let mut result = Vec::with_capacity(drafts.len());
    for mut draft in drafts {
        let ((anchor, mapping), second) = normalize(&mut draft)?;
        if let Some((text, core_mapping)) = second {
            result.push(DraftBranch {
                anchor,
                core_mapping: mapping,
                ..draft.clone()
            });
            draft.anchor = text;
            draft.core_mapping = core_mapping;
        } else {
            draft.anchor = anchor;
            draft.core_mapping = mapping;
        }
        result.push(draft);
    }
    Ok(result)
}

// 앵커는 초안에서 빌리고, 같은 실행 조건에 합쳐질 출처의 순번만 기록한다.
// 구조 패턴과 완성형 한글 전용 경로의 분해형은 프로그램 수 검사 뒤에 만든다.
fn merge_indices(
    drafts: &[DraftBranch],
    policy: BoundaryPolicy,
    one_scalar_atom: bool,
) -> Vec<(usize, usize)> {
    let mut heads = HashMap::<&str, usize>::with_capacity(drafts.len());
    let mut links = Vec::<Option<usize>>::with_capacity(drafts.len());
    let mut merges = Vec::new();
    'draft: for (i, d) in drafts.iter().enumerate() {
        let prior = match heads.entry(&d.anchor) {
            Entry::Vacant(slot) => {
                slot.insert(i);
                None
            }
            Entry::Occupied(mut slot) => {
                let mut prev = Some(*slot.get());
                while let Some(index) = prev {
                    let other = &drafts[index];
                    if d.core_mapping == other.core_mapping
                        && d.proof(policy, one_scalar_atom) == other.proof(policy, one_scalar_atom)
                        && candidate_decision(policy, d.decision)
                            == candidate_decision(policy, other.decision)
                        && other.consumption.merge_compatible(&d.consumption)
                    {
                        merges.push((index, i));
                        links.push(None);
                        continue 'draft;
                    }
                    prev = links[index];
                }
                Some(slot.insert(i))
            }
        };
        links.push(prior);
    }
    merges
}

fn candidate_decision(policy: BoundaryPolicy, requested: DraftDecision) -> DraftDecision {
    if policy == BoundaryPolicy::Smart {
        requested
    } else {
        DraftDecision::Boundary
    }
}

fn boundary_proof(
    policy: BoundaryPolicy,
    smart_left: bool,
    one_scalar_anchor: bool,
    allow_attached: bool,
) -> BoundaryProof {
    match policy {
        BoundaryPolicy::Any => BoundaryProof {
            require_left: false,
            require_right: false,
            one_scalar_anchor,
        },
        BoundaryPolicy::Token => BoundaryProof {
            require_left: true,
            require_right: true,
            one_scalar_anchor,
        },
        BoundaryPolicy::Smart => BoundaryProof {
            require_left: smart_left || (one_scalar_anchor && !allow_attached),
            require_right: true,
            one_scalar_anchor,
        },
    }
}

type NormalizedAnchor = (String, CoreMapping);

fn decompose_hangul(anchor: &str, core_mapping: CoreMapping) -> NormalizedAnchor {
    // ASCII는 한 바이트, 분해된 현대 한글 자모는 각각 세 바이트다.
    let bytes = anchor
        .chars()
        .map(|c| {
            if c.is_ascii() {
                1
            } else if (u32::from(c) - u32::from('가')).is_multiple_of(28) {
                6
            } else {
                9
            }
        })
        .sum();
    let mut text = String::with_capacity(bytes);
    let mut mapping = core_mapping;
    for (offset, scalar) in anchor.char_indices() {
        if core_mapping == CoreMapping::PrefixBytes(offset) {
            mapping = CoreMapping::PrefixBytes(text.len());
        }
        decompose_canonical(scalar, |part| text.push(part));
    }
    if core_mapping == CoreMapping::PrefixBytes(anchor.len()) {
        mapping = CoreMapping::PrefixBytes(text.len());
    }
    (text, mapping)
}

fn normalized_forms(
    anchor: String,
    core_mapping: CoreMapping,
    mode: NormalizationMode,
    atom_index: usize,
) -> Result<(NormalizedAnchor, Option<NormalizedAnchor>), CompileError> {
    let prefix = match core_mapping {
        CoreMapping::WholeAnchor => None,
        CoreMapping::PrefixBytes(length) => Some(anchor.get(..length).ok_or_else(|| {
            CompileError::new(Some(atom_index), CompileErrorKind::InvalidCoreMapping)
        })?),
    };
    if mode == NormalizationMode::None {
        return Ok(((anchor, core_mapping), None));
    }
    // ASCII and Hangul syllables are NFC and decompose independently. Other
    // scalars may compose across boundaries or need canonical mark ordering.
    if anchor.is_ascii() {
        return Ok(((anchor, core_mapping), None));
    }
    if anchor
        .chars()
        .all(|scalar| scalar.is_ascii() || ('가'..='힣').contains(&scalar))
    {
        let decomposed =
            (mode == NormalizationMode::Canonical).then(|| decompose_hangul(&anchor, core_mapping));
        return Ok(((anchor, core_mapping), decomposed));
    }
    let decomposed = (mode == NormalizationMode::Canonical).then(|| {
        let mapping = prefix.map_or(CoreMapping::WholeAnchor, |prefix| {
            CoreMapping::PrefixBytes(prefix.nfd().map(char::len_utf8).sum())
        });
        (anchor.nfd().collect::<String>(), mapping)
    });
    let composed = if is_nfc(&anchor) {
        (anchor, core_mapping)
    } else {
        let mapping = prefix.map_or(CoreMapping::WholeAnchor, |prefix| {
            CoreMapping::PrefixBytes(prefix.nfc().map(char::len_utf8).sum())
        });
        (anchor.nfc().collect(), mapping)
    };
    let decomposed = decomposed.filter(|(anchor, _)| *anchor != composed.0);
    Ok((composed, decomposed))
}

pub(super) fn normalize_atom(mut atom: QueryAtom, mode: NormalizationMode) -> QueryAtom {
    if mode != NormalizationMode::None && !is_nfc(&atom.raw) {
        atom.raw = atom.raw.nfc().collect::<String>().into_boxed_str();
    }
    atom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_budget_counts_unique_actions_even_with_repeated_sources() {
        let options = crate::CompileOptions::default();
        assert_eq!(options.limits.max_programs, 4096);
        let draft = |i: usize| DraftBranch {
            anchor: format!("표기{i}"),
            consumption: CandidateConsumption::Anchor,
            core_mapping: CoreMapping::WholeAnchor,
            origins: vec![Origin {
                analysis_index: 0,
                rule_path: Vec::new(),
            }],
            smart_left: true,
            decision: DraftDecision::Boundary,
        };
        for n in [4095, 4096, 4097] {
            // 같은 출처가 반복돼도 먼저 합치고 앞 원자의 프로그램까지 합산한다.
            let drafts = (0..n - 1).flat_map(|i| [draft(i), draft(i)]).collect();
            let result = normalize_and_merge(drafts, &[], &options, false, 1, 1);
            if n <= 4096 {
                assert_eq!(result.unwrap().len(), n - 1);
            } else {
                let error = result.unwrap_err();
                assert_eq!(error.atom_index, Some(1));
                assert!(matches!(
                    *error.kind,
                    CompileErrorKind::TooManyPrograms {
                        actual: 4097,
                        limit: 4096
                    }
                ));
            }
        }
    }

    #[test]
    fn dictionary_patterns_keep_their_own_normalized_anchor() {
        let draft = DraftBranch {
            anchor: "가여이".into(),
            consumption: CandidateConsumption::Anchor,
            core_mapping: CoreMapping::WholeAnchor,
            origins: vec![Origin {
                analysis_index: 0,
                rule_path: vec![kfind_morph::RuleId::from(
                    kfind_data::DICTIONARY_RELATED_ADVERB_RULE_ID,
                )],
            }],
            smart_left: true,
            decision: DraftDecision::Structural(ComponentCapability::WholeOnly),
        };
        let options = crate::CompileOptions {
            boundary: BoundaryPolicy::Smart,
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        };
        let programs = normalize_and_merge(vec![draft], &[], &options, false, 0, 0).unwrap();
        assert_eq!(programs.len(), 2);
        assert_ne!(programs[0].anchor, programs[1].anchor);
        for program in programs {
            assert_eq!(
                program.structural_patterns()[0].lexical_form.as_bytes(),
                program.anchor.as_ref()
            );
        }
    }

    #[test]
    fn paired_hangul_preserves_program_order_origins_and_core_boundaries() {
        let mut options = crate::CompileOptions {
            normalization: NormalizationMode::Canonical,
            ..Default::default()
        };
        let candidate = |anchor: &str, core_mapping, analysis_index| DraftBranch {
            anchor: anchor.into(),
            consumption: CandidateConsumption::Anchor,
            core_mapping,
            origins: vec![Origin {
                analysis_index,
                rule_path: Vec::new(),
            }],
            smart_left: true,
            decision: DraftDecision::Boundary,
        };
        let prefix = CoreMapping::PrefixBytes("읽".len());
        let drafts = vec![
            candidate("읽어", prefix, 1),
            candidate("가", CoreMapping::WholeAnchor, 0),
            candidate("읽어", CoreMapping::WholeAnchor, 0),
            candidate("읽어", prefix, 0),
        ];
        let programs = normalize_and_merge(drafts.clone(), &[], &options, false, 0, 0).unwrap();
        assert_eq!(programs.len(), 6);
        assert_eq!(programs[1].core_mapping, CoreMapping::PrefixBytes(9));
        assert_eq!(programs[0].origins.len(), 2);
        assert_eq!(programs[0].origins, programs[1].origins);
        // 같은 후보를 분해형으로 넣어 일반 정규화 경로와 대조한다.
        let mut mixed = drafts.clone();
        mixed[1].anchor = "가".nfd().collect();
        assert_eq!(
            programs,
            normalize_and_merge(mixed, &[], &options, false, 0, 0).unwrap()
        );
        // 기존 한 개까지 합산하면 한도가 한 개 부족해 거절해야 한다.
        options.limits.max_programs = 6;
        let error = normalize_and_merge(drafts, &[], &options, false, 0, 1).unwrap_err();
        assert!(matches!(
            *error.kind,
            CompileErrorKind::TooManyPrograms {
                actual: 7,
                limit: 6
            }
        ));
    }

    #[test]
    fn hangul_buffer_fits_all_modern_syllables_and_ascii() {
        let core = ('가'..='힣').collect::<String>();
        let (text, mapping) =
            decompose_hangul(&format!("{core}A"), CoreMapping::PrefixBytes(core.len()));
        let expected = core.nfd().collect::<String>();
        assert_eq!(mapping, CoreMapping::PrefixBytes(expected.len()));
        assert_eq!(text, format!("{expected}A"));
        assert_eq!(text.capacity(), text.len());
    }

    #[test]
    fn canonical_anchor_preserves_the_core_in_each_form() {
        for (core, suffix) in [
            ("A값", "을"),
            ("각!", "a"),
            ("A\u{030a}각", "을"),
            ("각", ""),
        ] {
            let anchor = format!("{core}{suffix}");
            let (nfc, nfd) = normalized_forms(
                anchor.clone(),
                CoreMapping::PrefixBytes(core.len()),
                NormalizationMode::Canonical,
                0,
            )
            .unwrap();
            assert_eq!(
                nfc,
                (
                    anchor.nfc().collect(),
                    CoreMapping::PrefixBytes(core.nfc().map(char::len_utf8).sum())
                )
            );
            assert_eq!(
                nfd,
                Some((
                    anchor.nfd().collect(),
                    CoreMapping::PrefixBytes(core.nfd().map(char::len_utf8).sum())
                ))
            );
        }
    }
}
