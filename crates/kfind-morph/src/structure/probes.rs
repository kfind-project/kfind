use crate::hangul::{JUNG_I, JUNG_YEO, decompose_syllable, replace_last_vowel};
use crate::structure::graph::EdgeGraph;
use crate::structure::lexical::{
    complete_connective_path, complete_dependent_noun_particle_suffix, complete_ha_predicate_path,
    complete_inflected_ending, complete_nominal_host, complete_nominal_particle_host,
    complete_nominal_particle_host_with, complete_suffix, derived_inflected_path,
    ends_in_vowel_connective_surface, exact_analysis_starts_with_pos, has_complete_object_phrase,
    has_exact_fine_pos, has_exact_sequence, has_grammatical_particle_chain, is_standalone_prefinal,
    is_unfusible_connective_syllable, numeric_unit_path, numeric_unit_path_at,
    predicate_inflected_path, predicate_pos_matches, structural_predicate_pos_matches,
};
use crate::structure::paths::predicate::{
    compound_predicate_components, compound_predicate_pos, has_complete_attached_auxiliary_path,
    is_attached_auxiliary_whole_path, supports_compound_predicate_component,
};
use crate::structure::paths::{CommonPathFacts, forward_positions};
use crate::structure::roman_numeral::{is_roman_digit, is_roman_numeral};
use crate::structure::{ConstraintResolver, ConstraintUnavailable};
use crate::{
    LexicalAlternation, PredicatePos, PredicatePosSet, verify_copula_surface_after_nominal,
};
use kfind_data::{ComponentPos as StructuralPos, DataFinePos};
use std::ops::Range;

const PRODUCTIVE_NOMINAL_HEADS: &[&str] =
    include!("../../../../data/rules/nikl-productive-nominal-heads.rs");
const BOUND_NOMINAL_PREFIX_USAGES: &[(&str, &[&str])] =
    include!("../../../../data/rules/nikl-bound-nominal-prefix-usages.rs");
const STDICT_BOUND_DAE_PREFIX_USAGES: &[&str] =
    include!("../../../../data/rules/stdict-bound-dae-prefix-usages.rs");
mod auxiliary;
mod derivation;
use auxiliary::go_auxiliary_inflections;
use derivation::{DEURIDA_HOSTS, DOEDA_HOSTS, HA_ROOTS, PREFIX_HA_DERIVATION_HOSTS};
const NOMINAL_PREDICATE_COMPONENTS: &[(&str, &str, PredicatePos)] =
    include!("../../../../data/rules/nikl-nominal-predicate-components.rs");
struct AdverbSuffix {
    lemma: &'static str,
    pos: PredicatePos,
    aeo: std::sync::OnceLock<Vec<crate::SurfaceBranchSpec>>,
    forms: std::sync::OnceLock<Vec<crate::SurfaceBranchSpec>>,
}

impl AdverbSuffix {
    const fn new(lemma: &'static str, pos: PredicatePos) -> Self {
        Self {
            lemma,
            pos,
            aeo: std::sync::OnceLock::new(),
            forms: std::sync::OnceLock::new(),
        }
    }
}

// 같은 접미사와 결과 품사를 쓰는 어기들은 활용을 공유한다.
static GEORIDA: AdverbSuffix = AdverbSuffix::new("거리다", PredicatePos::Verb);
static DAEDA: AdverbSuffix = AdverbSuffix::new("대다", PredicatePos::Verb);
static DOEDA: AdverbSuffix = AdverbSuffix::new("되다", PredicatePos::Verb);
static DOEDA_ADJECTIVE: AdverbSuffix = AdverbSuffix::new("되다", PredicatePos::Adjective);
static IDA_VERB: AdverbSuffix = AdverbSuffix::new("이다", PredicatePos::Verb);
static HA_VERB: AdverbSuffix = AdverbSuffix::new("하다", PredicatePos::Verb);
static HA_ADJECTIVE: AdverbSuffix = AdverbSuffix::new("하다", PredicatePos::Adjective);
struct AdverbTable {
    starts: [usize; ('힣' as usize - '가' as usize) / 64 + 2],
    ends: [[u64; 4]; ('힣' as usize - '가' as usize) / 64 + 1],
    entries: &'static [&'static str],
    masks: &'static [u8],
    suffixes: &'static [&'static [&'static AdverbSuffix]],
}

static ADVERB_PREDICATE_COMPONENTS: AdverbTable =
    include!("../../../../data/rules/nikl-adverb-predicate-components.rs");

include!("../../../../data/rules/krdict-nominal-frames.rs");
include!("../../../../data/rules/krdict-auxiliary-frames.rs");
include!("../../../../data/rules/si-unit-names.rs");
include!("../../../../data/rules/regular-connectives.rs");
include!("../../../../data/rules/stdict-fused-vowel-connectives.rs");
include!("../../../../data/rules/nikl-resultative-connectives.rs");

#[test]
fn fused_vowel_connectives_are_sorted_for_lookup() {
    assert!(
        RESULTATIVE_CONNECTIVES
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    for forms in [FUSED_VERB_CONNECTIVES, FUSED_ADJECTIVE_CONNECTIVES] {
        assert!(forms.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(
            forms
                .iter()
                .all(|form| form.chars().count() == 1 && ends_in_vowel_connective_surface(form))
        );
    }
}

const NEGATIVE_CONNECTIVE_ENDINGS: [char; 2] = ['지', '치'];

fn contracted_negative_connective(ending: char) -> Option<(char, &'static str)> {
    match ending {
        '진' => Some(('지', "는")),
        '질' => Some(('지', "를")),
        '친' => Some(('치', "는")),
        '칠' => Some(('치', "를")),
        _ => None,
    }
}

#[must_use]
pub fn requires_negative_connective(lemma: &str, pos: PredicatePos) -> bool {
    NEGATIVE_AUXILIARIES.contains(&(lemma, pos))
}

/// Whether this auxiliary also accepts a preceding predicate in `-다(가)`.
#[must_use]
pub fn allows_daga_auxiliary_host(lemma: &str, pos: PredicatePos) -> bool {
    DAGA_AUXILIARIES.contains(&(lemma, pos))
}

/// Whether this auxiliary also accepts a preceding predicate in `-고(야)`.
#[must_use]
pub fn allows_go_auxiliary_host(lemma: &str, pos: PredicatePos) -> bool {
    GO_AUXILIARIES.contains(&(lemma, pos))
}

#[must_use]
pub fn requires_matching_negative_host_class(lemma: &str, pos: PredicatePos) -> bool {
    NEGATIVE_SAME_CLASS_HOSTS.contains(&lemma) && requires_negative_connective(lemma, pos)
}

/// An overt negative connective can carry a following particle or a contracted coda.
#[must_use]
pub fn is_negative_connective_marker(character: char) -> bool {
    NEGATIVE_CONNECTIVE_ENDINGS.contains(&character)
        || contracted_negative_connective(character).is_some()
}

/// Tests whether a token could end in a negative connective and optional particles.
/// The stem need not be in the dictionary.
#[must_use]
pub fn has_possible_negative_connective_tail(
    token: &str,
    particles: &crate::ParticleVerifier,
) -> bool {
    token.char_indices().skip(1).any(|(start, ending)| {
        let (host, tail) = token.split_at(start + ending.len_utf8());
        if NEGATIVE_CONNECTIVE_ENDINGS.contains(&ending) {
            accepts_negative_connective_particles(particles, host, tail)
        } else {
            contracted_negative_connective(ending).is_some()
                && (tail.is_empty() || particles.verify_auxiliary_exact(host, tail).is_some())
        }
    })
}

struct AuxiliaryInflections {
    future: Vec<crate::SurfaceBranchSpec>,
    present_or_past: Vec<crate::SurfaceBranchSpec>,
    interrogative: Vec<crate::SurfaceBranchSpec>,
}

#[derive(Clone, Copy)]
enum VowelAuxiliaryHost {
    Verb,
    Adjective,
    VerbOrAdjective,
}

impl VowelAuxiliaryHost {
    fn accepts(self, pos: PredicatePos) -> bool {
        match self {
            Self::Verb => pos.is_action(),
            Self::Adjective => pos.execution() == PredicatePos::Adjective,
            Self::VerbOrAdjective => pos != PredicatePos::Copula,
        }
    }
}

struct VowelAuxiliaryInflection {
    lemma: &'static str,
    host: VowelAuxiliaryHost,
    initial: Option<char>,
    form: &'static crate::SurfaceBranchSpec,
}

pub(crate) fn following_forms(
    relation: &str,
    text: &str,
    accept: &mut dyn FnMut(&'static str, &crate::PredicateEntry, &[crate::RuleId]),
) {
    use crate::{PredicateEntry, SurfaceBranchSpec};
    type Forms = Vec<(&'static str, PredicateEntry, Vec<SurfaceBranchSpec>)>;
    static GO: std::sync::OnceLock<Forms> = std::sync::OnceLock::new();
    static NEG: std::sync::OnceLock<Forms> = std::sync::OnceLock::new();
    let mut check = |lemma, entry: &PredicateEntry, form: &SurfaceBranchSpec| {
        if let Some(tail) = text.strip_prefix(form.anchor.as_ref())
            && let Some(m) = crate::verify_predicate_continuation(
                form.continuation,
                form.pos,
                &form.anchor,
                tail,
            )
            && m.token_end == text.len()
        {
            let mut path = form.rule_path.clone();
            path.extend(m.rule_path);
            accept(lemma, entry, &path);
        }
    };
    if relation == "vowel" {
        for item in vowel_candidates(text).filter(|i| {
            i.host.accepts(PredicatePos::Verb) && text.starts_with(i.form.anchor.as_ref())
        }) {
            check(
                item.lemma,
                &PredicateEntry::new(item.lemma, item.form.pos, item.form.alternation),
                item.form,
            );
        }
        return;
    }
    let forms = match relation {
        "go" | "result-state" => &GO,
        "negative" => &NEG,
        _ => return,
    };
    for (lemma, entry, branches) in forms.get_or_init(|| {
        let frames = if relation == "negative" {
            NEGATIVE_AUXILIARIES
        } else {
            PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES
        };
        frames
            .iter()
            .chain(GO_AUXILIARIES.iter().filter(|_| relation != "negative"))
            .filter(|(_, p)| relation != "negative" || *p == PredicatePos::AuxiliaryVerb)
            .map(|&(lemma, pos)| {
                let alt = if lemma.ends_with("하다") {
                    LexicalAlternation::Ha
                } else {
                    LexicalAlternation::Regular
                };
                let entry = PredicateEntry::new(lemma, pos, alt);
                let branches =
                    crate::generate_predicate_branches(&entry).expect("embedded auxiliary");
                (lemma, entry, branches)
            })
            .collect()
    }) {
        if relation == "result-state" && !matches!(*lemma, "있다" | "계시다") {
            continue;
        }
        for form in branches {
            check(lemma, entry, form);
        }
    }
}

fn vowel_auxiliary_forms(index: usize) -> &'static [crate::SurfaceBranchSpec] {
    static FORMS: [std::sync::OnceLock<Vec<crate::SurfaceBranchSpec>>; VOWEL_AUXILIARIES.len()] =
        [const { std::sync::OnceLock::new() }; VOWEL_AUXILIARIES.len()];
    FORMS[index].get_or_init(|| {
        let (lemma, alternation, _) = VOWEL_AUXILIARIES[index];
        let entry = crate::PredicateEntry::new(lemma, PredicatePos::AuxiliaryVerb, alternation);
        crate::generate_predicate_branches(&entry).expect("valid dictionary auxiliary")
    })
}

fn auxiliary_onset(text: &str) -> Option<usize> {
    Some(usize::from(
        decompose_syllable(text.chars().next()?)?.choseong,
    ))
}

fn vowel_auxiliary_inflections(onset: usize) -> &'static [VowelAuxiliaryInflection] {
    // 주다와 줬다처럼 모음이나 받침이 달라져도 첫 초성은 유지된다.
    const COUNT: usize = crate::hangul::CHOSEONG_COUNT as usize;
    static FORMS: [std::sync::OnceLock<Vec<VowelAuxiliaryInflection>>; COUNT] =
        [const { std::sync::OnceLock::new() }; COUNT];
    FORMS[onset].get_or_init(|| {
        let mut forms: Vec<_> = VOWEL_AUXILIARIES
            .iter()
            .enumerate()
            .filter(|(_, (lemma, _, _))| auxiliary_onset(lemma) == Some(onset))
            .flat_map(|(index, &(lemma, _, host))| {
                vowel_auxiliary_forms(index)
                    .iter()
                    .map(move |form| VowelAuxiliaryInflection {
                        initial: form.anchor.chars().next(),
                        lemma,
                        host,
                        form,
                    })
            })
            .collect();
        forms.sort_unstable_by(|left, right| left.form.anchor.cmp(&right.form.anchor));
        forms
    })
}

fn vowel_candidates(text: &str) -> impl Iterator<Item = &'static VowelAuxiliaryInflection> {
    let initial = text.chars().next();
    let forms = auxiliary_onset(text).map_or(&[][..], vowel_auxiliary_inflections);
    // Full anchor order also groups the first Unicode scalar, with empty anchors first.
    let start = forms.partition_point(|entry| entry.initial < initial);
    forms[start..]
        .iter()
        .take_while(move |entry| entry.initial == initial)
}

fn auxiliary_inflections() -> &'static AuxiliaryInflections {
    static INFLECTIONS: std::sync::OnceLock<AuxiliaryInflections> = std::sync::OnceLock::new();
    INFLECTIONS.get_or_init(|| {
        let branches = |lemma: &str, pos, alternation| {
            let entry = crate::PredicateEntry::new(lemma, pos, alternation);
            crate::generate_predicate_branches(&entry).expect("valid dictionary auxiliary")
        };
        let mut future = Vec::new();
        let mut present_or_past = Vec::new();
        for &(lemma, pos, alternation, takes_future, takes_present_or_past) in ADNOMINAL_AUXILIARIES
        {
            let forms = branches(lemma, pos, alternation);
            if takes_future {
                future.extend(forms.iter().cloned());
            }
            if takes_present_or_past {
                present_or_past.extend(forms);
            }
        }
        AuxiliaryInflections {
            future,
            present_or_past,
            interrogative: INTERROGATIVE_AUXILIARIES
                .iter()
                .flat_map(|&(lemma, pos, alternation)| branches(lemma, pos, alternation))
                .collect(),
        }
    })
}

pub(crate) fn matches_interrogative_auxiliary_inflection(text: &str) -> bool {
    matches_predicate_inflection(text, &auxiliary_inflections().interrogative)
}

pub(super) fn matches_predicate_inflection(text: &str, forms: &[crate::SurfaceBranchSpec]) -> bool {
    forms
        .iter()
        .any(|form| matches_predicate_branch(text, form))
}

// 같은 분석의 성분만 잇는다. 업+자처럼 마지막 접미사를 포함한 구간은
// 그 전체가 별도 일반 명사일 때만 허용한다.
fn covers_final_common_noun(
    analysis: kfind_data::ComponentAnalysisRef<'_>,
    span: Range<usize>,
    independent: impl Fn() -> bool,
) -> bool {
    let mut next = span.start;
    for part in analysis
        .components()
        .skip_while(|part| part.span.end <= span.start)
    {
        if part.span.start != next {
            return false;
        }
        if part.pos != "NNG" {
            return part.pos == "XSN"
                && next > span.start
                && part.span.end == span.end
                && independent();
        }
        next = part.span.end;
    }
    next == span.end && next > span.start
}

// 하/해 활용과 -지, -치, -키, -건대, -컨대, -토록 축약을 모두 남긴다.
fn may_start_ha_inflection(noun: &str, surface: &str) -> bool {
    surface
        .strip_prefix(noun)
        .and_then(|tail| tail.chars().next())
        .is_some_and(|first| {
            matches!(
                crate::drop_final(first).unwrap_or(first),
                '하' | '해' | '지' | '치' | '키' | '거' | '커' | '토'
            )
        })
}

#[cfg(test)]
#[test]
fn ha_component_filter_preserves_every_generated_anchor() {
    for &(noun, lemma, pos) in NOMINAL_PREDICATE_COMPONENTS {
        if lemma.ends_with("하다") {
            let entry = crate::PredicateEntry::new(lemma, pos, LexicalAlternation::Ha);
            for form in crate::generate_predicate_branches(&entry).unwrap() {
                assert!(
                    may_start_ha_inflection(noun, &form.anchor),
                    "{}",
                    form.anchor
                );
            }
        }
    }
}

impl ConstraintResolver {
    /// Checks whether a documented nominal component starts a complete predicate inflection.
    #[must_use]
    pub fn has_attested_nominal_predicate_component<S: AsRef<str>>(
        noun: &str,
        normalized_surface: impl FnOnce() -> Option<S>,
    ) -> bool {
        static FORMS: [std::sync::OnceLock<Vec<crate::SurfaceBranchSpec>>;
            NOMINAL_PREDICATE_COMPONENTS.len()] =
            [const { std::sync::OnceLock::new() }; NOMINAL_PREDICATE_COMPONENTS.len()];
        let start = NOMINAL_PREDICATE_COMPONENTS.partition_point(|&(head, _, _)| head < noun);
        if NOMINAL_PREDICATE_COMPONENTS
            .get(start)
            .is_none_or(|&(head, _, _)| head != noun)
        {
            return false;
        }
        let Some(surface) = normalized_surface() else {
            return false;
        };
        let surface = surface.as_ref();
        NOMINAL_PREDICATE_COMPONENTS[start..]
            .iter()
            .take_while(|&&(head, _, _)| head == noun)
            .enumerate()
            .any(|(offset, &(_, lemma, pos))| {
                if lemma.ends_with("하다") && !may_start_ha_inflection(noun, surface) {
                    return false;
                }
                let forms = FORMS[start + offset].get_or_init(|| {
                    let alternation = if lemma.ends_with("하다") {
                        LexicalAlternation::Ha
                    } else {
                        LexicalAlternation::Regular
                    };
                    let entry = crate::PredicateEntry::new(lemma, pos, alternation);
                    crate::generate_predicate_branches(&entry)
                        .expect("valid dictionary compound predicate")
                });
                matches_attached_predicate(surface, forms)
            })
    }
}

#[derive(Default)]
struct IrregularBranches {
    reo: Vec<crate::SurfaceBranchSpec>,
    progressive: Vec<crate::SurfaceBranchSpec>,
}

fn curated_irregular_branches() -> &'static IrregularBranches {
    static FORMS: std::sync::OnceLock<IrregularBranches> = std::sync::OnceLock::new();
    FORMS.get_or_init(|| {
        let (records, _) = kfind_data::parse_predicates_tsv(
            "data/lexicon/predicates.tsv",
            include_str!("../../../../data/lexicon/predicates.tsv"),
        )
        .expect("valid embedded predicate lexicon");
        let mut forms = IrregularBranches::default();
        for entry in records
            .iter()
            .filter_map(crate::PredicateEntry::from_lexicon_record)
        {
            let (target, rule) = match entry.alternation {
                LexicalAlternation::Reo => (&mut forms.reo, "lexical.reo"),
                LexicalAlternation::DropS => (&mut forms.progressive, "lexical.drop-s"),
                _ => continue,
            };
            target.extend(
                crate::generate_predicate_branches(&entry)
                    .expect("valid dictionary alternation")
                    .into_iter()
                    .filter(|form| {
                        (entry.alternation == LexicalAlternation::Reo
                            || (form.pos == PredicatePos::Verb
                                && form.continuation == crate::ContinuationState::AOrEo))
                            && form.rule_path.iter().any(|step| step.as_str() == rule)
                    }),
            );
        }
        forms
    })
}

pub(super) fn has_longer_reo_predicate(text: &str, prefix_end: usize) -> bool {
    (text.contains("르러") || text.contains("르렀"))
        && curated_irregular_branches()
            .reo
            .iter()
            .any(|form| form.core_len > prefix_end && matches_predicate_branch(text, form))
}

pub(super) fn has_longer_attached_progressive_verb(text: &str, prefix_end: usize) -> bool {
    text[prefix_end..]
        .chars()
        .any(|ch| ch == '가' || crate::drop_final(ch) == Some('가'))
        && curated_irregular_branches().progressive.iter().any(|form| {
            form.anchor.len() > prefix_end
                && text.strip_prefix(form.anchor.as_ref()).is_some_and(|tail| {
                    crate::verify_predicate_continuation(
                        form.continuation,
                        form.pos,
                        &form.anchor,
                        tail,
                    )
                    .is_some_and(|matched| {
                        matched.token_end == text.len()
                            && matched
                                .rule_path
                                .iter()
                                .any(|rule| rule.as_str() == "ending.auxiliary-gada")
                    })
                })
        })
}

pub fn matches_negative_auxiliary_inflection(text: &str, pos: PredicatePos) -> bool {
    static FORMS: std::sync::OnceLock<Vec<crate::SurfaceBranchSpec>> = std::sync::OnceLock::new();
    let Some(initial) = text.chars().next() else {
        return false;
    };
    if NEGATIVE_AUXILIARIES.iter().any(|&(lemma, auxiliary_pos)| {
        auxiliary_pos == pos && lemma.strip_suffix('다') == Some(text)
    }) {
        return false;
    }
    let forms = FORMS.get_or_init(|| {
        let (records, _) = kfind_data::parse_predicates_tsv(
            "data/lexicon/predicates.tsv",
            include_str!("../../../../data/lexicon/predicates.tsv"),
        )
        .expect("valid embedded predicate lexicon");
        let mut forms: Vec<_> = NEGATIVE_AUXILIARIES
            .iter()
            .flat_map(|&(lemma, pos)| {
                let entry = records
                    .iter()
                    .filter(|record| record.lemma == lemma)
                    .filter_map(crate::PredicateEntry::from_lexicon_record)
                    .find(|entry| entry.pos == pos)
                    .expect("negative auxiliary has a predicate lexicon entry");
                crate::generate_predicate_branches(&entry).expect("valid dictionary auxiliary")
            })
            .collect();
        forms.sort_unstable_by(|left, right| left.anchor.cmp(&right.anchor));
        forms
    });
    let start = forms.partition_point(|form| form.anchor.chars().next() < Some(initial));
    forms[start..]
        .iter()
        .take_while(|form| form.anchor.starts_with(initial))
        .any(|form| {
            form.pos == pos
                && matches_predicate_branch_with_ending(text, form, |ending| {
                    ending.is_none_or(|rule| {
                        !matches!(
                            rule.as_str(),
                            "ending.honorific" | "ending.past" | "ending.future"
                        )
                    })
                })
        })
}

fn adverb_suffix_may_start(lemma: &str, tail: &str) -> bool {
    if lemma == "하다" {
        // 접미사만 생성할 때는 앞말의 받침이나 특정 어간이 필요한 축약이 생기지 않는다.
        return tail
            .chars()
            .next()
            .is_some_and(|first| matches!(crate::drop_final(first).unwrap_or(first), '하' | '해'));
    }
    // 되+어가 돼로 줄면 중성도 바뀐다.
    if lemma == "되다" {
        return tail
            .chars()
            .next()
            .is_some_and(|first| matches!(crate::drop_final(first).unwrap_or(first), '되' | '돼'));
    }
    // 동사 접미사 이+어는 여로 줄어든다.
    if lemma == "이다" {
        return tail
            .chars()
            .next()
            .is_some_and(|first| matches!(crate::drop_final(first).unwrap_or(first), '이' | '여'));
    }
    // -거리다와 -대다는 첫 음절의 초성·중성이 유지된다.
    tail.chars()
        .next()
        .is_some_and(|first| lemma.starts_with(crate::drop_final(first).unwrap_or(first)))
}

#[cfg(test)]
#[test]
fn adverb_predicate_boundaries_follow_the_attested_part_of_speech() {
    let accepts = |base, tail: &'static str| {
        ConstraintResolver::has_attested_adverb_predicate_component(base, || Some(tail))
    };
    for tail in ["이는", "여", "였다", "이었다", "임을", "이기도"] {
        assert!(accepts("끄떡", tail), "{tail}");
        assert!(accepts("깜빡", tail), "깜빡{tail}");
        assert!(accepts("딸칵", tail), "딸칵{tail}");
    }
    // 서술격 조사만 가능한 어기와 어미가 빠진 과거형을 파생 동사로 허용하지 않는다.
    assert!(!accepts("가득", "이는"));
    assert!(!accepts("꼼짝", "였"));
    assert!(!accepts("깜빡", "였"));
    for (base, tail) in [
        ("가까이", "하는"),
        ("가득", "하여"),
        ("가랑가랑", "하는"),
        ("가랑가랑", "한"),
        ("건들", "거리는"),
        ("건들", "댔다"),
        ("건들건들", "하고"),
        ("걸걸", "거렸다"),
        ("걸걸", "대며"),
        ("겅둥", "거리다"),
        ("겅둥", "댔다"),
        ("겅성드뭇", "하더니"),
        ("겅중", "거리는"),
        ("계속", "하는"),
        ("고들고들", "해서"),
        ("고리", "되는"),
        ("고리", "됐다"),
        ("고리", "되어"),
        ("고리", "하면서"),
        ("고만", "하는"),
        ("고분고분", "해서"),
        ("고상고상", "하는"),
        ("고시랑고시랑", "했다"),
        ("고질고질", "한"),
        ("곤드레", "하니"),
        ("골골", "거리며"),
        ("골골", "댔다"),
        ("골골", "하더니"),
        ("곱실", "하는"),
        ("괴연", "한"),
        ("구구", "거리며"),
        ("구슬구슬", "한"),
        ("구구", "대고"),
        ("구기적구기적", "하고"),
        ("구깃구깃", "하는"),
        ("구덕구덕", "하고"),
        ("구두덜구두덜", "하고"),
        ("구둑구둑", "하고"),
        ("구들구들", "하고"),
        ("구무럭구무럭", "하고"),
        ("구물구물", "하고"),
        ("구부렁구부렁", "하는"),
        ("구부정구부정", "하고"),
        ("구불구불", "하는"),
        ("구불텅구불텅", "하고"),
        ("구붓구붓", "하고"),
        ("구시렁구시렁", "하고"),
        ("구질구질", "하고"),
        ("가동가동", "하고"),
        ("가칫가칫", "하는"),
        ("간질간질", "하고"),
        ("같이", "하고"),
        ("거듭", "하고"),
        ("게을리", "하고"),
        ("고생고생", "하고"),
        ("군실군실", "하고"),
        ("굴먹굴먹", "하고"),
        ("굼지럭", "하고"),
        ("굼틀", "거리며"),
        ("굽슬굽슬", "한"),
        ("굽신", "거려"),
        ("굽신", "댔다"),
        ("굽신", "하고는"),
        ("굽실", "거리는"),
        ("굽실", "대며"),
        ("굽실", "하고"),
        ("궁싯궁싯", "하고"),
        ("귀둥대둥", "하고"),
        ("그닐그닐", "하고"),
        ("그득", "하고"),
        ("그러루", "한"),
        ("그러저러", "한"),
        ("그렁", "거리는"),
        ("그렁", "대며"),
        ("그렁그렁", "하는"),
        ("그르렁", "거리며"),
        ("그릇", "된"),
        ("그릇", "하는"),
        ("그리", "되면"),
        ("그리", "했다"),
        ("그만", "하는"),
        ("그물그물", "하면"),
        ("근덕근덕", "하고"),
        ("근질근질", "하는"),
        ("글겅글겅", "하고"),
        ("글그렁글그렁", "하면"),
        ("글썽", "거리는"),
        ("글썽", "댔다"),
        ("글썽", "하는"),
        ("글썽글썽", "하고"),
        ("긁적긁적", "하고"),
        ("금실금실", "하며"),
        ("급거", "하고"),
        ("긍긍", "하는"),
        ("기름기름", "한"),
        ("기세등등", "했던"),
        ("기연가미연가", "하고"),
        ("기연미연", "하는"),
        ("기우뚱", "거리는"),
        ("기우뚱", "댔다"),
        ("기웃", "거리며"),
        ("기웃기웃", "하는"),
        ("긴가민가", "하고"),
        ("길쑴길쑴", "한"),
        ("길쯤길쯤", "하고"),
        ("까끌까끌", "한"),
        ("까닥", "거리는"),
        ("까닥까닥", "하는"),
        ("까딱", "거리며"),
        ("까딱", "하면"),
        ("까뜨락까뜨락", "하고"),
        ("까랑까랑", "하고"),
        ("까르륵", "거리는"),
        ("까르륵", "댔다"),
        ("까막까막", "하는"),
        ("까물까물", "하는"),
        ("까슬까슬", "하고"),
        ("까칫까칫", "하는"),
        ("깍", "하니"),
        ("깍깍", "하고"),
        ("깐닥깐닥", "하고"),
        ("깐작깐작", "하는"),
        ("깐죽깐죽", "한"),
        ("깔깔", "거려"),
        ("깔깔", "대고"),
        ("깔딱", "거리는"),
        ("깜깜", "하고"),
        ("깜박", "대며"),
        ("깜빡", "할"),
        ("깜작깜작", "하는"),
        ("깜짝", "거리는"),
        ("깜짝깜짝", "하고"),
        ("깝죽깝죽", "하고"),
        ("깡충", "거리는"),
        ("깡충", "댔다"),
        ("깨웃", "한"),
        ("깨웃깨웃", "하는"),
        ("깽깽", "대고"),
        ("꺼덕꺼덕", "하는"),
        ("꺽꺽", "한"),
        ("껑청", "한"),
        ("껑충", "거리는"),
        ("꼬깃꼬깃", "하는"),
        ("꼬박", "하고"),
        ("꼬약꼬약", "하면서"),
        ("꼬장꼬장", "하고"),
        ("꼴랑", "댔다"),
        ("꼼꼼", "하고"),
        ("꼼지락", "거리며"),
        ("꽁꽁", "하는"),
        ("꽥꽥", "대는"),
        ("꾸벅", "거렸다"),
        ("꿀꺽", "하고"),
        ("꿀꿀", "거리는"),
        ("꿀떡", "하니"),
        ("꿀렁", "하는"),
        ("꿈틀", "대며"),
        ("끄덕", "거렸다"),
        ("끄물끄물", "하고"),
        ("끌끌", "거려"),
        ("끔뻑", "댔다"),
        ("끙끙", "거림을"),
        ("끼우뚱", "하는"),
        ("끼웃끼웃", "한"),
        ("끽", "해야"),
        ("낑낑", "대는"),
        ("나긋나긋", "한"),
        ("나불나불", "하고"),
        ("날름", "거려"),
        ("날름", "댔다"),
        ("납작", "하는"),
        ("냠냠", "거림을"),
        ("너덜너덜", "하는"),
        ("너무", "하는"),
        ("너푼", "하고"),
        ("널름", "거리는"),
        ("넓적넓적", "한"),
        ("넓죽넓죽", "한"),
        ("넙적넙적", "하는"),
        ("넙죽넙죽", "하는"),
        ("노릇노릇", "하고"),
        ("누르락붉으락", "하는"),
        ("눌눌", "하는"),
        ("늘씬", "한"),
        ("니글니글", "하는"),
        ("다", "하고"),
        ("다락다락", "한"),
        ("다르르", "하는"),
        ("달그락", "거려"),
        ("달리", "했다"),
        ("달싹", "댔다"),
        ("당실", "거리는"),
        ("대롱", "댔다"),
        ("댕댕", "한"),
        ("댕댕", "하는"),
        ("더", "하는"),
        ("덜", "한"),
        ("덜렁", "거려"),
        ("덜컹", "대며"),
        ("덤벙", "거려"),
        ("데굴", "댔다"),
        ("돌연", "한"),
        ("동동", "거리는"),
        ("동실동실", "하는"),
        ("동실동실", "한"),
        ("두근두근", "하고"),
        ("두리뭉실", "하여"),
        ("둥실", "거리며"),
        ("둥실", "한"),
        ("뒤뚱", "거려"),
        ("뒤룩뒤룩", "한"),
        ("뒤룩뒤룩", "하는"),
        ("들썩", "하는"),
        ("들쭉날쭉", "하고"),
        ("딩딩", "하는"),
        ("따끔따끔", "한다"),
        ("딱딱", "대며"),
        ("딸각", "이는"),
        ("딸깍", "여"),
        ("딸카당", "거리다"),
        ("딸랑", "댔다"),
        ("떠들썩떠들썩", "하는"),
        ("땡땡", "하는"),
        ("땡땡", "한"),
        ("떨꺽", "여서"),
        ("떨꺽", "이기에"),
        ("떨렁", "이는"),
        ("떼꾼떼꾼", "한"),
        ("똑딱", "여"),
        ("똑딱", "이는"),
        ("뚝딱", "거려"),
        ("뚜렷뚜렷", "하는"),
        ("뚜렷뚜렷", "한"),
        ("뚱뚱", "한"),
        ("마주", "하고"),
        ("맹숭맹숭", "하니"),
        ("멍멍", "거려"),
        ("몰칵몰칵", "한"),
        ("몽긋몽긋", "하는"),
        ("몽클", "댔다"),
        ("무등", "하니"),
        ("문칮문칮", "하고"),
        ("물씬", "거리는"),
        ("뭉글", "거린다"),
        ("뭉글", "대어"),
        ("뭉글", "하면"),
        ("미끄덩미끄덩", "하는"),
        ("미끄덩미끄덩", "한"),
        ("바삭", "하는"),
        ("바삭", "한"),
        ("바스락", "댔다"),
        ("반짝", "거려"),
        ("반짝반짝", "한"),
        ("발그레", "하고"),
        ("발끈", "했다"),
        ("발발", "거리는"),
        ("방긋", "하는"),
        ("방긋", "한"),
        ("방실", "거려"),
        ("배딱배딱", "하는"),
        ("배딱배딱", "한"),
        ("배주룩", "한"),
        ("배죽", "하는"),
        ("백배", "하고"),
        ("뱅뱅", "하면"),
        ("버서석", "한"),
        ("버서석", "하는"),
        ("버석", "거리는"),
        ("벅적", "댔다"),
        ("번득", "거렸다"),
        ("번쩍", "거려"),
        ("벌그레", "한"),
        ("벌떡", "거리며"),
        ("벌벌", "댔다"),
        ("벌쭉", "여"),
        ("벌쭉", "이는"),
        ("벙긋", "한"),
        ("벙긋", "하는"),
        ("보글보글", "하는"),
        ("보글보글", "한"),
        ("보삭보삭", "하는"),
        ("보삭보삭", "한"),
        ("보송보송", "한"),
        ("복작", "거려"),
        ("볼록", "여"),
        ("볼록", "이는"),
        ("볼록", "하는"),
        ("볼록", "한"),
        ("봉긋", "한"),
        ("부득", "댔다"),
        ("부득이", "한"),
        ("부들부들", "하는"),
        ("부들부들", "한"),
        ("부부", "한"),
        ("부스럭", "거렸다"),
        ("부지지", "하고"),
        ("부직", "거리며"),
        ("북적", "거려"),
        ("북적", "댔다"),
        ("분명", "한"),
        ("불과", "하면"),
        ("불룩", "하는"),
        ("불룩", "한"),
        ("불원", "한"),
        ("붕붕", "거렸다"),
        ("비슷비슷", "한"),
        ("비죽", "대며"),
        ("비쭉", "하는"),
        ("비주룩", "한"),
        ("비틀", "거려"),
        ("비틀", "댔다"),
        ("비틀", "하고"),
        ("빠끔", "하는"),
        ("빠끔", "한"),
        ("빠드등", "거리며"),
        ("빠삭", "하는"),
        ("빠삭", "한"),
        ("빤드르르", "한"),
        ("빤질빤질", "하는"),
        ("빤질빤질", "한"),
        ("빤짝", "거렸다"),
        ("빤짝", "였다"),
        ("빤짝", "이는"),
        ("빨끈", "거려"),
        ("빨리", "하고"),
        ("빨빨", "댔다"),
        ("빵긋", "하는"),
        ("빵긋", "한"),
        ("빵빵", "거렸다"),
        ("빼곡", "한"),
        ("빼빼", "하는"),
        ("빼빼", "한"),
        ("빽빽", "거리는"),
        ("뺘드득", "하고"),
        ("뺜죽뺜죽", "하고"),
        ("뻐금", "거렸다"),
        ("뻐금", "한"),
        ("뻐끔", "거려"),
        ("뻐끔", "하는"),
        ("뻐끔", "한"),
        ("뻔드르르", "한"),
        ("뻘떡", "댔다"),
        ("뻘떡", "거렸다"),
        ("뻥긋", "하는"),
        ("뽀글뽀글", "하는"),
        ("뽀글뽀글", "한"),
        ("뽀송뽀송", "한"),
        ("뽈록", "하는"),
        ("뽈록", "한"),
        ("뽕뽕", "하고"),
        ("뾰조록", "한"),
        ("뿌득", "거려"),
        ("뿌직", "댔다"),
        ("뿍뿍", "거렸다"),
        ("삐걱", "거렸다"),
        ("삐꺽", "하고"),
        ("삐뚤삐뚤", "하는"),
        ("삐뚤삐뚤", "한"),
        ("삐삐", "대는"),
        ("삐삐", "한"),
        ("삐삐", "하는"),
        ("삐죽", "거렸다"),
        ("삐쭉", "한"),
        ("사뿐", "한"),
        ("산들", "거렸다"),
        ("살랑", "댔다"),
        ("살살", "거리는"),
        ("살캉살캉", "하는"),
        ("살캉살캉", "한"),
        ("삼박", "였다"),
        ("삼빡", "였다"),
        ("상긋", "하고"),
        ("새큰새큰", "한"),
        ("샤방샤방", "한"),
        ("서걱", "거렸다"),
        ("서걱", "댔다"),
        ("설렁", "거려서"),
        ("설겅설겅", "하는"),
        ("설겅설겅", "한"),
        ("섬뜩", "한"),
        ("섬찟섬찟", "한"),
        ("성글", "거렸다"),
        ("성글", "댔다"),
        ("소곳소곳", "한"),
        ("소곳소곳", "하는"),
        ("수북수북", "한"),
        ("숙덕숙덕", "했다"),
        ("숙덜숙덜", "하는"),
        ("숙설숙설", "한다"),
        ("스르륵", "거렸다"),
        ("시끌벅적", "댔다"),
        ("시끌벅적", "한"),
        ("시큰시큰", "하는"),
        ("시큼시큼", "한"),
        ("식식", "댔다"),
        ("실긋", "하는"),
        ("실긋", "한"),
        ("실룩", "거렸다"),
        ("싱글벙글", "하는"),
        ("싱숭생숭", "한"),
        ("싹둑", "거려서"),
        ("쌈박", "이는"),
        ("쌈빡", "였다"),
        ("쌕쌕", "댔다"),
        ("쌜기죽", "하는"),
        ("쌜기죽", "한"),
        ("쌩", "한"),
        ("쌩쌩", "하는"),
        ("쑥덕쑥덕", "해서"),
        ("쑤군쑤군", "하며"),
        ("쓰르륵", "거렸다"),
        ("안", "된다"),
        ("알록달록", "한"),
        ("알씬", "거렸다"),
        ("알알", "하는"),
        ("앙", "하며"),
        ("앙가조촘", "하는"),
        ("앙가조촘", "한"),
        ("앙앙", "대며"),
        ("앵앵", "거리며"),
        ("야금야금", "했다"),
        ("어근버근", "하는"),
        ("어근버근", "한"),
        ("어물쩍", "거렸다"),
        ("어석버석", "하는"),
        ("어슬어슬", "하는"),
        ("어이", "하여"),
        ("어적", "댔다"),
        ("어찌", "하면"),
        ("어쩍", "거리는"),
        ("언뜻", "거리는"),
        ("얼씬", "댔다"),
        ("얼기설기", "한"),
        ("얽둑얽둑", "한"),
        ("엄벙덤벙", "해서"),
        ("와당탕", "거렸다"),
        ("와사삭", "댔다"),
        ("와삭", "이는"),
        ("와삭", "여서"),
        ("와지끈뚝딱", "거림을"),
        ("왁달박달", "한"),
        ("왁자지껄", "하는"),
        ("왁자지껄", "한"),
        ("왈가닥", "대며"),
        ("왈왈", "하는"),
        ("왈왈", "한"),
        ("왈칵", "거렸다"),
        ("왜뚤왜뚤", "한"),
        ("왕왕", "대는"),
        ("왱그랑", "거림을"),
        ("왜그르르", "하는"),
        ("요리", "됐다"),
        ("요리요리", "되는"),
        ("우그르르", "할"),
        ("우글우글", "하는"),
        ("우두둑", "이는"),
        ("우두둑", "여서"),
        ("우둘투둘", "한"),
        ("우렁우렁", "하는"),
        ("우렁우렁", "한"),
        ("우르릉", "거림을"),
        ("우지직", "댔다"),
        ("우묵", "한"),
        ("욱", "하는"),
        ("울근불근", "하는"),
        ("울근불근", "한"),
        ("울긋불긋", "한"),
        ("울뚝울뚝", "하는"),
        ("울뚝울뚝", "한"),
        ("울컥", "거렸다"),
        ("움쑥", "거렸다"),
        ("움쑥", "댔다"),
        ("움쑥", "하는"),
        ("움쑥", "한"),
        ("움죽", "거림을"),
        ("움찔", "댔다"),
        ("움푹", "한"),
        ("워그르르", "하는"),
        ("워그르르", "한"),
        ("웍저그르르", "하는"),
        ("웍저그르르", "한"),
        ("월등", "한"),
        ("월커덕", "한다"),
        ("월컥", "한다고"),
        ("웩웩", "거렸다"),
        ("웽그렁", "댔다"),
        ("웽웽", "한다"),
        ("윙윙", "거렸다"),
        ("유들유들", "한"),
        ("으드득", "거림을"),
        ("으르렁", "댔다"),
        ("으슴푸레", "한"),
        ("으쓱", "하는"),
        ("으쓱", "한"),
        ("이렁성저렁성", "하는"),
        ("이렁성저렁성", "한"),
        ("일렁일렁", "한다고"),
        ("잉잉", "댔다"),
        ("자작자작", "하는"),
        ("자작자작", "한"),
        ("잘강", "이는"),
        ("잘록잘록", "하는"),
        ("잘록", "한"),
        ("잘못", "됐다"),
        ("잘바닥잘바닥", "하는"),
        ("잘바닥잘바닥", "한"),
        ("잘칵", "여서"),
        ("잘쏙잘쏙", "하는"),
        ("잘쏙잘쏙", "한"),
        ("잘방", "댔다"),
        ("저벅", "이는"),
        ("재재", "한"),
        ("쟁쟁", "하는"),
        ("쟁쟁", "한"),
        ("저렁", "하는"),
        ("저렁", "한"),
        ("저르렁", "하는"),
        ("저릿저릿", "한"),
        ("절뚝절뚝", "하는"),
        ("절절", "하는"),
        ("절절", "거렸다"),
        ("절커덩", "댔다"),
        ("절퍽", "이는"),
        ("점벙", "여서"),
        ("주억", "이는"),
        ("좀", "한"),
        ("조리", "되는"),
        ("조리", "하는"),
        ("조뼛", "한"),
        ("조뼛", "하는"),
        ("족족", "댔다"),
        ("준득준득", "하는"),
        ("준득준득", "한"),
        ("줄깃줄깃", "한"),
        ("줄줄", "댔다"),
        ("지끈", "거렸다"),
        ("지르르", "한"),
        ("지분지분", "하는"),
        ("지저지저", "하는"),
        ("지적지적", "한"),
        ("지절지절", "하는"),
        ("지척지척", "한"),
        ("지척지척", "하는"),
        ("직직", "댔다"),
        ("진득진득", "하는"),
        ("진득진득", "한"),
        ("질금", "거렸다"),
        ("질뚝질뚝", "하는"),
        ("질뚝질뚝", "한"),
        ("질룩질룩", "한"),
        ("질질", "댔다"),
        ("질척질척", "하는"),
        ("질척질척", "한"),
        ("징징", "거렸다"),
        ("짤깡", "댔다"),
        ("짜랑", "한"),
        ("짜랑", "하는"),
        ("짜르르", "한"),
        ("짝자글", "한"),
        ("짝자글", "하는"),
        ("짤깡", "하는"),
        ("짤각", "이는"),
        ("짤깍", "였다"),
        ("짜박", "이어"),
        ("짤강", "여서"),
        ("짤깡", "이며"),
        ("짤끔", "거렸다"),
        ("짤록", "한"),
        ("짤록짤록", "하는"),
        ("짤칵", "였다"),
        ("짤캉", "이는"),
        ("짹짹", "댔다"),
        ("쨍쨍", "하는"),
        ("쨍쨍", "한"),
        ("쩌렁", "한"),
        ("쩌르렁", "하는"),
        ("쩌릿쩌릿", "한"),
        ("쩌벅", "여서"),
        ("쩍쩍", "거렸다"),
        ("쩔거덕", "거렸다"),
        ("쩔걱", "이는"),
        ("쩔겅", "였다"),
        ("쩔꺽", "여서"),
        ("쩔껑", "이어"),
        ("쩔뚝쩔뚝", "하는"),
        ("쩔렁", "이는"),
        ("쩔룩쩔룩", "하는"),
        ("쩔름쩔름", "하는"),
        ("쩔쑥쩔쑥", "하는"),
        ("쩔쩔", "댔다"),
        ("쩔쩔", "하는"),
        ("쩔컥", "이며"),
        ("쩔컹", "이어"),
        ("쩝쩝", "거렸다"),
        ("쩡쩡", "한"),
        ("쪼르륵", "댔다"),
        ("쫄깃쫄깃", "한"),
        ("쫑쫑", "하는"),
        ("쫑쫑", "한"),
        ("쫘르르", "하는"),
        ("쫘르륵", "거렸다"),
        ("쭈글쭈글", "한"),
        ("쭈룩쭈룩", "하는"),
        ("쭈물쭈물", "하는"),
        ("쭈뼛쭈뼛", "하는"),
        ("쭈뼛쭈뼛", "한"),
        ("쭈절쭈절", "하는"),
        ("쭉쭉", "거렸다"),
        ("쭌득쭌득", "하는"),
        ("쭌득쭌득", "한"),
        ("쯧쯧", "댔다"),
        ("찌걱", "거렸다"),
        ("찌르르", "한"),
        ("찍찍", "하는"),
        ("찔뚝찔뚝", "하는"),
        ("찔뚝찔뚝", "한"),
        ("찝쩍찝쩍", "하는"),
        ("찡찡", "하는"),
        ("차곡차곡", "한"),
        ("차근차근", "하는"),
        ("차근차근", "한"),
        ("차랑", "거렸다"),
        ("차랑차랑", "하는"),
        ("차일피일", "하는"),
        ("찰각", "이는"),
        ("찰딱", "였다"),
        ("찰람찰람", "하는"),
        ("찰랑", "하는"),
        ("찰랑", "한"),
        ("찰락", "여서"),
        ("찰싹", "댔다"),
        ("찰카닥", "거렸다"),
        ("찰칵", "이며"),
        ("찰캉", "였다"),
        ("찰팍", "여서"),
        ("참방참방", "하는"),
        ("창알창알", "하는"),
        ("처렁", "댔다"),
        ("처르렁", "거렸다"),
        ("천야만야", "한"),
        ("철걱", "이는"),
        ("철껑", "여서"),
        ("철럭", "여서"),
        ("철럼철럼", "하는"),
        ("철렁", "한"),
        ("철렁", "하는"),
        ("철벅", "하는"),
        ("철썩", "거렸다"),
        ("철커덕", "거렸다"),
        ("철컥", "였다"),
        ("철컹", "이는"),
        ("철퍼덕", "거렸다"),
        ("초롱초롱", "한"),
        ("출렁", "댔다"),
        ("치렁치렁", "한"),
        ("치렁치렁", "하는"),
        ("칠렁칠렁", "하는"),
        ("캄캄", "한"),
        ("캴캴", "댔다"),
        ("컥컥", "거렸다"),
        ("컹컹", "하는"),
        ("코랑코랑", "하는"),
        ("콜랑", "였다"),
        ("쾅쾅", "댔다"),
        ("쿠렁쿠렁", "한"),
        ("쿨렁", "한"),
        ("쿨렁", "하는"),
        ("쿵적적", "거렸다"),
        ("탈칵", "이는"),
        ("쿵적쿵", "거렸다"),
        ("큼직큼직", "한"),
        ("타닥타닥", "하는"),
        ("탈락", "댔다"),
        ("탈박탈박", "하는"),
        ("털벅", "였다"),
        ("털컹", "이는"),
        ("탈방", "거렸다"),
        ("탐방", "댔다"),
        ("탱글탱글", "한"),
        ("터벅터벅", "하는"),
        ("털썩털썩", "하는"),
        ("파닥", "였다"),
        ("팔락", "이는"),
        ("털커덩", "거렸다"),
        ("털털", "하는"),
        ("토닥토닥", "하는"),
        ("토실토실", "한"),
        ("톡톡", "댔다"),
        ("통통", "하는"),
        ("통통", "한"),
        ("퉤", "하고"),
        ("퍼떡", "였다"),
        ("폴락", "이는"),
        ("티격태격", "하는"),
        ("팅팅", "한"),
        ("파릿파릿", "한"),
        ("파사삭", "하는"),
        ("파사삭", "한"),
        ("팔랑", "댔다"),
        ("팡당", "거렸다"),
        ("풀떡", "였다"),
        ("해쭉", "여서"),
        ("팡팡", "거렸다"),
        ("퍼떡", "댔다"),
        ("퍼서석", "하는"),
        ("퍼서석", "한"),
        ("펄렁펄렁", "하는"),
        ("펄렁펄렁", "한"),
        ("펄떡", "였다"),
        ("꼴짝", "여서"),
        ("희뜩", "이는"),
        ("포닥", "거렸다"),
        ("폴락", "댔다"),
        ("폭삭", "하는"),
        ("폭삭", "한"),
        ("포슬포슬", "한"),
        ("폴짝", "였다"),
        ("출렁", "여서"),
        ("끔벅", "이는"),
        ("푸다닥", "거렸다"),
        ("풀렁", "댔다"),
        ("푸슬푸슬", "하는"),
        ("푸슬푸슬", "한"),
        ("푸시시", "하는"),
        ("푸시시", "한"),
        ("펄럭", "였다"),
        ("홀짝", "여서"),
        ("헐레벌떡", "이는"),
        ("한갓", "된"),
        ("한갓", "되게"),
        ("한갓", "됨을"),
        ("허겁지겁", "하는"),
        ("헤벌쭉", "하는"),
        ("헤벌쭉", "한"),
        ("현현", "하는"),
        ("현현", "한"),
        ("호리호리", "한"),
        ("홀까닥", "거렸다"),
        ("홀깍", "댔다"),
        ("호로록", "거렸다"),
        ("호록", "댔다"),
        ("번쩍", "였다"),
        ("북적", "이는"),
        ("홀딱", "거렸다"),
        ("화들짝", "하는"),
        ("화끈", "한"),
        ("화끈", "하는"),
        ("후끈", "한"),
        ("후끈", "하는"),
        ("후드득", "거렸다"),
        ("후루룩", "댔다"),
        ("후룩", "댔다"),
        ("후리후리", "한"),
        ("훌쩍", "하는"),
        ("훌쩍", "한"),
        ("훌쭉훌쭉", "한"),
        ("흐지부지", "됐다"),
        ("흐지부지", "한"),
        ("흐지부지", "하는"),
        ("흠칫", "하는"),
        ("희끗", "한"),
        ("희끗", "하는"),
        ("힐끔", "거렸다"),
        ("힝힝", "댔다"),
        ("삐죽", "였다"),
        ("살랑", "여서"),
        ("어물쩍", "였다"),
        ("찰싹", "이는"),
        ("사각", "였다"),
        ("쌔근발딱", "였다"),
        ("쌔근팔딱", "였다"),
        ("으적", "이는"),
        ("쓰륵", "거렸다"),
        ("쓱싹", "댔다"),
        ("아기작아기작", "하는"),
        ("아기자기", "한"),
        ("슴벅", "여서"),
        ("슴뻑", "였다"),
        ("곰작", "이는"),
        ("엉기적엉기적", "하는"),
        ("엉엉", "거렸다"),
        ("오도당", "댔다"),
        ("오도독", "여서"),
        ("와당와당", "하는"),
        ("풍성풍성", "한"),
        ("하늘하늘", "한"),
        ("하늘하늘", "하는"),
        ("할긋", "거렸다"),
        ("할기족", "댔다"),
        ("할기족족", "한"),
        ("할랑할랑", "하는"),
        ("할랑할랑", "한"),
        ("할래발딱", "거렸다"),
        ("할기족할기족", "하는"),
        ("깜작", "여서"),
        ("깜짝", "였다"),
        ("달랑", "이는"),
        ("함께", "하며"),
        ("해발쪽", "하는"),
        ("해발쪽", "한"),
        ("핼끔", "거렸다"),
        ("해죽", "댔다"),
        ("그릇", "되는"),
    ] {
        assert!(accepts(base, tail), "{base}{tail}");
    }
    // 모양이나 상태를 나타내는 형용사에는 동사 관형형이 붙지 않는다.
    assert!(!accepts("한갓", "되는"));
    assert!(!accepts("한갓", "된다"));
    // 체형을 나타내는 호리호리하다는 형용사다.
    assert!(!accepts("호리호리", "하는"));
    // 호빗은 비자립 어근이며 호르르거리다는 북한어다.
    assert!(!accepts("호빗", "거렸다"));
    assert!(!accepts("호르르", "거렸다"));
    // 후리후리하다는 키와 체격의 성질을 나타내는 형용사다.
    assert!(!accepts("후리후리", "하는"));
    // 후빗은 비자립 어근이고 후두둑거리다는 북한어다.
    assert!(!accepts("후빗", "거렸다"));
    assert!(!accepts("후두둑", "거렸다"));
    // 훌쭉훌쭉하다는 형용사이고 희번덕은 비자립 어근이다.
    assert!(!accepts("훌쭉훌쭉", "하는"));
    assert!(!accepts("희번덕", "거렸다"));
    // 힝힝하다는 북한어 형용사와 제주 방언 동사로 쓰인다.
    assert!(!accepts("힝힝", "하는"));
    // 일어서거나 몸을 젖히는 부사와 맥박이 뛰는 동사는 뜻이 다르다.
    assert!(!accepts("빨딱", "였다"));
    assert!(!accepts("뻘떡", "였다"));
    // 할기족족은 성난 눈빛을 나타내는 형용사에만 연결된다.
    assert!(!accepts("할기족족", "하는"));
    // 단형 한닥은 어근이고, 한종일하다는 시한을 정한다는 명사 뜻에 대응한다.
    assert!(!accepts("한닥", "거렸다"));
    assert!(!accepts("한종일", "하는"));
    // 해발쪽거리다는 북한어로만 확인되며 해쓱은 일반어에서 비자립 어근이다.
    assert!(!accepts("해발쪽", "거렸다"));
    assert!(!accepts("해쓱", "한"));
    assert!(!accepts("시큼시큼", "하는"));
    assert!(!accepts("시끌벅적", "하는"));
    assert!(!accepts("싱숭생숭", "하는"));
    assert!(!accepts("쌈박", "였"));
    assert!(!accepts("쌍그레", "거렸다"));
    // 소리가 나는 듯하다는 쌩하다와 사이가 소원하다는 쓰렁쓰렁하다는 형용사다.
    assert!(!accepts("쌩", "하는"));
    assert!(!accepts("쓰렁쓰렁", "하는"));
    // ‘한’은 동사의 과거 관형형으로도 성립한다. 같은 표기의 형용사는
    // 각각 별도 어근(219423, 215310, 283888·283892, 311655, 320141, 336768, 339256)에서 온다.
    for base in ["앙", "알알", "절절", "찡찡", "철벅", "치근치근", "컁컁"] {
        assert!(accepts(base, "한"), "{base}");
        assert!(
            attested_adverb_suffixes(base)
                .unwrap()
                .iter()
                .all(|suffix| suffix.pos == PredicatePos::Verb)
        );
    }
    assert!(!accepts("알록달록", "하는"));
    assert!(!accepts("어슴푸레", "하는"));
    assert!(!accepts("어석", "거렸"));
    assert!(!accepts("왁달박달", "하는"));
    assert!(!accepts("와사삭", "이는"));
    assert!(!accepts("와지끈뚝딱", "거렸"));
    // 표면이 고르지 않은 상태(430513)는 형용사여서 동사 현재형과 결합하지 않는다.
    assert!(!accepts("우둘투둘", "하는"));
    assert!(!accepts("우둘투둘", "한다"));
    assert!(!accepts("우두덩", "이는"));
    assert!(!accepts("왜뚤왜뚤", "하는"));
    assert!(!accepts("울긋불긋", "하는"));
    assert!(!accepts("우묵", "한다"));
    assert!(!accepts("욱", "거렸다"));
    assert!(!accepts("울컥", "거렸"));
    assert!(!accepts("움푹", "하는"));
    assert!(!accepts("월등", "한다"));
    assert!(!accepts("웩웩", "거렸"));
    assert!(!accepts("유들유들", "한다"));
    assert!(!accepts("으슴푸레", "하는"));
    assert!(!accepts("일렁일렁", "댔다"));
    assert!(!accepts("잉잉", "거렸"));
    // 다리를 저는 잘록거리다의 어근과 모양을 나타내는 부사 잘록을 구분한다.
    assert!(!accepts("잘록", "거렸다"));
    assert!(!accepts("잘록", "하는"));
    assert!(!accepts("잘강", "였"));
    assert!(!accepts("짤깍", "였"));
    assert!(!accepts("짤각", "이"));
    assert!(!accepts("짤캉", "이"));
    assert!(!accepts("쩌벅", "였"));
    // 걷는 동작을 나타내는 단형 짤록은 어근이다.
    assert!(!accepts("짤록", "거렸다"));
    assert!(!accepts("짤록", "하는"));
    assert!(!accepts("쩌릿쩌릿", "하는"));
    // 다리를 저는 동작의 단형은 표준 사전에서 어근으로 쓰인다.
    assert!(!accepts("쩔뚝", "거렸다"));
    assert!(!accepts("쩔룩", "하는"));
    assert!(!accepts("쩔름", "댔다"));
    assert!(!accepts("쩔쑥", "거렸다"));
    assert!(!accepts("쩔걱", "이"));
    assert!(!accepts("쩔컹", "였"));
    // 쭈물은 어근이고 쫘르르거리다와 쭈룩대다는 북한어다.
    assert!(!accepts("쭈물", "거렸다"));
    assert!(!accepts("쫘르르", "거렸다"));
    assert!(!accepts("쭈룩", "댔다"));
    assert!(!accepts("쭈글쭈글", "하는"));
    // 찔뚝은 어근이며 찔룩의 보행 동사는 북한어다.
    assert!(!accepts("찔뚝", "거렸다"));
    assert!(!accepts("찔룩", "하는"));
    assert!(!accepts("쭐깃쭐깃", "하는"));
    assert!(!accepts("차곡차곡", "하는"));
    assert!(!accepts("차분차분", "하는"));
    assert!(!accepts("차닥", "거렸다"));
    assert!(!accepts("찰각", "이"));
    assert!(!accepts("찰카닥", "였다"));
    assert!(!accepts("찰파닥", "였다"));
    assert!(!accepts("천야만야", "하는"));
    assert!(!accepts("철상철하", "하는"));
    // 처덕과 천덩의 단형은 어근이며 중첩형은 독립 부사다.
    assert!(!accepts("처덕", "거렸다"));
    assert!(!accepts("천덩", "댔다"));
    assert!(!accepts("칠렁", "거렸다"));
    assert!(!accepts("캐들", "댔다"));
    assert!(!accepts("캄캄", "하는"));
    assert!(!accepts("충충", "하는"));
    // 쿵작은 어근이고, 쿠렁쿠렁의 표준 부표제는 형용사다.
    assert!(!accepts("쿵작", "거렸다"));
    assert!(!accepts("쿠렁쿠렁", "하는"));
    // 타닥은 어근이고 부사는 타닥타닥이다. 큼직큼직의 부표제는 형용사다.
    assert!(!accepts("타닥", "거렸다"));
    assert!(!accepts("큼직큼직", "하는"));
    // 단형 터벅은 어근이고, 탱글탱글의 부표제는 형용사다.
    assert!(!accepts("터벅", "거렸다"));
    assert!(!accepts("탱글탱글", "하는"));
    // 토닥과 투드럭은 단형 어근이다. 토실토실은 형용사에만 연결된다.
    assert!(!accepts("토닥", "거렸다"));
    assert!(!accepts("투드럭", "댔다"));
    assert!(!accepts("토실토실", "하는"));
    // 판둥은 단형 어근이고 팍팍거리다는 북한어다. 팅팅하다는 형용사다.
    assert!(!accepts("판둥", "거렸다"));
    assert!(!accepts("팍팍", "거렸다"));
    assert!(!accepts("팅팅", "하는"));
    // 퍼들은 단형 어근이고, 퍼뜩대다는 북한어다. 펑하다는 마작 감탄사에서 파생한다.
    assert!(!accepts("퍼들", "거렸다"));
    assert!(!accepts("퍼뜩", "댔다"));
    assert!(!accepts("펑", "하는"));
    // 폭삭거리다와 폭삭대다, 동사 포슬포슬하다는 북한어로만 확인된다.
    assert!(!accepts("폭삭", "거렸다"));
    assert!(!accepts("폭삭", "댔다"));
    assert!(!accepts("포슬포슬", "하는"));
    // 떨림을 나타내는 푸들과 눈이 내리는 푸설은 단형이 어근이다.
    assert!(!accepts("푸들", "거렸다"));
    assert!(!accepts("푸설", "거렸다"));
    // 푹석대다는 북한어에서만 확인된다.
    assert!(!accepts("푹석", "댔다"));
    // 단형 잘쏙은 보행과 굴곡 모두 어근이고 반복형에는 독립 부사가 있다.
    assert!(!accepts("잘쏙", "거렸다"));
    assert!(!accepts("잘쏙", "한"));
    assert!(!accepts("잘칵", "였"));
    // 저릿은 어근이고 반복형은 저린 상태를 나타내는 부사다.
    assert!(!accepts("저릿", "한"));
    assert!(!accepts("저릿저릿", "하는"));
    assert!(!accepts("저벅", "였"));
    // 절뚝은 일반어 어근이고 절뚝절뚝은 독립 부사다.
    assert!(!accepts("절뚝", "거렸다"));
    assert!(!accepts("절퍽", "였"));
    // 정도를 나타내는 좀의 부표제는 형용사이고 족족에는 거리다와 대다만 붙는다.
    assert!(!accepts("좀", "하는"));
    assert!(!accepts("족족", "하는"));
    assert!(!accepts("주억", "였"));
    // 줄깃줄깃과 지르르는 형용사만, 지끈은 거리다와 대다만 결합한다.
    assert!(!accepts("줄깃줄깃", "하는"));
    assert!(!accepts("지르르", "하는"));
    assert!(!accepts("지끈", "하는"));
    assert!(!accepts("지적지적", "하는"));
    assert!(!accepts("질룩질룩", "하는"));
    assert!(!accepts("질쑥질쑥", "하는"));
    // 짜르르하다와 징글징글하다는 형용사다.
    assert!(!accepts("짜르르", "하는"));
    assert!(!accepts("징글징글", "하는"));
    // 웽겅젱겅의 거리다·대다는 북한어로만 확인된다.
    assert!(!accepts("웽겅젱겅", "댔다"));
    assert!(!accepts("웽겅젱겅", "거렸다"));
    // 급한 성미를 나타내는 형용사에는 대응하는 부사 뜻이 없다.
    for base in ["월커덕", "월컥"] {
        assert!(
            attested_adverb_suffixes(base)
                .unwrap()
                .iter()
                .all(|s| s.pos.is_action())
        );
    }
    // 부사 458104의 세 소리는 동사에만 대응한다. 서먹한 관계는 형용사다.
    assert!(
        attested_adverb_suffixes("어석버석")
            .unwrap()
            .iter()
            .all(|suffix| suffix.pos == PredicatePos::Verb)
    );
    // 얼룩덜룩하다(461591)와 얽둑얽둑하다(225288)는 상태를 나타낸다.
    assert!(!accepts("얼룩덜룩", "하는"));
    assert!(!accepts("얽둑얽둑", "하는"));
    // 부사 엄매(392179)는 소 울음이고 엄매하다(219663, 219665)는 장사와 모호함을 뜻한다.
    assert!(!accepts("엄매", "했다"));
    assert!(!accepts("안", "됐"));
    assert!(!accepts("안절부절", "하다"));
    assert!(!accepts("노릇노릇", "하는"));
    assert!(!accepts("늘씬", "하는"));
    assert!(!accepts("다락다락", "하는"));
    assert!(!accepts("다직", "하는"));
    assert!(!accepts("달리", "거리는"));
    assert!(!accepts("덜", "하는"));
    assert!(!accepts("당실", "한"));
    assert!(!accepts("대거", "하고"));
    assert!(!accepts("돌연", "하는"));
    assert!(!accepts("둥실", "하는"));
    assert!(!accepts("들쭉날쭉", "하는"));
    assert!(!accepts("떼꾼떼꾼", "하는"));
    // 뚱뚱하다(100809)는 몸이나 일부가 부푼 상태를 나타낸다.
    assert!(!accepts("뚱뚱", "하는"));
    // 만분하다(109068)의 어기는 나누는 일을 뜻하는 명사다.
    assert!(!accepts("만분", "하고"));
    // 멍멍하다의 상태 어근과 개 짖는 소리의 부사를 구별한다.
    assert!(!accepts("멍멍", "한"));
    // 부사 못은 뒤 용언과 어절을 나눈다.
    assert!(!accepts("못", "했다"));
    // 냄새를 나타내는 몰칵몰칵하다와 촉감의 물씬하다는 형용사다.
    assert!(!accepts("몰칵몰칵", "하는"));
    assert!(!accepts("물씬", "하는"));
    // 발그레하다(138148)는 빛깔을 나타내는 형용사다.
    assert!(!accepts("발그레", "하는"));
    // 발발하다의 어기는 사건 발생을 뜻하는 명사 또는 기세와 활기의 어근이다.
    assert!(!accepts("발발", "하고"));
    // 배주룩하다(141205)는 새순처럼 끝이 내민 상태를 나타낸다.
    assert!(!accepts("배주룩", "하는"));
    // 버럭버럭하다(142361)의 동작을 단일형의 다른 접미사로 옮기지 않는다.
    assert!(!accepts("버럭", "대는"));
    // 벌그레하다(140215)와 보송보송하다(433579)는 상태를 나타내는 형용사다.
    assert!(!accepts("벌그레", "하는"));
    assert!(!accepts("보송보송", "하는"));
    // 벌럭벌럭하다(우리말샘 168138)는 북한어다.
    assert!(!accepts("벌럭벌럭", "하고"));
    // 봉긋하다(148188)와 부득이하다(149896)는 형용사다.
    assert!(!accepts("봉긋", "하는"));
    assert!(!accepts("부득이", "하는"));
    // 부부하다의 장부 기록과 책봉 동사는 명사에서 파생한다.
    assert!(!accepts("부부", "하는"));
    // 부사에서 이어지는 확실함과 시일의 가까움은 형용사다.
    assert!(!accepts("분명", "하는"));
    assert!(!accepts("불원", "하는"));
    // 비주룩은 물체 끝이 나온 상태를 나타낸다.
    assert!(!accepts("비주룩", "하는"));
    // 비줄비줄하다(우리말샘 497806)는 북한어다.
    assert!(!accepts("비줄비줄", "하고"));
    // 머릿결에 윤기가 도는 상태는 형용사다.
    assert!(!accepts("빤드르르", "하는"));
    // 빠질빠질하다(우리말샘 12354, 43659)는 북한어다.
    assert!(!accepts("빠질빠질", "하고"));
    // 빼곡은 공간에 가득 찬 상태를 나타내는 형용사에 연결된다.
    assert!(!accepts("빼곡", "하는"));
    // 뽀송뽀송하다(168688)와 뾰롱뾰롱하다(156999)는 상태를 나타낸다.
    assert!(!accepts("뽀송뽀송", "하는"));
    assert!(!accepts("뾰롱뾰롱", "하는"));
    // 뾰조록하다(437908)는 물체 끝의 모양을 나타내는 형용사다.
    assert!(!accepts("뾰조록", "하는"));
    // 뾰쭉하다(우리말샘 351103)는 북한어다.
    assert!(!accepts("뾰쭉", "한"));
    // 사뿐하다(171556)는 움직임이 가벼운 상태를 나타내는 형용사다.
    assert!(!accepts("사뿐", "하는"));
    // 삭독거리다(우리말샘 186147)는 북한어다.
    assert!(!accepts("삭독", "거렸다"));
    // 새큰새큰하다(175713)와 샤방샤방하다(우리말샘 680419)는 상태를 나타낸다.
    assert!(!accepts("새큰새큰", "하는"));
    assert!(!accepts("샤방샤방", "하는"));
    // 섬찍은 섬뜩으로 바로잡는 표기다(185279).
    assert!(!accepts("섬찍", "한"));
    // 수북수북하다(표준국어대사전 449046)는 상태를 나타내는 형용사다.
    assert!(!accepts("수북수북", "하는"));
    // 표준국어대사전 164081과 440592가 지시하는 표기는 뺘드득과 뺜죽뺜죽이다.
    assert!(!accepts("빼드득", "하고"));
    assert!(!accepts("뺀죽뺀죽", "하고"));
    // 떨떨하다의 형용사(418962)는 바퀴 소리 부사에서 파생하지 않는다.
    let suffixes = attested_adverb_suffixes("떨떨").unwrap();
    assert!(
        suffixes
            .iter()
            .all(|suffix| suffix.pos == PredicatePos::Verb)
    );
    // 딱딱하다(97605)는 소리 부사와 구별되는 어근(97604)에 연결된다.
    assert!(!accepts("딱딱", "한"));
    // 돌돌하다(86063)와 덩실하다(83561)는 같은 표기의 어근에서 온다.
    assert!(!accepts("돌돌", "한"));
    assert!(!accepts("덩실", "한"));
    for base in ["끈적끈적", "나긋나긋", "넓적넓적", "넓죽넓죽"] {
        assert!(!accepts(base, "하는"));
    }
    // 가득하다02의 동사 어기는 명사이고, 가일층·각설의 명사 파생도 부사로 옮기지 않는다.
    for base in ["가득", "가일층", "각설"] {
        assert!(!accepts(base, "하는"), "{base}");
    }
    // 옷이 짧은 겅둥하다(16998)는 같은 표기의 어근에서 온다.
    assert!(!accepts("겅둥", "하다"));
    assert!(!accepts("겅성드뭇", "하는"));
    assert!(!accepts("고들고들", "하는"));
    assert!(!accepts("고들고들", "되는"));
    assert!(!accepts("고리", "됐"));
    for base in ["고분고분", "고질고질"] {
        assert!(!accepts(base, "하는"));
        assert!(!accepts(base, "대다"));
    }
    assert!(!accepts("골골", "되다"));
    assert!(!accepts("괴연", "하는"));
    assert!(!accepts("곱실", "되었다"));
    assert!(!accepts("구구", "하게"));
    assert!(!accepts("구슬구슬", "하는"));
    assert!(!accepts("구질구질", "하는"));
    assert!(!accepts("고슬고슬", "하는"));
    assert!(!accepts("결국", "하고"));
    assert!(!accepts("각설", "하고"));
    assert!(!accepts("강종강종", "하고"));
    assert!(!accepts("굽슬굽슬", "하는"));
    assert!(!accepts("굽신", "되었다"));
    assert!(!accepts("그득", "하는"));
    assert!(!accepts("그러저러", "하는"));
    assert!(!accepts("그만", "되다"));
    assert!(!accepts("글썽", "되다"));
    assert!(!accepts("근질근질", "거리다"));
    assert!(!accepts("급거", "하는"));
    assert!(!accepts("기세등등", "하는"));
    assert!(!accepts("기웃", "되다"));
    assert!(!accepts("길쭉길쭉", "하는"));
    assert!(!accepts("까끌까끌", "하는"));
    assert!(!accepts("까딱", "되다"));
    assert!(!accepts("까뭇까뭇", "하는"));
    assert!(!accepts("까슬까슬", "하는"));
    assert!(!accepts("깍", "거리다"));
    assert!(!accepts("깐질깐질", "하는"));
    assert!(!accepts("깜깜", "하는"));
    assert!(!accepts("깜짝", "되다"));
    assert!(!accepts("깡충", "하다"));
    assert!(!accepts("껑청", "하는"));
    assert!(!accepts("꺽꺽", "하는"));
    assert!(!accepts("껑충", "하다"));
    assert!(!accepts("꼬박", "되다"));
    assert!(!accepts("꼬장꼬장", "하는"));
    assert!(!accepts("꼼꼼", "하는"));
    assert!(!accepts("꼼짝", "되다"));
    assert!(!accepts("꽹", "하다"));
    assert!(!accepts("꿀떡", "되다"));
    // 표준 249925와 470487은 상태를 나타내는 형용사다.
    for base in ["우둘우둘", "으스스"] {
        assert!(accepts(base, "한"));
        assert!(!accepts(base, "하는"));
    }
    // 표준 276480의 258085와 432689는 형용사와 동사로 나뉜다.
    assert!(accepts("잘팍잘팍", "한"));
    assert!(accepts("잘팍잘팍", "하는"));
}

#[cfg(test)]
#[test]
fn adverb_components_accept_particles_only_after_nominalization() {
    let accepts = |base, tail: &'static str| {
        ConstraintResolver::has_attested_adverb_predicate_component(base, || Some(tail))
    };
    for (base, tail) in [
        ("겅성드뭇", "함을"),
        ("가득", "함이"),
        ("가까이", "하기는"),
        ("갸웃", "거리기도"),
        ("겅둥", "댐을"),
    ] {
        assert!(accepts(base, tail), "{base}{tail}");
    }
    // 잘못된 조사 이형태나 미완성 어미 뒤의 조사는 명사형 근거가 되지 않는다.
    for tail in ["함가", "하기을", "했을을", "함을것"] {
        assert!(!accepts("가득", tail), "{tail}");
    }
}

#[cfg(test)]
const ADVERB_SUFFIXES: [&AdverbSuffix; 7] = [
    &GEORIDA,
    &DAEDA,
    &DOEDA,
    &DOEDA_ADJECTIVE,
    &IDA_VERB,
    &HA_VERB,
    &HA_ADJECTIVE,
];

#[cfg(test)]
#[test]
fn adverb_suffix_filter_preserves_every_generated_anchor() {
    // 거리다의 활용과 앞말이 있어야 생기는 축약은 하다 접미사의 활용 생성을 건너뛴다.
    for tail in ["거려", "거렸다", "건대", "컨대", "치", "토록"] {
        assert!(!adverb_suffix_may_start("하다", tail), "{tail}");
    }
    assert!(
        ADVERB_PREDICATE_COMPONENTS
            .entries
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    for suffix in ADVERB_SUFFIXES {
        let (lemma, pos) = (suffix.lemma, suffix.pos);
        let entry = adverb_suffix_entry(lemma, pos);
        for form in crate::generate_predicate_branches(&entry).unwrap() {
            assert!(
                adverb_suffix_may_start(lemma, &form.anchor),
                "{lemma} {}",
                form.anchor
            );
        }
    }
}

fn adverb_suffix_entry(lemma: &str, pos: PredicatePos) -> crate::PredicateEntry {
    let alternation = if lemma.ends_with("하다") {
        LexicalAlternation::Ha
    } else {
        LexicalAlternation::Regular
    };
    crate::PredicateEntry::new(lemma, pos, alternation)
}

#[test]
fn adverb_lookup_preserves_all_entries_and_rejects_longer_words() {
    let table = &ADVERB_PREDICATE_COMPONENTS;
    assert_eq!(table.entries.len(), table.masks.len());
    for (&base, &mask) in table.entries.iter().zip(table.masks) {
        let suffixes = table.suffixes[usize::from(mask)];
        assert!(!suffixes.is_empty());
        assert_eq!(suffixes.len(), usize::try_from(mask.count_ones()).unwrap());
        assert!(
            std::ptr::eq(attested_adverb_suffixes(base).unwrap(), suffixes),
            "{base}"
        );
        // 첫 두 바이트가 같아도 어기 전체가 일치해야 한다.
        assert!(attested_adverb_suffixes(&format!("{base}x")).is_none());
    }
    for other in ["", "a", "가", "힣!"] {
        assert!(attested_adverb_suffixes(other).is_none());
    }
}

fn attested_adverb_suffixes(base: &str) -> Option<&'static [&'static AdverbSuffix]> {
    let [lead @ 0xea..=0xed, next, ..] = *base.as_bytes() else {
        return None;
    };
    // 가(U+AC00)부터 64음절 단위로 묶은 UTF-8 접두 구간을 찾는다.
    let prefix = usize::from(lead & 0x0f) * 64 + usize::from(next & 0x3f);
    let index = prefix.checked_sub('가' as usize / 64)?;
    let table = &ADVERB_PREDICATE_COMPONENTS;
    // 둘째 음절의 8·9번 비트는 UTF-8 다섯째 바이트의 2·3번 비트다.
    // 한 음절은 첫 마스크를 쓴다. 같은 길이의 ‘찰가닥’과 ‘찰파닥’도 구분된다.
    let group = base.as_bytes().get(4).map_or(0, |byte| (byte >> 2) & 3);
    let ends = table.ends.get(index)?[usize::from(group)];
    if ends == 0 {
        return None;
    }
    // 같은 끝 바이트라도 어기와 중첩형을 구분할 수 있도록 길이를 더한다.
    // 비트가 겹치면 아래에서 어기 전체를 비교한다.
    let bit = (usize::from(*base.as_bytes().last()?) + base.len()) % 64;
    if ends & (1 << bit) == 0 {
        return None;
    }
    let entries = &table.entries[table.starts[index]..table.starts[index + 1]];
    entries
        .binary_search(&base)
        .ok()
        .map(|offset| table.suffixes[usize::from(table.masks[table.starts[index] + offset])])
}

impl ConstraintResolver {
    /// 단어 전체가 용언 결합을 확인한 부사 어기인지 검사한다.
    #[must_use]
    pub fn is_attested_adverb_base(base: &str) -> bool {
        attested_adverb_suffixes(base).is_some()
    }

    /// 부사 뒤에 사전에서 확인한 접미사와 어미가 이어져 어절이 완성되는지 확인한다.
    #[must_use]
    pub fn has_attested_adverb_predicate_component<S: AsRef<str>>(
        base: &str,
        normalized_tail: impl FnOnce() -> Option<S>,
    ) -> bool {
        let Some(suffixes) = attested_adverb_suffixes(base) else {
            return false;
        };
        let Some(tail) = normalized_tail() else {
            return false;
        };
        let tail = tail.as_ref();
        suffixes.iter().any(|suffix| suffix.matches(tail))
    }
}

impl AdverbSuffix {
    #[inline]
    fn matches(&self, tail: &str) -> bool {
        let (lemma, pos) = (self.lemma, self.pos);
        if !adverb_suffix_may_start(lemma, tail) {
            return false;
        }
        // 기본형과 공통 어미는 모든 접미사에 같은 방식으로 생성된다.
        if tail == lemma {
            return true;
        }
        if let Some(stem) = lemma.strip_suffix('다')
            && let Some(ending) = tail.strip_prefix(stem)
        {
            if crate::predicate::is_fixed_stem_ending(ending) {
                return true;
            }
            // 부사 파생 접미사는 모두 기본 어간에 명사형 -기를 붙일 수 있다.
            if ending.starts_with(crate::predicate::NOMINALIZER_GI_SURFACE)
                && matches_gi_with_particles(tail, stem.len())
            {
                return true;
            }
            // 받침 없는 규칙 어간의 현재 관형형은 활용 생성과 같은 품사 제약을 쓴다.
            if !stem.ends_with(crate::has_final) {
                if ending == "는" {
                    return crate::predicate::allows_regular_adnominal_neun(lemma, pos, stem);
                }
                // 모음으로 끝나는 접미사는 -으- 없이 어간에 어미가 바로 붙는다.
                if crate::predicate::unprefixed_terminal_endings(pos).any(|e| e.surface == ending) {
                    return true;
                }
            }
        }
        if self.forms.get().is_none()
            && let Some(matched) = self.match_inflection(tail)
        {
            return matched;
        }
        let forms = self.forms.get_or_init(|| {
            crate::generate_predicate_branches(&adverb_suffix_entry(lemma, pos))
                .expect("valid predicate suffix")
        });
        matches_attached_predicate(tail, forms)
    }

    #[inline(never)]
    fn match_inflection(&self, tail: &str) -> Option<bool> {
        use crate::hangul::{
            JONG_MIEUM, JONG_NIEUN, JONG_NONE, JONG_RIEUL, JONG_SSANGSIOT, compose_syllable,
        };
        let stem = self.lemma.strip_suffix('다').expect("predicate suffix");
        let last = tail
            .get(..stem.len())
            .and_then(|s| s.chars().next_back())
            .and_then(crate::hangul::decompose_syllable)?;
        // 규칙 모음 어간의 명사형 -ㅁ, 관형형 -ㄴ·-ㄹ과 동작 동사의 현재 평서형 -ㄴ다.
        if matches!(last.jongseong, JONG_MIEUM | JONG_NIEUN | JONG_RIEUL) {
            let mut chars = stem.chars();
            let base = chars.next_back();
            if !tail.starts_with(chars.as_str())
                || compose_syllable(crate::hangul::Syllable {
                    jongseong: JONG_NONE,
                    ..last
                }) != base
            {
                return None;
            }
            let rest = &tail[stem.len()..];
            if rest.is_empty() {
                return Some(true);
            }
            if last.jongseong == JONG_MIEUM {
                return has_grammatical_particle_chain(&tail[..stem.len()], rest).then_some(true);
            }
            if last.jongseong != JONG_NIEUN {
                return None;
            }
            let following = rest.strip_prefix('다')?;
            if following.is_empty() {
                return Some(self.pos.is_action());
            }
            // 평서형 뒤의 인용·조건 등은 기존 연쇄가 끝까지 일치할 때만 확정한다.
            if !self.pos.is_action() {
                return None;
            }
            let anchor = &tail[..tail.len() - following.len()];
            let matched = crate::verify_predicate_continuation(
                crate::ContinuationState::Declarative,
                self.pos,
                anchor,
                following,
            )?;
            return (matched.token_end == tail.len()).then_some(true);
        }
        if last.jongseong != JONG_NONE
            && (last.jongseong != JONG_SSANGSIOT || tail.len() == stem.len())
        {
            return None;
        }
        // 모음 어미와 과거형은 접미사마다 한 번만 생성해 모든 어기에서 공유한다.
        let aeo = self.aeo.get_or_init(|| {
            let mut forms = Vec::new();
            let entry = adverb_suffix_entry(self.lemma, self.pos);
            crate::predicate::compile_aeo_and_past(&entry, stem, &mut forms)
                .expect("valid predicate suffix");
            forms
        });
        aeo.iter()
            .any(|form| {
                completes_attached_predicate(tail, form) && matches_predicate_branch(tail, form)
            })
            .then_some(true)
    }
}

// 접미사마다 공유하는 조사 검사를 어미 비교 루프 밖에 둔다.
#[inline(never)]
fn matches_gi_with_particles(tail: &str, stem_len: usize) -> bool {
    let (host, particles) =
        tail.split_at(stem_len + crate::predicate::NOMINALIZER_GI_SURFACE.len());
    particles.is_empty() || has_grammatical_particle_chain(host, particles)
}

#[cfg(test)]
#[test]
fn adverb_suffix_aeo_and_past_match_without_all_forms() {
    for (template, connective, past) in [
        (&GEORIDA, "거려", "거렸"),
        (&DAEDA, "대", "댔"),
        (&DOEDA, "돼", "됐"),
        (&DOEDA_ADJECTIVE, "돼", "됐"),
        (&IDA_VERB, "여", "였"),
        (&HA_VERB, "해", "했"),
        (&HA_ADJECTIVE, "하여", "하였"),
    ] {
        let suffix = AdverbSuffix::new(template.lemma, template.pos);
        let forms =
            crate::generate_predicate_branches(&adverb_suffix_entry(template.lemma, template.pos))
                .unwrap();
        for tail in [
            connective.to_owned(),
            format!("{connective}서"),
            format!("{past}다"),
        ] {
            assert!(matches_attached_predicate(&tail, &forms), "{tail}");
            assert!(suffix.matches(&tail), "{tail}");
            assert!(suffix.forms.get().is_none(), "{tail}");
        }
        // 과거 선어말 어미만으로 끝나거나 뒤에 다른 단어가 붙으면 일치하지 않는다.
        for tail in [past.to_owned(), format!("{past}다사람")] {
            assert!(!matches_attached_predicate(&tail, &forms), "{tail}");
            assert!(!suffix.matches(&tail), "{tail}");
        }
    }
}

#[cfg(test)]
#[test]
fn adverb_suffix_mieum_checks_particles_without_building_all_forms() {
    for (template, host) in [
        (&GEORIDA, "거림"),
        (&DAEDA, "댐"),
        (&DOEDA, "됨"),
        (&DOEDA_ADJECTIVE, "됨"),
        (&IDA_VERB, "임"),
        (&HA_VERB, "함"),
        (&HA_ADJECTIVE, "함"),
    ] {
        let forms =
            crate::generate_predicate_branches(&adverb_suffix_entry(template.lemma, template.pos))
                .unwrap();
        for particle in ["", "을", "이", "에는", "으로도"] {
            let tail = format!("{host}{particle}");
            let suffix = AdverbSuffix::new(template.lemma, template.pos);
            assert!(matches_attached_predicate(&tail, &forms), "{tail}");
            assert!(suffix.matches(&tail), "{tail}");
            assert!(suffix.forms.get().is_none(), "{tail}");
        }
        // 받침과 맞지 않는 조사나 다른 어간의 명사형을 새로 허용하지 않는다.
        for tail in [
            format!("{host}를"),
            format!("{host}가"),
            "감으로".to_owned(),
        ] {
            let suffix = AdverbSuffix::new(template.lemma, template.pos);
            assert_eq!(
                suffix.matches(&tail),
                matches_attached_predicate(&tail, &forms),
                "{tail}"
            );
        }
    }
}

#[cfg(test)]
#[test]
fn adverb_suffix_gi_uses_the_same_particle_chain_without_building_all_forms() {
    for template in ADVERB_SUFFIXES {
        let suffix = AdverbSuffix::new(template.lemma, template.pos);
        let stem = template.lemma.strip_suffix('다').unwrap();
        let forms =
            crate::generate_predicate_branches(&adverb_suffix_entry(template.lemma, template.pos))
                .unwrap();
        for ending in ["기에", "기도", "기를", "기에는", "기"] {
            let tail = format!("{stem}{ending}");
            assert!(matches_attached_predicate(&tail, &forms), "{tail}");
            assert!(suffix.matches(&tail), "{tail}");
            assert!(suffix.forms.get().is_none(), "{tail}");
        }
        // 모음 뒤의 잘못된 조사와 다른 활용이 가능한 꼬리를 전체 생성 결과와 대조한다.
        for ending in [
            "기을",
            "기은",
            "기와는",
            "기라도",
            "기만큼",
            "기에는요",
            "기다",
        ] {
            let tail = format!("{stem}{ending}");
            assert_eq!(
                suffix.matches(&tail),
                matches_attached_predicate(&tail, &forms),
                "{tail}"
            );
        }
    }
}

#[cfg(test)]
#[test]
fn vowel_stem_declaratives_use_the_action_constraint_without_building_all_forms() {
    for (template, tail) in [
        (&GEORIDA, "거린다"),
        (&DAEDA, "댄다"),
        (&DOEDA, "된다"),
        (&DOEDA_ADJECTIVE, "된다"),
        (&IDA_VERB, "인다"),
        (&HA_VERB, "한다"),
        (&HA_ADJECTIVE, "한다"),
    ] {
        let suffix = AdverbSuffix::new(template.lemma, template.pos);
        let forms =
            crate::generate_predicate_branches(&adverb_suffix_entry(template.lemma, template.pos))
                .unwrap();
        let expected = matches_attached_predicate(tail, &forms);
        assert_eq!(expected, template.pos.is_action(), "{tail}");
        assert_eq!(suffix.matches(tail), expected, "{tail}");
        assert!(suffix.forms.get().is_none(), "{tail}");
        for ending in ["고", "면", "는", "면서"] {
            let extended = format!("{tail}{ending}");
            let fresh = AdverbSuffix::new(template.lemma, template.pos);
            assert_eq!(
                fresh.matches(&extended),
                matches_attached_predicate(&extended, &forms),
                "{extended}"
            );
            if template.pos.is_action() {
                assert!(fresh.forms.get().is_none(), "{extended}");
            }
        }
        // 어간이 다르거나 인용형·과거형으로 연장되면 각각의 전체 활용 판정을 따른다.
        for other in [
            "간다",
            "거닌다",
            "핸다",
            "한다고",
            "한다면",
            "했다",
            "된다면",
            "된다사람",
        ] {
            let fresh = AdverbSuffix::new(template.lemma, template.pos);
            assert_eq!(
                fresh.matches(other),
                matches_attached_predicate(other, &forms),
                "{other}"
            );
        }
    }
}

#[cfg(test)]
#[test]
fn vowel_stem_adnominals_match_without_generating_all_forms() {
    for (template, past, future) in [
        (&GEORIDA, "거린", "거릴"),
        (&DAEDA, "댄", "댈"),
        (&DOEDA, "된", "될"),
        (&DOEDA_ADJECTIVE, "된", "될"),
        (&IDA_VERB, "인", "일"),
        (&HA_VERB, "한", "할"),
        (&HA_ADJECTIVE, "한", "할"),
    ] {
        let suffix = AdverbSuffix::new(template.lemma, template.pos);
        let forms =
            crate::generate_predicate_branches(&adverb_suffix_entry(template.lemma, template.pos))
                .unwrap();
        for tail in [past, future] {
            assert!(matches_attached_predicate(tail, &forms), "{tail}");
            assert!(suffix.matches(tail), "{tail}");
            assert!(suffix.forms.get().is_none(), "{tail}");
        }
        // 받침만 같거나 관형형 뒤에 다른 명사가 이어지면 접미사 전체와 일치하지 않는다.
        for tail in [
            "간",
            "갈",
            "핸",
            "됄",
            "열",
            "고린",
            "거닐",
            &format!("{future}사람"),
        ] {
            assert!(!matches_attached_predicate(tail, &forms), "{tail}");
            assert!(!suffix.matches(tail), "{tail}");
        }
    }
}

#[cfg(test)]
#[test]
fn vowel_stem_endings_do_not_initialize_all_suffix_forms() {
    for template in ADVERB_SUFFIXES {
        let suffix = AdverbSuffix::new(template.lemma, template.pos);
        let stem = template.lemma.strip_suffix('다').unwrap();
        let forms =
            crate::generate_predicate_branches(&adverb_suffix_entry(template.lemma, template.pos))
                .unwrap();
        for ending in ["면", "며", "려면", "려", "려든"] {
            let tail = format!("{stem}{ending}");
            let expected = matches_attached_predicate(&tail, &forms);
            if !matches!(ending, "려" | "려든") || template.pos.is_action() {
                assert!(expected, "{tail}");
                assert!(suffix.matches(&tail), "{tail}");
                assert!(suffix.forms.get().is_none(), "{tail}");
            }
        }
        // 동사 전용 어미를 형용사에 허용하는지 전체 생성 결과와 대조한다.
        for ending in ["려", "려든"] {
            let tail = format!("{stem}{ending}");
            assert_eq!(
                suffix.matches(&tail),
                matches_attached_predicate(&tail, &forms),
                "{tail}"
            );
        }
    }
}

fn matches_attached_predicate(surface: &str, forms: &[crate::SurfaceBranchSpec]) -> bool {
    forms.iter().any(|form| {
        completes_attached_predicate(surface, form) && matches_predicate_branch(surface, form)
    }) || surface.char_indices().skip(1).any(|(split, _)| {
        let (host, particles) = surface.split_at(split);
        (host.ends_with('기')
            || host
                .chars()
                .next_back()
                .and_then(crate::hangul::decompose_syllable)
                .is_some_and(|s| s.jongseong == crate::hangul::JONG_MIEUM))
            && has_grammatical_particle_chain(host, particles)
            && forms.iter().any(|form| {
                matches_predicate_branch_with_ending(host, form, |ending| {
                    ending.is_some_and(|rule| {
                        matches!(
                            rule.as_str(),
                            "ending.nominalizer" | "ending.nominalizer-gi"
                        )
                    })
                })
            })
    })
}

fn matches_predicate_branch(text: &str, form: &crate::SurfaceBranchSpec) -> bool {
    matches_predicate_branch_with_ending(text, form, |_| true)
}

fn completes_attached_predicate(text: &str, form: &crate::SurfaceBranchSpec) -> bool {
    !(form.anchor.as_ref() == text
        && matches!(
            form.continuation,
            crate::ContinuationState::Past | crate::ContinuationState::Future
        ))
}

fn has_required_terminal_ending(
    endings: &[StructuralPos],
    required: Option<StructuralPos>,
) -> bool {
    endings.last().is_some_and(|ending| {
        *ending != StructuralPos::EP && required.is_none_or(|tag| *ending == tag)
    })
}

fn can_append_ending(endings: &[StructuralPos]) -> bool {
    endings.iter().all(|pos| {
        pos.is_ending()
            && !matches!(
                *pos,
                StructuralPos::EC | StructuralPos::EF | StructuralPos::ETM | StructuralPos::ETN
            )
    })
}

fn matches_predicate_branch_with_ending(
    text: &str,
    form: &crate::SurfaceBranchSpec,
    accepts: impl FnOnce(Option<&crate::RuleId>) -> bool,
) -> bool {
    text.strip_prefix(form.anchor.as_ref()).is_some_and(|tail| {
        if tail.is_empty() {
            return (!form.rule_path.is_empty() || form.anchor.ends_with('다'))
                && accepts(form.rule_path.last());
        }
        crate::verify_predicate_continuation(form.continuation, form.pos, &form.anchor, tail)
            .is_some_and(|matched| {
                matched.token_end == text.len()
                    && accepts(matched.rule_path.last().or_else(|| form.rule_path.last()))
            })
    })
}

const DURATION_NOUNS: &[&str] = &[
    "하루",
    "이틀",
    "사흘",
    "나흘",
    "닷새",
    "엿새",
    "이레",
    "여드레",
    "아흐레",
    "열흘",
    "보름",
    "반달",
    "반년",
];

const DURATION_UNITS: &[&str] = &[
    "밀리초",
    "주일",
    "개월",
    "시간",
    "세기",
    "년",
    "해",
    "달",
    "주",
    "일",
    "날",
    "분",
    "초",
];

// Numeric senses attested by the pinned Korean Basic Dictionary and licensed
// in digit-led unit constructions.
const DICTIONARY_NUMERIC_UNITS: &[&str] = &[
    "가닥",
    "가래",
    "게임",
    "계단",
    "곡조",
    "굽이",
    "기가",
    "까풀",
    "꺼풀",
    "꼬치",
    "꿰미",
    "끼니",
    "날",
    "낱",
    "년대",
    "년도",
    "대접",
    "도막",
    "돌림",
    "동강",
    "드럼",
    "떨기",
    "뙈기",
    "메가",
    "박스",
    "발자국",
    "보시기",
    "봉",
    "분기",
    "사단",
    "사리",
    "삼태기",
    "섬지기",
    "세기",
    "스푼",
    "쌈지",
    "알갱이",
    "연대",
    "음절",
    "인분",
    "자락",
    "젓갈",
    "제곱킬로미터",
    "종",
    "종지",
    "죽",
    "차시",
    "책",
    "컵",
    "타래",
    "탄",
    "패",
    "페이지",
    "평방미터",
    "평방킬로미터",
    "표",
    "학점",
    "항",
    "행",
    "호봉",
];

const NOMINAL_DERIVATIONS: &[(&str, &str, &str)] =
    include!(concat!(env!("OUT_DIR"), "/nominal_derivations.rs"));
include!("../../../../data/rules/stdict-attested-nominal-suffix-usages.rs");
include!("../../../../data/rules/stdict-bound-si-hosts.rs");

impl ConstraintResolver {
    /// 표준 469673의 연결 어미 뒤 지정사. 단순히 '서'로 끝나는 다른 연결형은 제외한다.
    #[must_use]
    pub fn has_causal_copula_host(&self, host: &str) -> bool {
        let Some(base) = host.strip_suffix('서') else {
            return false;
        };
        let mut attested = false;
        self.resource.exact_positions(host.as_bytes(), |positions| {
            attested |= matches!(
                positions,
                [
                    StructuralPos::VV | StructuralPos::VA,
                    StructuralPos::EC,
                    StructuralPos::VCP
                ]
            );
        });
        if attested
            || super::lexical::derived_predicate_path(&self.resource, host, |_, endings, tail| {
                endings == [StructuralPos::EC, StructuralPos::VCP] && tail.is_empty()
            })
        {
            return true;
        }
        if !ends_in_vowel_connective_surface(base) {
            return false;
        }
        if has_exact_sequence(&self.resource, "서", &[StructuralPos::EC])
            && [StructuralPos::VV, StructuralPos::VA]
                .into_iter()
                .any(|pos| has_exact_sequence(&self.resource, base, &[pos, StructuralPos::EC]))
        {
            return true;
        }
        let Some(stem) = base.strip_suffix(['아', '어']) else {
            return false;
        };
        let Some(last) = stem.chars().next_back().and_then(decompose_syllable) else {
            return false;
        };
        // 성분의 품사만으로 어간 교체를 판정할 수 없는 받침은 활용형 근거가 필요하다.
        use crate::hangul::{JONG_BIEUP, JONG_DIGEUT, JONG_HIEUH, JONG_NONE, JONG_SIOT};
        if last.jongseong == JONG_NONE
            || !has_exact_sequence(&self.resource, &host[stem.len()..], &[StructuralPos::EC])
        {
            return false;
        }
        let needs_evidence = matches!(
            last.jongseong,
            JONG_DIGEUT | JONG_BIEUP | JONG_SIOT | JONG_HIEUH
        );
        [
            (StructuralPos::VV, REGULAR_VV_CONNECTIVES),
            (StructuralPos::VA, REGULAR_VA_CONNECTIVES),
        ]
        .into_iter()
        .any(|(pos, forms)| {
            let licensed = if needs_evidence {
                forms.binary_search(&base).is_ok()
            } else {
                crate::predicate::is_light_vowel(last.jungseong) == base.ends_with('아')
            };
            if !licensed || has_exact_sequence(&self.resource, stem, &[pos]) {
                return licensed;
            }
            // 두 사전의 전체 활용과 후행 동사 활용을 모두 확인한 뒤 분절을 검사한다.
            needs_evidence
                && pos == StructuralPos::VV
                && stem.char_indices().skip(1).any(|(i, _)| {
                    forms.binary_search(&&base[i..]).is_ok()
                        && has_exact_sequence(&self.resource, &stem[i..], &[StructuralPos::VV])
                        && [
                            &[StructuralPos::NNG][..],
                            &[StructuralPos::VV, StructuralPos::ETN],
                            &[StructuralPos::VV, StructuralPos::EC],
                        ]
                        .iter()
                        .any(|tags| has_exact_sequence(&self.resource, &stem[..i], tags))
                })
        })
    }

    /// Checks the complete connective before a topic or additive particle.
    #[must_use]
    pub fn has_seo_connective_tail(&self, token: &str, tail: &str) -> bool {
        if crate::predicate::a_or_eo_seo_suffix(tail) != Some(tail) {
            return false;
        }
        let Some(stem) = token.strip_suffix(tail) else {
            return false;
        };
        if tail == "선" {
            return self.has_complete_connective_path(&format!("{stem}서"));
        }
        tail.starts_with('서')
            && matches!(&tail["서".len()..], "" | "도" | "는")
            && self.has_complete_connective_path(&token[..stem.len() + "서".len()])
    }

    #[must_use]
    pub fn has_complete_connective_path(&self, text: &str) -> bool {
        complete_connective_path(&self.resource, text)
    }

    #[must_use]
    pub fn has_bound_si_suffix(&self, host: &str, following: &str, nominal_end: bool) -> bool {
        STDICT_BOUND_SI_HOSTS
            .binary_search_by_key(&host, |&(word, _, _)| word)
            .is_ok_and(|index| {
                let (_, unambiguous, hada) = STDICT_BOUND_SI_HOSTS[index];
                (unambiguous
                    && (nominal_end || verify_copula_surface_after_nominal('시', following)))
                    || (hada
                        && complete_ha_predicate_path(&self.resource, following)
                        && !(nominal_end && has_grammatical_particle_chain(host, following)))
            })
    }
    #[must_use]
    pub fn has_attested_nominal_suffix(suffix: &str) -> bool {
        STDICT_ATTACHED_NOMINAL_USAGES
            .binary_search_by_key(&suffix, |&(registered, _)| registered)
            .is_ok()
    }

    #[must_use]
    pub fn has_attested_nominal_suffix_usage(word: &str, suffix: &str) -> bool {
        STDICT_ATTACHED_NOMINAL_USAGES
            .binary_search(&(suffix, word))
            .is_ok()
    }

    #[must_use]
    pub fn has_attested_nominal_prefix(prefix: &str) -> bool {
        BOUND_NOMINAL_PREFIX_USAGES
            .binary_search_by_key(&prefix, |&(form, _)| form)
            .is_ok()
    }

    #[must_use]
    pub fn has_bound_nominal_prefix(&self, prefix: &str, text: &str) -> bool {
        let Ok(index) =
            BOUND_NOMINAL_PREFIX_USAGES.binary_search_by_key(&prefix, |&(form, _)| form)
        else {
            return false;
        };
        let accepts_tail = |noun: &str, tail: &str| {
            tail.is_empty()
                || super::lexical::has_grammatical_particle_chain(noun, tail)
                || noun
                    .chars()
                    .next_back()
                    .is_some_and(|last| verify_copula_surface_after_nominal(last, tail))
        };
        if BOUND_NOMINAL_PREFIX_USAGES[index].1.iter().any(|&noun| {
            text.strip_prefix(noun)
                .is_some_and(|tail| accepts_tail(noun, tail))
        }) {
            return true;
        }
        if prefix != "대" {
            return false;
        }
        let mut attested = STDICT_BOUND_DAE_PREFIX_USAGES;
        for (start, character) in text.char_indices().skip(1) {
            let (noun, tail) = text.split_at(start + character.len_utf8());
            attested = &attested[attested.partition_point(|&word| word < noun)..];
            let Some(first) = attested.first() else {
                return false;
            };
            if !first.starts_with(noun) {
                return false;
            }
            if *first == noun && accepts_tail(noun, tail) {
                return true;
            }
        }
        false
    }

    #[must_use]
    pub fn has_source_nominal_prefix(&self, text: &str) -> bool {
        has_exact_sequence(&self.resource, text, &[StructuralPos::XPN])
    }

    #[must_use]
    pub fn has_source_nominal_suffix(&self, text: &str) -> bool {
        has_exact_sequence(&self.resource, text, &[StructuralPos::XSN])
    }

    #[must_use]
    pub fn has_declared_nominal_component_at(&self, span: Range<usize>, text: &str) -> bool {
        self.has_declared_nominal_component_matching(span, text, DataFinePos::is_nominal)
    }

    #[must_use]
    pub fn has_declared_common_noun_at(&self, span: Range<usize>, text: &str) -> bool {
        if span.end != text.len() {
            return self.has_declared_nominal_component_matching(span, text, |pos| {
                pos == DataFinePos::Nng
            });
        }
        let mut matched = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |end, analysis| {
                matched |= end == span.end
                    && matches!(analysis.positions(), [pos] if pos.is_nominal_tag())
                    && covers_final_common_noun(analysis, span.clone(), || {
                        text.get(span.clone())
                            .is_some_and(|noun| self.has_exact_common_noun_surface(noun))
                    });
            });
        matched
    }

    #[must_use]
    pub fn has_declared_nominal_determiner_at(&self, span: Range<usize>, text: &str) -> bool {
        self.has_declared_nominal_component_matching(span, text, |pos| pos == DataFinePos::Mm)
    }

    fn has_declared_nominal_component_matching(
        &self,
        span: Range<usize>,
        text: &str,
        accepts_pos: impl Fn(DataFinePos) -> bool,
    ) -> bool {
        let mut declared = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |end, analysis| {
                if declared
                    || end < span.end
                    || !matches!(analysis.positions(), [pos] if pos.is_nominal_tag())
                    || !analysis.components().any(|component| {
                        component.span == span
                            && DataFinePos::parse(component.pos).is_some_and(&accepts_pos)
                    })
                {
                    return;
                }
                let (nominal, tail) = text.split_at(end);
                declared = tail.is_empty()
                    || super::lexical::has_grammatical_particle_chain(nominal, tail)
                    || nominal
                        .chars()
                        .next_back()
                        .is_some_and(|last| verify_copula_surface_after_nominal(last, tail));
            });
        declared
    }

    #[must_use]
    pub fn has_aligned_nominal_suffix(&self, suffix: Range<usize>, text: &str) -> bool {
        let mut aligned_suffix = false;
        let mut aligned_nominal = false;
        let mut whole_nominal = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |end, analysis| {
                if aligned_nominal
                    || end < suffix.end
                    || !matches!(analysis.positions(), [pos] if pos.is_nominal_tag())
                {
                    return;
                }
                whole_nominal |= end == text.len();
                let Some(component) = analysis.components().find(|part| part.span == suffix) else {
                    return;
                };
                let derives_noun = component.pos == "XSN"
                    && matches!(
                        analysis.positions(),
                        [StructuralPos::NNG | StructuralPos::NNP]
                    );
                let is_nominal = component.pos == "NNBC"
                    || DataFinePos::parse(component.pos).is_some_and(DataFinePos::is_nominal);
                if !derives_noun && !is_nominal {
                    return;
                }
                let (host, tail) = text.split_at(end);
                if tail.is_empty()
                    || super::lexical::has_grammatical_particle_chain(host, tail)
                    || host
                        .chars()
                        .next_back()
                        .is_some_and(|last| verify_copula_surface_after_nominal(last, tail))
                {
                    aligned_suffix |= derives_noun;
                    aligned_nominal |= is_nominal;
                }
            });
        if aligned_suffix || aligned_nominal || whole_nominal || suffix.end != text.len() {
            return aligned_suffix && !aligned_nominal;
        }
        // 조사 없이 명사 두 개가 이어지면 뒷말의 성분 좌표를 어절에 맞춘다.
        // 다른 분절에서 같은 범위에 명사가 명시되면 그 후보를 보존한다.
        let mut previous_end = None;
        self.resource
            .common_prefix_positions(text.as_bytes(), |end, positions| {
                if end >= suffix.start
                    || previous_end == Some(end)
                    || aligned_nominal
                    || !matches!(positions, [StructuralPos::NNG | StructuralPos::NNP])
                {
                    return;
                }
                previous_end = Some(end);
                let remaining = &text[end..];
                self.resource
                    .common_prefix_analysis_refs(remaining.as_bytes(), |len, analysis| {
                        if len != remaining.len()
                            || !matches!(
                                analysis.positions(),
                                [StructuralPos::NNG | StructuralPos::NNP]
                            )
                        {
                            return;
                        }
                        for part in analysis.components() {
                            if part.span.start + end == suffix.start && part.span.end == len {
                                aligned_suffix |= part.pos == "XSN";
                                aligned_nominal |= part.pos == "NNBC"
                                    || DataFinePos::parse(part.pos)
                                        .is_some_and(DataFinePos::is_nominal);
                            }
                        }
                    });
            });
        aligned_suffix && !aligned_nominal
    }

    /// Checks explicit non-nominal alignment in the matching Hanja annotation.
    #[must_use]
    pub fn has_annotated_nominal_without_component(
        &self,
        component: Range<usize>,
        host: &str,
        annotation: &str,
    ) -> bool {
        let text = format!("{host}({annotation})");
        let mut non_nominal = false;
        let mut compatible_or_unknown = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |end, analysis| {
                if end != text.len()
                    || !matches!(analysis.positions(), [pos] if pos.is_nominal_tag())
                {
                    return;
                }
                let aligned_non_nominal = analysis
                    .components()
                    .find(|part| part.span == component)
                    .is_some_and(|part| {
                        matches!(part.pos, "XR" | "XPN" | "XSN" | "XSV" | "XSA")
                            || DataFinePos::parse(part.pos).is_some_and(|pos| !pos.is_nominal())
                    });
                non_nominal |= aligned_non_nominal;
                compatible_or_unknown |= !aligned_non_nominal;
            });
        non_nominal && !compatible_or_unknown
    }

    #[must_use]
    pub fn has_aligned_nominal_prefix(&self, prefix: &str, text: &str) -> bool {
        if prefix.is_empty() || !text.starts_with(prefix) {
            return false;
        }
        let mut matched = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |end, analysis| {
                if matched
                    || !matches!(
                        analysis.positions(),
                        [StructuralPos::XPN, StructuralPos::XR]
                            | [StructuralPos::XPN, StructuralPos::XR, StructuralPos::NNG]
                    )
                    || !analysis
                        .components()
                        .next()
                        .is_some_and(|first| first.span == (0..prefix.len()) && first.pos == "XPN")
                {
                    return;
                }
                let (nominal, tail) = text.split_at(end);
                matched = tail.is_empty()
                    || super::lexical::has_grammatical_particle_chain(nominal, tail)
                    || nominal
                        .chars()
                        .next_back()
                        .is_some_and(|last| verify_copula_surface_after_nominal(last, tail))
                    || (PREFIX_HA_DERIVATION_HOSTS.binary_search(&nominal).is_ok()
                        && (self.has_inflected_derivational_suffix(tail, ['하', '해'])
                            || (tail.starts_with('해')
                                && self.has_adjective_change_of_state(text))))
                    || (self.has_inflected_derivational_suffix(tail, ['되', '돼'])
                        && DOEDA_HOSTS.binary_search(&nominal).is_ok())
                    || tail.strip_prefix('간').is_some_and(|particles| {
                        let unit = &nominal[prefix.len()..];
                        let duration_host = self.has_duration_suffix_host(nominal, None, false)
                            || self.has_duration_suffix_host(unit, Some(prefix), true);
                        duration_host
                            && (particles.is_empty()
                                || super::lexical::has_grammatical_particle_chain("간", particles))
                    });
            });
        matched
    }

    #[must_use]
    pub fn is_productive_nominal_head(head: &str) -> bool {
        PRODUCTIVE_NOMINAL_HEADS.contains(&head)
    }

    #[must_use]
    pub fn has_productive_nominal_head_prefix(&self, prefix: &str) -> bool {
        let independent_noun =
            |word| has_exact_fine_pos(&self.resource, word, |pos| pos == DataFinePos::Nng);
        if independent_noun(prefix) {
            return true;
        }
        let Some((offset, last)) = prefix.char_indices().next_back() else {
            return false;
        };
        if !crate::hangul::decompose_syllable(last)
            .is_some_and(|syllable| syllable.jongseong == crate::hangul::JONG_SIOT)
        {
            return false;
        }
        let mut original = String::with_capacity(prefix.len());
        original.push_str(&prefix[..offset]);
        original.extend(crate::drop_final(last));
        independent_noun(&original)
    }

    #[must_use]
    pub fn has_unambiguous_final_nominal_component(&self, word: &str, suffix: &str) -> bool {
        let Some(prefix) = word
            .strip_suffix(suffix)
            .filter(|prefix| !prefix.is_empty())
        else {
            return false;
        };
        let mut atomic = false;
        let mut aligned = false;
        self.resource
            .common_prefix_analysis_refs(word.as_bytes(), |length, analysis| {
                if length != word.len() {
                    return;
                }
                if !matches!(analysis.positions(), [pos] if pos.is_nominal()) {
                    return;
                }
                atomic |= analysis.components().len() == 0;
                aligned |= covers_final_common_noun(analysis, prefix.len()..length, || {
                    self.has_exact_common_noun_surface(suffix)
                });
            });
        aligned && !atomic
    }

    #[must_use]
    pub fn has_nominal_derivation_root(&self, root: &str) -> bool {
        NOMINAL_DERIVATIONS
            .binary_search_by(|&(head, _, _)| head.cmp(root))
            .is_ok()
    }

    #[must_use]
    pub fn has_attested_short_nominal_derivation(
        &self,
        root: &str,
        suffix: &str,
        particle: Option<&str>,
    ) -> bool {
        let start = NOMINAL_DERIVATIONS.partition_point(|&(head, _, _)| head < root);
        NOMINAL_DERIVATIONS[start..]
            .iter()
            .take_while(|&&(head, _, _)| head == root)
            .any(|&(_, affix, prefix)| {
                affix == suffix
                    && particle.is_none_or(|particle| prefix == "*" || particle.starts_with(prefix))
            })
            && has_exact_sequence(&self.resource, root, &[StructuralPos::NNG])
            && has_exact_sequence(&self.resource, suffix, &[StructuralPos::XSN])
    }

    #[must_use]
    pub fn has_nominal_derivation_tail(&self, text: &str) -> bool {
        let mut derived = false;
        self.resource
            .common_prefix_positions(text.as_bytes(), |end, positions| {
                if positions == [StructuralPos::XSN] {
                    derived |=
                        complete_suffix(&self.resource, &text[end..], StructuralPos::is_particle);
                }
            });
        derived
    }

    #[must_use]
    pub fn has_counted_noun_suffix(&self, tail: &str) -> bool {
        const SUFFIXES: &[&str] = include!("../../../../data/rules/nikl-counted-noun-suffixes.rs");
        SUFFIXES.iter().any(|&suffix| {
            tail.strip_prefix(suffix).is_some_and(|rest| {
                self.has_source_nominal_suffix(suffix)
                    && super::lexical::closes_nominal_suffix(suffix, rest)
            })
        })
    }

    #[must_use]
    pub fn is_dictionary_numeric_unit(unit: &str) -> bool {
        DICTIONARY_NUMERIC_UNITS.binary_search(&unit).is_ok()
    }

    #[must_use]
    pub fn has_exact_numeric_unit(&self, unit: &str) -> bool {
        if Self::is_dictionary_numeric_unit(unit) {
            return true;
        }
        let mut matched = false;
        self.resource.exact_positions(unit.as_bytes(), |positions| {
            matched |= matches!(positions, [StructuralPos::NNB | StructuralPos::NNBC]);
        });
        matched
    }

    #[must_use]
    pub fn has_nominative_numeric_unit(&self, unit: &str, particle: &str) -> bool {
        let name = if unit == "%"
            || unit.ends_with(|character: char| character.is_ascii_alphabetic() || character == 'Ω')
        {
            symbolic_numeric_unit_name(unit)
        } else {
            self.has_exact_numeric_unit(unit).then_some(unit)
        };
        name.and_then(|name| name.chars().next_back())
            .and_then(crate::decompose_syllable)
            .is_some_and(|last| particle == if last.jongseong == 0 { "가" } else { "이" })
    }

    #[must_use]
    pub fn has_prefixed_nominal_derivation_copula(
        &self,
        prefix: &str,
        noun: &str,
        suffix: &str,
    ) -> bool {
        if !has_exact_sequence(&self.resource, prefix, &[StructuralPos::XPN])
            || !has_exact_sequence(&self.resource, noun, &[StructuralPos::NNG])
            || (super::selection::components::NUMERAL_PREFIXES.contains(&prefix)
                && !Self::is_mixed_cardinal(noun)
                && !has_exact_fine_pos(&self.resource, noun, |pos| pos == DataFinePos::Nr))
            || !suffix.char_indices().skip(1).any(|(split, _)| {
                let (derivation, copula) = suffix.split_at(split);
                if !derivation
                    .chars()
                    .next_back()
                    .is_some_and(|preceding| verify_copula_surface_after_nominal(preceding, copula))
                    || !complete_suffix(&self.resource, derivation, |pos| pos == StructuralPos::XSN)
                {
                    return false;
                }
                // 파생 후보와 겹치는 지정사 축약은 수량 접미사 餘와 따로 검증한다.
                !derivation.chars().eq([APPROXIMATE_CARDINAL_SUFFIX])
                    || noun
                        .chars()
                        .next_back()
                        .is_some_and(|last| verify_copula_surface_after_nominal(last, suffix))
                    || self.is_counted_approximation_unit(noun, prefix)
                    || self.is_counter_quantity(&format!("{prefix}{noun}"))
            })
        {
            return false;
        }
        let mut host = String::with_capacity(prefix.len() + noun.len() + suffix.len());
        host.push_str(prefix);
        host.push_str(noun);
        if self.has_exact_nominal_surface(&host) {
            return false;
        }
        host.push_str(suffix);
        !self.has_exact_nominal_surface(&host) && !self.has_whole_modifier(&host)
    }

    #[must_use]
    pub fn has_dependent_noun_subject_path(&self, previous: &str, text: &str) -> bool {
        super::lexical::has_exact_sequence(
            &self.resource,
            text,
            &[StructuralPos::NNB, StructuralPos::JKS],
        ) && (super::lexical::complete_predicate_adnominal_path(&self.resource, previous)
            || super::lexical::complete_derived_adnominal_path(&self.resource, previous)
            || previous
                .strip_suffix('인')
                .is_some_and(|host| self.has_complete_nominal_surface(host)))
    }

    #[must_use]
    pub fn has_numeric_unit_before_dependent_noun(&self, text: &str, unit: &str) -> bool {
        numeric_unit_path_at(&self.resource, text, 0)
            .is_some_and(|path| path.tail.is_some() && &text[path.unit] == unit)
    }

    #[must_use]
    pub fn has_complete_attached_counted_unit(&self, text: &str) -> bool {
        numeric_unit_path(&self.resource, text).is_some_and(|path| {
            path.tail.is_none() && self.has_exact_numeric_unit(&text[path.unit])
        })
    }

    #[must_use]
    pub fn has_calendar_suffix(&self, unit: &str, following: &str) -> bool {
        super::lexical::calendar_suffix(&self.resource, unit, following)
    }

    #[must_use]
    pub fn calendar_chain_last_unit(text: &str, unit: Range<usize>) -> Option<Range<usize>> {
        super::lexical::calendar_chain_last_unit(text, Some(unit))
    }

    #[must_use]
    pub fn has_numeric_unit_surface(&self, text: &str) -> bool {
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        let prefix_len = if digits == 0 {
            let roman_end = text
                .char_indices()
                .find_map(|(offset, ch)| (!is_roman_digit(ch)).then_some(offset))
                .unwrap_or(text.len());
            if !is_roman_numeral(&text[..roman_end]) {
                return false;
            }
            roman_end
        } else {
            digits
        };
        if prefix_len == text.len() {
            return false;
        }
        if digits != 0 && self.mixed_cardinal_unit_start(text).is_some() {
            return true;
        }
        Self::is_dictionary_numeric_unit(&text[prefix_len..])
            || (digits != 0
                && text
                    .as_bytes()
                    .get(prefix_len + 3)
                    .is_some_and(u8::is_ascii_digit)
                && super::lexical::calendar_chain_last_unit(text, None)
                    .is_some_and(|unit| unit.end == text.len()))
            || numeric_unit_path_at(&self.resource, text, prefix_len).is_some_and(|path| {
                path.nominal_end() == text.len()
                    && exact_analysis_starts_with_pos(&self.resource, &text[path.unit], |pos| {
                        matches!(pos, StructuralPos::NNB | StructuralPos::NNBC)
                    })
            })
    }

    #[must_use]
    pub fn is_roman_unit_prefix(text: &str) -> bool {
        is_roman_numeral(text)
    }

    #[must_use]
    pub fn has_object_marked_nominal(&self, text: &str) -> bool {
        has_complete_object_phrase(&self.resource, text)
    }

    /// A bare accusative nominal cannot serve as the connective of this VX.
    #[must_use]
    pub fn requires_predicate_host(lemma: &str) -> bool {
        CONNECTIVE_AUXILIARY_VERBS.contains(&lemma)
    }

    #[must_use]
    pub fn has_subject_marked_nominal(&self, text: &str) -> bool {
        has_exact_sequence(
            &self.resource,
            text,
            &[StructuralPos::NP, StructuralPos::JKS],
        ) || text.strip_suffix(['이', '가']).is_some_and(|host| {
            let marker = &text[host.len()..];
            !super::lexical::PARTICLE_VERIFIER.violates_single_allomorph(host, marker)
                && self.has_complete_nominal_surface(host)
                && has_exact_sequence(&self.resource, marker, &[StructuralPos::JKS])
        })
    }

    #[must_use]
    pub fn has_subject_or_topic_marked_proper_name(&self, text: &str) -> bool {
        let Some((host, position)) = text
            .strip_suffix(['이', '가'])
            .map(|host| (host, StructuralPos::JKS))
            .or_else(|| {
                text.strip_suffix(['은', '는'])
                    .map(|host| (host, StructuralPos::JX))
            })
        else {
            return false;
        };
        let marker = &text[host.len()..];
        !super::lexical::PARTICLE_VERIFIER.violates_single_allomorph(host, marker)
            && has_exact_sequence(&self.resource, host, &[StructuralPos::NNP])
            && has_exact_sequence(&self.resource, marker, &[position])
    }

    #[must_use]
    pub fn has_exact_conjunctive_adverb(&self, text: &str) -> bool {
        let mut matched = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            matched |= positions == [StructuralPos::MAJ];
        });
        matched
    }

    #[must_use]
    pub fn has_whole_modifier(&self, text: &str) -> bool {
        self.matches_whole_modifier_or_nominal(text, false)
    }

    /// Tests both analyses in one traversal. Only the nominal must be atomic.
    #[must_use]
    pub fn has_whole_modifier_or_exact_nominal(&self, text: &str) -> bool {
        self.matches_whole_modifier_or_nominal(text, true)
    }

    fn matches_whole_modifier_or_nominal(&self, text: &str, include_nominal: bool) -> bool {
        let mut matched = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            matched |= positions.first().is_some_and(|pos| {
                matches!(
                    *pos,
                    StructuralPos::MM | StructuralPos::MAG | StructuralPos::MAJ
                ) || (include_nominal
                    && positions.len() == 1
                    && pos.fine_pos().is_some_and(DataFinePos::is_nominal))
            });
        });
        matched
    }

    #[must_use]
    pub fn has_whole_determiner(&self, text: &str) -> bool {
        has_exact_sequence(&self.resource, text, &[StructuralPos::MM])
    }

    #[must_use]
    pub fn has_exact_adverb_surface(&self, text: &str) -> bool {
        has_exact_fine_pos(&self.resource, text, |pos| pos == DataFinePos::Mag)
    }

    #[must_use]
    pub fn has_only_bound_predicate_stem(&self, text: &str) -> bool {
        let mut bound = false;
        let mut other = false;
        self.resource
            .exact_positions(text.as_bytes(), |positions| match positions {
                [pos]
                    if pos.is_predicate_tag()
                        || matches!(*pos, StructuralPos::XSV | StructuralPos::XSA) =>
                {
                    bound = true;
                }
                _ => other = true,
            });
        bound && !other
    }

    #[must_use]
    pub fn has_adverb_topic_contraction(&self, adverb: &str, contracted: &str) -> bool {
        (has_exact_sequence(&self.resource, adverb, &[StructuralPos::MAG])
            || has_exact_sequence(&self.resource, adverb, &[StructuralPos::MAJ]))
            && has_exact_sequence(
                &self.resource,
                contracted,
                &[StructuralPos::MAG, StructuralPos::JX],
            )
    }

    #[must_use]
    pub fn has_pronoun_topic_contraction(&self, text: &str) -> bool {
        has_exact_sequence(
            &self.resource,
            text,
            &[StructuralPos::NP, StructuralPos::JX],
        )
    }

    #[must_use]
    pub fn has_pronoun_object_contraction(&self, text: &str) -> bool {
        has_exact_sequence(
            &self.resource,
            text,
            &[StructuralPos::NP, StructuralPos::JKO],
        )
    }

    /// Verifies the vowel connective before an attached request auxiliary.
    /// Returns `None` when the host is unresolved or has an aligned compound analysis.
    #[must_use]
    pub fn request_auxiliary_host(&self, token: &str, core: Range<usize>) -> Option<bool> {
        let text = token.get(..core.start)?;
        let vowel_surface = ends_in_vowel_connective_surface(text);
        let mut connective = false;
        let mut incompatible = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |end, analysis| {
                if connective {
                    return;
                }
                if end < text.len() {
                    if analysis.positions() == [StructuralPos::VV] {
                        let suffix = &text[end..];
                        let is_vowel_ending = matches!(suffix, "아" | "어" | "여");
                        let is_connective =
                            has_exact_sequence(&self.resource, suffix, &[StructuralPos::EC]);
                        connective = is_vowel_ending && is_connective;
                        incompatible |= !is_vowel_ending
                            && (is_connective
                                || has_exact_sequence(
                                    &self.resource,
                                    suffix,
                                    &[StructuralPos::EF],
                                ));
                    }
                    return;
                }
                let [
                    StructuralPos::VV,
                    ending @ (StructuralPos::EC | StructuralPos::EF),
                ] = analysis.positions()
                else {
                    return;
                };
                let is_connective = *ending == StructuralPos::EC;
                let ending_pos = if is_connective { "EC" } else { "EF" };
                let aligned = analysis.components().find(|part| part.pos == ending_pos);
                if is_connective && vowel_surface {
                    connective = aligned.is_none_or(|part| {
                        part.span.end == end && matches!(&text[part.span], "아" | "어" | "여")
                    });
                    incompatible |= !connective;
                } else {
                    incompatible |= !vowel_surface || aligned.is_some();
                }
            });
        if connective
            || text.strip_suffix('해').is_some_and(|root| {
                !root.is_empty()
                    && self.has_complete_nominal_surface(root)
                    && has_exact_sequence(
                        &self.resource,
                        "해",
                        &[StructuralPos::XSV, StructuralPos::EC],
                    )
            })
        {
            Some(true)
        } else if incompatible
            && !self.has_declared_compound_predicate_component(
                token,
                core,
                PredicatePosSet::one(PredicatePos::Verb),
            )
        {
            Some(false)
        } else {
            None
        }
    }

    #[must_use]
    pub fn has_vowel_connective_host(&self, text: &str) -> bool {
        has_exact_sequence(
            &self.resource,
            text,
            &[StructuralPos::VV, StructuralPos::EC],
        ) && !has_exact_sequence(&self.resource, text, &[StructuralPos::VV])
    }

    #[must_use]
    pub fn supports_predicate_ending_path(
        &self,
        text: &str,
        anchor_len: usize,
        pos: PredicatePos,
        node_limit: usize,
    ) -> bool {
        self.supports_predicate_ending_path_with_terminal(
            text, anchor_len, pos, node_limit, None, false,
        )
    }

    #[must_use]
    pub fn has_exact_predicate_ending_path(&self, text: &str, pos: PredicatePos) -> bool {
        self.has_exact_predicate_ending_path_matching(
            text,
            |actual| structural_predicate_pos_matches(actual, pos),
            |ending| ending != StructuralPos::EP,
        )
    }

    /// Checks the two realizations of a single regular predicate (지 → 져 → 졌).
    /// Compact components retain POS and spans, but no lexical sense ID.
    #[must_use]
    pub fn has_yeo_past_family(&self, text: &str, past: &str) -> bool {
        use crate::hangul::{JONG_SSANGSIOT, drop_last_final};
        use crate::{ContinuationState, PredicateEntry, verify_predicate_continuation};

        let Some(tail) = text.strip_prefix(past) else {
            return false;
        };
        if !past
            .chars()
            .next_back()
            .and_then(decompose_syllable)
            .is_some_and(|s| s.jungseong == JUNG_YEO && s.jongseong == JONG_SSANGSIOT)
        {
            return false;
        }
        let Some(surface) = drop_last_final(past) else {
            return false;
        };
        for (tag, pos) in [
            (StructuralPos::VV, PredicatePos::Verb),
            (StructuralPos::VA, PredicatePos::Adjective),
        ] {
            if !has_exact_sequence(&self.resource, past, &[tag, StructuralPos::EP])
                || !has_exact_sequence(&self.resource, &surface, &[tag, StructuralPos::EC])
                || !complete_inflected_ending(
                    &self.resource,
                    text,
                    past.len(),
                    &[StructuralPos::EP],
                    |end| end != StructuralPos::EP,
                )
                || !verify_predicate_continuation(ContinuationState::Past, pos, past, tail)
                    .is_some_and(|ending| ending.consumed_bytes == tail.len())
            {
                continue;
            }
            // A fused -여 may come from -이 + 어 or a stem already ending in ㅕ.
            // The latter needs an independently attested bare stem.
            let contracted = replace_last_vowel(&surface, JUNG_I);
            for stem in contracted.as_deref().into_iter().chain(
                has_exact_sequence(&self.resource, &surface, &[tag]).then_some(surface.as_str()),
            ) {
                let entry =
                    PredicateEntry::new(format!("{stem}다"), pos, LexicalAlternation::Regular);
                // The past rule adds ㅆ to precisely this vowel realization.
                if crate::predicate::has_vowel_connective_surface(&entry, &surface) {
                    return true;
                }
            }
        }
        false
    }

    /// Verifies attested predicate stems followed by a complete ending sequence.
    #[must_use]
    pub fn has_attested_predicate_ending_path(&self, text: &str) -> bool {
        let terminal = |ending| ending != StructuralPos::EP;
        predicate_inflected_path(&self.resource, text, StructuralPos::is_predicate, terminal)
            || derived_inflected_path(&self.resource, text, |_| true, terminal)
    }

    #[must_use]
    pub fn has_attested_negative_connective(&self, text: &str, pos: PredicatePos) -> bool {
        matches!(text.chars().next_back(), Some('지' | '치'))
            && (predicate_inflected_path(
                &self.resource,
                text,
                |actual| structural_predicate_pos_matches(actual, pos),
                |ending| ending == StructuralPos::EC,
            ) || derived_inflected_path(
                &self.resource,
                text,
                |derivation| match pos {
                    PredicatePos::Verb => derivation == StructuralPos::XSV,
                    PredicatePos::Adjective => derivation == StructuralPos::XSA,
                    _ => false,
                },
                |ending| ending == StructuralPos::EC,
            ))
    }

    #[must_use]
    pub fn has_negative_copula_after_focus(&self, text: &str) -> bool {
        has_exact_sequence(&self.resource, "가", &[StructuralPos::JX])
            && (self.has_exact_predicate_ending_path_matching(
                text,
                |pos| pos == StructuralPos::VCN,
                |_| true,
            ) || text
                .strip_prefix("아니")
                .filter(|suffix| !suffix.is_empty())
                .is_some_and(|suffix| {
                    has_exact_sequence(&self.resource, "아니", &[StructuralPos::VCN])
                        && complete_suffix(&self.resource, suffix, StructuralPos::is_ending)
                }))
    }

    #[must_use]
    pub fn has_exact_predicate_connective_path(
        &self,
        text: &str,
        source_positions: PredicatePosSet,
    ) -> bool {
        self.has_exact_predicate_ending_path_matching(
            text,
            |actual| {
                source_positions
                    .iter()
                    .any(|pos| structural_predicate_pos_matches(actual, pos))
            },
            |last| last == StructuralPos::EC,
        )
    }

    #[must_use]
    pub fn has_negative_connective_host(&self, text: &str) -> bool {
        if let Some(base) = text.strip_suffix('치') {
            return crate::predicate::ha_aspirates_after(base)
                && self.has_negative_connective_host(&format!("{base}하지"));
        }
        let Some(stem) = text.strip_suffix('지') else {
            return false;
        };
        let positions = PredicatePosSet::one(PredicatePos::Verb)
            | PredicatePosSet::one(PredicatePos::Adjective)
            | PredicatePosSet::one(PredicatePos::AuxiliaryVerb)
            | PredicatePosSet::one(PredicatePos::AuxiliaryAdjective);
        self.has_exact_predicate_connective_path(text, positions)
            || (!stem.is_empty()
                && (self.has_exact_non_copula_predicate_surface(stem)
                    || stem
                        .strip_suffix('하')
                        .is_some_and(|host| self.has_complete_nominal_surface(host))))
            || derived_inflected_path(
                &self.resource,
                text,
                |_| true,
                |pos| pos == StructuralPos::EC,
            )
    }

    #[must_use]
    pub fn has_open_negative_connective_at(
        &self,
        text: &str,
        marker: Range<usize>,
        verifier: &crate::ParticleVerifier,
    ) -> bool {
        matches!(text.get(marker.clone()), Some("지" | "치"))
            && text
                .split_at_checked(marker.end)
                .is_some_and(|(host, tail)| {
                    accepts_negative_connective_particles(verifier, host, tail)
                        && self.has_negative_connective_host(host)
                })
    }

    /// Verifies a negative connective with an optional post-ending particle.
    #[must_use]
    pub fn has_negative_connective_host_with_particles(
        &self,
        text: &str,
        verifier: &crate::ParticleVerifier,
    ) -> bool {
        if text
            .rmatch_indices(NEGATIVE_CONNECTIVE_ENDINGS)
            .any(|(start, ending)| {
                self.has_open_negative_connective_at(text, start..start + ending.len(), verifier)
            })
        {
            return true;
        }
        let Some((split, ending)) = text.char_indices().next_back() else {
            return false;
        };
        let Some((restored, particle)) = contracted_negative_connective(ending) else {
            return false;
        };
        let host = format!("{}{restored}", &text[..split]);
        accepts_negative_connective_particles(verifier, &host, particle)
            && self.has_negative_connective_host(&host)
    }

    #[must_use]
    pub fn has_negative_resultative_host(&self, text: &str) -> bool {
        let Some(host) = text.strip_suffix("지지") else {
            return false;
        };
        !self.has_exact_nominal_surface(text)
            && [PredicatePos::Verb, PredicatePos::Adjective]
                .into_iter()
                .any(|pos| {
                    self.has_exact_predicate_connective_path(host, PredicatePosSet::one(pos))
                        && self.has_attached_resultative_inflection("지지", pos)
                })
    }

    fn has_exact_predicate_ending_path_matching(
        &self,
        text: &str,
        accepts_predicate: impl Fn(StructuralPos) -> bool,
        accepts_last_ending: impl Fn(StructuralPos) -> bool,
    ) -> bool {
        let mut matched = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            let Some((first, endings)) = positions.split_first() else {
                return;
            };
            matched |= accepts_predicate(*first)
                && endings.last().copied().is_some_and(&accepts_last_ending)
                && endings.iter().all(|position| position.is_ending());
        });
        matched
    }

    #[must_use]
    pub fn has_exact_pronoun_copula_ending_path(&self, text: &str) -> bool {
        let mut matched = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            matched |= positions.len() >= 3
                && positions[0] == StructuralPos::NP
                && positions[1] == StructuralPos::VCP
                && positions[2..].iter().all(|pos| pos.is_ending())
                && positions
                    .last()
                    .is_some_and(|pos| matches!(*pos, StructuralPos::EC | StructuralPos::EF));
        });
        matched
    }

    #[must_use]
    pub fn has_exact_dependent_copula_ending_path(&self, text: &str) -> bool {
        has_exact_sequence(
            &self.resource,
            text,
            &[StructuralPos::NNB, StructuralPos::VCP, StructuralPos::EF],
        )
    }

    #[must_use]
    pub fn has_exact_lost_span_copula_ending_path(&self, text: &str) -> bool {
        let mut matched = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |length, analysis| {
                if length != text.len() {
                    return;
                }
                let positions = analysis.positions();
                let Some(copula_index) =
                    positions.iter().position(|pos| *pos == StructuralPos::VCP)
                else {
                    return;
                };
                matched |= copula_index > 0
                    && positions[..copula_index].iter().all(|pos| pos.is_nominal())
                    && positions[copula_index + 1..]
                        .iter()
                        .all(|pos| pos.is_ending())
                    && matches!(
                        positions.last().copied(),
                        Some(StructuralPos::EC | StructuralPos::EF)
                    )
                    && !analysis
                        .components()
                        .any(|component| component.pos == "VCP");
            });
        matched
    }

    fn supports_predicate_ending_path_with_terminal(
        &self,
        text: &str,
        anchor_len: usize,
        pos: PredicatePos,
        node_limit: usize,
        required_terminal: Option<StructuralPos>,
        allow_complete_anchor: bool,
    ) -> bool {
        if anchor_len == 0
            || if allow_complete_anchor {
                anchor_len > text.len()
            } else {
                anchor_len >= text.len()
            }
            || !text.is_char_boundary(anchor_len)
        {
            return false;
        }
        let mut has_anchor = false;
        let mut complete_anchor = false;
        let mut nodes = 0;
        self.resource
            .common_prefix_positions(text.as_bytes(), |length, positions| {
                if length != anchor_len {
                    return;
                }
                nodes += 1;
                let Some((first, endings)) = positions.split_first() else {
                    return;
                };
                if structural_predicate_pos_matches(*first, pos)
                    && endings.iter().all(|ending| ending.is_ending())
                {
                    has_anchor = true;
                    complete_anchor |= length == text.len()
                        && has_required_terminal_ending(endings, required_terminal);
                }
            });
        if !has_anchor || nodes > node_limit {
            return false;
        }
        complete_anchor
            || self.supports_ending_suffix_with_terminal(
                text,
                anchor_len,
                node_limit - nodes,
                required_terminal,
            )
    }

    #[must_use]
    pub fn supports_adnominal_dependent_noun_particle_path(
        &self,
        text: &str,
        anchor_len: usize,
        adnominal_len: usize,
        pos: PredicatePos,
        node_limit: usize,
    ) -> bool {
        if anchor_len == 0
            || anchor_len > adnominal_len
            || adnominal_len >= text.len()
            || !text.is_char_boundary(anchor_len)
            || !text.is_char_boundary(adnominal_len)
        {
            return false;
        }
        self.supports_predicate_ending_path_with_terminal(
            &text[..adnominal_len],
            anchor_len,
            pos,
            node_limit,
            Some(StructuralPos::ETM),
            true,
        ) && complete_dependent_noun_particle_suffix(
            &self.resource,
            &text[adnominal_len..],
            node_limit,
        )
    }

    #[must_use]
    pub fn supports_alternating_verb_ending_particle(
        &self,
        stem: &str,
        core: &str,
        ending: &str,
        particles: &str,
        has_rule: impl Fn(&str) -> bool,
        node_limit: usize,
    ) -> bool {
        use crate::hangul::{
            JONG_BIEUP, JONG_DIGEUT, JONG_NONE, JONG_RIEUL, JONG_SIOT, replace_final,
        };
        let compound_path = || {
            node_limit > 2
                && has_rule("ending.prospective-quotative")
                && self.has_reviewed_compound_stem(stem)
                && self.supports_ending_suffix_path(ending, 0, node_limit - 2)
        };
        if core == stem {
            return compound_path()
                && complete_suffix(&self.resource, particles, StructuralPos::is_particle);
        }
        let Some(last) = stem.chars().next_back() else {
            return false;
        };
        let Some(syllable) = decompose_syllable(last) else {
            return false;
        };
        let Some(surface) = core.strip_prefix(&stem[..stem.len() - last.len_utf8()]) else {
            return false;
        };
        // ㄷ·ㅅ의 매개 모음 으는 어미에, ㅂ 교체형 오·우는 핵심 범위에 속한다.
        let (final_sound, tail) = match syllable.jongseong {
            JONG_DIGEUT if has_rule("lexical.d-to-l") => (JONG_RIEUL, ""),
            JONG_SIOT if has_rule("lexical.drop-s") => (JONG_NONE, ""),
            JONG_BIEUP if has_rule("lexical.b-to-wo") => (JONG_NONE, "우"),
            JONG_BIEUP if has_rule("lexical.b-to-wa") => {
                (JONG_NONE, crate::predicate::wa_stem_vowel(stem))
            }
            _ => return false,
        };
        node_limit > 1
            && replace_final(last, final_sound)
                .is_some_and(|c| surface.strip_prefix(c) == Some(tail))
            && ((has_exact_sequence(&self.resource, stem, &[StructuralPos::VV])
                && self.supports_ending_suffix_path(ending, 0, node_limit - 1))
                || compound_path())
            && complete_suffix(&self.resource, particles, StructuralPos::is_particle)
    }

    #[must_use]
    pub fn supports_predicate_ending_particle_path(
        &self,
        text: &str,
        anchor_len: usize,
        ending_len: usize,
        pos: PredicatePos,
        node_limit: usize,
    ) -> bool {
        if anchor_len == 0
            || anchor_len >= ending_len
            || ending_len >= text.len()
            || !text.is_char_boundary(anchor_len)
            || !text.is_char_boundary(ending_len)
        {
            return false;
        }
        if !complete_suffix(
            &self.resource,
            &text[ending_len..],
            StructuralPos::is_particle,
        ) {
            return false;
        }
        let predicate = &text[..ending_len];
        if self.supports_predicate_ending_path(predicate, anchor_len, pos, node_limit) {
            return true;
        }
        let suffix = match pos {
            PredicatePos::Verb => StructuralPos::XSV,
            PredicatePos::Adjective => StructuralPos::XSA,
            _ => return false,
        };
        // 어근과 접사는 별도 원천 항목이다. 어미가 접사 경계를 가로지르면
        // 질의 어간과 같은 범위의 근거로 쓸 수 없다.
        node_limit >= 2
            && super::lexical::derived_predicate_path(
                &self.resource,
                &predicate[..anchor_len],
                |tag, endings, rest| tag == suffix && endings.is_empty() && rest.is_empty(),
            )
            && self.supports_ending_suffix_path(predicate, anchor_len, node_limit - 2)
    }

    #[must_use]
    pub fn supports_ending_suffix_path(&self, text: &str, start: usize, node_limit: usize) -> bool {
        self.supports_ending_suffix_with_terminal(text, start, node_limit, None)
    }

    fn supports_ending_suffix_with_terminal(
        &self,
        text: &str,
        start: usize,
        node_limit: usize,
        required_terminal: Option<StructuralPos>,
    ) -> bool {
        if start >= text.len() || !text.is_char_boundary(start) {
            return false;
        }
        let mut visited = vec![false; text.len() + 1];
        let mut pending = vec![start];
        let mut nodes = 0;
        while let Some(position) = pending.pop() {
            if nodes > node_limit {
                return false;
            }
            if position == text.len() {
                return true;
            }
            self.resource.common_prefix_positions(
                &text.as_bytes()[position..],
                |length, endings| {
                    if length == 0 || position + length > text.len() {
                        return;
                    }
                    nodes += 1;
                    let end = position + length;
                    if !visited[end]
                        && !endings.is_empty()
                        && if end == text.len() {
                            endings.iter().all(|pos| pos.is_ending())
                                && has_required_terminal_ending(endings, required_terminal)
                                && !is_standalone_prefinal(&text[position..], endings)
                        } else {
                            can_append_ending(endings)
                        }
                    {
                        visited[end] = true;
                        pending.push(end);
                    }
                },
            );
        }
        false
    }

    #[must_use]
    pub fn has_exact_ending_surface(&self, text: &str) -> bool {
        let mut supported = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            if !positions.is_empty() && positions.iter().all(|pos| pos.is_ending()) {
                supported = true;
            }
        });
        supported
    }

    #[must_use]
    pub fn has_exact_nominalizing_ending_surface(&self, text: &str) -> bool {
        let mut supported = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            if !positions.is_empty()
                && positions.iter().all(|pos| pos.is_ending())
                && positions.last() == Some(&StructuralPos::ETN)
            {
                supported = true;
            }
        });
        supported
    }

    /// Returns a bare auxiliary boundary before a suffix, or a complete inflected path.
    #[must_use]
    pub fn auxiliary_splits(&self, text: &str) -> Vec<usize> {
        let mut splits = Vec::new();
        self.resource
            .common_prefix_positions(text.as_bytes(), |length, positions| {
                let Some((first, endings)) = positions.split_first() else {
                    return;
                };
                if *first != StructuralPos::VX || !endings.iter().all(|pos| pos.is_ending()) {
                    return;
                }
                let complete = has_required_terminal_ending(endings, None);
                if (length == text.len() && complete) || (length < text.len() && endings.is_empty())
                {
                    splits.push(length);
                }
            });
        splits.sort_unstable();
        splits.dedup();
        splits
    }

    #[must_use]
    pub fn supports_auxiliary_sequence(&self, text: &str, node_limit: usize) -> bool {
        self.supports_auxiliary_sequence_matching(text, node_limit, |_| true, |_| true)
    }

    #[must_use]
    pub fn has_restricted_vowel_auxiliary(text: &str, host: &str) -> bool {
        if !text.starts_with('먹') || !EMPHATIC_EAT_HOSTS.contains(&host) {
            return false;
        }
        static FORMS: std::sync::LazyLock<Vec<crate::SurfaceBranchSpec>> =
            std::sync::LazyLock::new(|| {
                crate::generate_predicate_branches(&crate::PredicateEntry::new(
                    "먹다",
                    PredicatePos::AuxiliaryVerb,
                    LexicalAlternation::Regular,
                ))
                .expect("valid auxiliary")
            });
        FORMS.iter().any(|form| {
            completes_attached_predicate(text, form) && matches_predicate_branch(text, form)
        })
    }

    #[must_use]
    pub fn overlaps_attached_vowel_auxiliary(&self, host: &str, tail: &str, lemma: &str) -> bool {
        const COMPONENTS: &[(&str, &str)] =
            include!("../../../../data/rules/stdict-rieul-components.rs");
        let Some(stem) = lemma.strip_suffix('다') else {
            return false;
        };
        if !stem.ends_with(crate::hangul::has_rieul_final)
            || !ends_in_vowel_connective_surface(host)
            || COMPONENTS.contains(&(host, lemma))
            || VOWEL_AUXILIARIES.iter().any(|entry| entry.0 == lemma)
        {
            return false;
        }
        let Some(open) = crate::hangul::drop_last_final(stem) else {
            return false;
        };
        Self::has_matching_vowel_auxiliary_inflection(
            tail,
            PredicatePos::Verb,
            |aux| aux.strip_suffix('다') == Some(&open),
            |_| true,
        ) && predicate_inflected_path(
            &self.resource,
            host,
            |pos| structural_predicate_pos_matches(pos, PredicatePos::Verb),
            |pos| pos == StructuralPos::EC,
        ) && !has_exact_sequence(
            &self.resource,
            &format!("{host}{stem}"),
            &[StructuralPos::VV],
        )
    }

    #[must_use]
    pub fn has_vowel_auxiliary_inflection(&self, text: &str, host_pos: PredicatePos) -> bool {
        Self::has_matching_vowel_auxiliary_inflection(text, host_pos, |_| true, |_| true)
    }

    /// Verifies an auxiliary restricted to a fixed connective surface and optional focus particles.
    #[must_use]
    pub fn has_fixed_vowel_auxiliary_connective(
        &self,
        text: &str,
        particles: &crate::ParticleVerifier,
    ) -> bool {
        FIXED_VOWEL_AUXILIARY_CONNECTIVES.iter().any(|&connective| {
            text.strip_prefix(connective).is_some_and(|tail| {
                tail.is_empty()
                    || (self.has_nominal_focus_particle_tail(tail)
                        && particles
                            .verify_non_nominal_prefix(connective, tail)
                            .consumed_bytes
                            == tail.len())
            })
        })
    }

    fn supports_resultative(&self, auxiliary: &str) -> bool {
        crate::predicate::resultative_with_particle_tail(auxiliary).is_some_and(
            |(predicate, tail)| {
                (tail.is_empty() || has_grammatical_particle_chain(predicate, tail))
                    && self
                        .supports_auxiliary_sequence(predicate, crate::DEFAULT_LATTICE_NODE_LIMIT)
            },
        )
    }

    #[must_use]
    pub fn is_resultative_connective(host: &str, auxiliary_stem: &str) -> bool {
        ATTACHED_RESULTATIVE_LEMMA.strip_suffix('다') == Some(auxiliary_stem)
            && RESULTATIVE_CONNECTIVES.binary_search(&host).is_ok()
    }

    #[must_use]
    pub fn has_attested_resultative(
        &self,
        host: &str,
        auxiliary: &str,
        auxiliary_stem: &str,
    ) -> bool {
        Self::is_resultative_connective(host, auxiliary_stem)
            && self.supports_resultative(auxiliary)
    }

    #[must_use]
    pub fn has_attached_derived_vowel_auxiliary(
        &self,
        host: &str,
        auxiliary: &str,
        auxiliary_stem: &str,
    ) -> bool {
        if ATTACHED_RESULTATIVE_LEMMA.strip_suffix('다') == Some(auxiliary_stem)
            && host.strip_suffix('해').is_some_and(|base| {
                PREFIX_HA_DERIVATION_HOSTS.binary_search(&base).is_ok()
                    && has_exact_sequence(
                        &self.resource,
                        "해",
                        &[StructuralPos::XSA, StructuralPos::EC],
                    )
            })
            && self.supports_resultative(auxiliary)
        {
            return true;
        }
        let syllables = host.chars().count();
        matches!(syllables, 1 | 2)
            && ends_in_vowel_connective_surface(host)
            && [PredicatePos::Verb, PredicatePos::Adjective]
                .into_iter()
                .any(|host_pos| {
                    let positions = PredicatePosSet::one(host_pos);
                    let connective = if syllables == 1 {
                        let forms = if host_pos == PredicatePos::Verb {
                            FUSED_VERB_CONNECTIVES
                        } else {
                            FUSED_ADJECTIVE_CONNECTIVES
                        };
                        forms.binary_search(&host).is_ok()
                            && self.has_exact_predicate_connective_path(host, positions)
                    } else {
                        self.has_derived_predicate_connective_surface(host, positions)
                    };
                    // 어간이 지정된 질의는 해당 보조 용언의 활용만 준비한다.
                    if !connective {
                        return false;
                    }
                    VOWEL_AUXILIARIES
                        .iter()
                        .enumerate()
                        .any(|(index, &(lemma, _, frame))| {
                            lemma.strip_suffix('다') == Some(auxiliary_stem)
                                && frame.accepts(host_pos)
                                && vowel_auxiliary_forms(index).iter().any(|form| {
                                    completes_attached_predicate(auxiliary, form)
                                        && matches_predicate_branch(auxiliary, form)
                                })
                        })
                })
            && (syllables != 1
                || self.supports_auxiliary_sequence(auxiliary, crate::DEFAULT_LATTICE_NODE_LIMIT))
    }

    #[must_use]
    pub fn has_vowel_connective_compound_head(text: &str) -> bool {
        static FORMS: std::sync::LazyLock<Vec<crate::SurfaceBranchSpec>> =
            std::sync::LazyLock::new(|| {
                VOWEL_CONNECTIVE_COMPOUND_HEADS
                    .iter()
                    .flat_map(|&(lemma, alternation)| {
                        let entry =
                            crate::PredicateEntry::new(lemma, PredicatePos::Verb, alternation);
                        crate::generate_predicate_branches(&entry)
                            .expect("valid dictionary compound head")
                    })
                    .collect()
            });
        FORMS.iter().any(|form| {
            completes_attached_predicate(text, form) && matches_predicate_branch(text, form)
        })
    }

    /// Verifies the attached result-state auxiliary 있다 (KRDict 62595).
    #[must_use]
    pub fn has_result_state_auxiliary_frame(&self, host: &str, auxiliary: &str) -> bool {
        let connective = |pos| pos == StructuralPos::EC;
        ends_in_vowel_connective_surface(host)
            && self.has_result_state_auxiliary_inflection(auxiliary)
            && (self.has_exact_predicate_connective_path(
                host,
                PredicatePosSet::one(PredicatePos::Verb),
            ) || (host
                .chars()
                .next_back()
                .and_then(decompose_syllable)
                .is_some_and(|last| last.jungseong == JUNG_YEO)
                // With a bare stem entry, we cannot establish whether a longer
                // host is derived and therefore requires a space before 있다.
                && host.chars().count() <= 2
                && replace_last_vowel(host, JUNG_I).is_some_and(|stem| {
                    has_exact_sequence(&self.resource, &stem, &[StructuralPos::VV])
                }))
                || (host.ends_with(['아', '어', '여'])
                    && predicate_inflected_path(
                        &self.resource,
                        host,
                        |pos| pos == StructuralPos::VV,
                        connective,
                    ))
                || (host.chars().count() <= 2
                    && derived_inflected_path(
                        &self.resource,
                        host,
                        |pos| pos == StructuralPos::XSV,
                        connective,
                    )))
    }

    /// Checks the attached auxiliary only when the same range has no adjective component.
    #[must_use]
    pub fn attached_result_state_conflicts_with_adjective(
        &self,
        text: &str,
        anchor: Range<usize>,
    ) -> bool {
        let Some((host, auxiliary)) = text.split_at_checked(anchor.start) else {
            return false;
        };
        !host.is_empty()
            && self.has_result_state_auxiliary_frame(host, auxiliary)
            && !self.has_declared_compound_predicate_component(
                text,
                anchor,
                PredicatePosSet::one(PredicatePos::Adjective),
            )
    }

    fn has_result_state_auxiliary_inflection(&self, text: &str) -> bool {
        let is_result_state = |lemma: &str| lemma == "있다";
        Self::has_matching_vowel_auxiliary_inflection(
            text,
            PredicatePos::Verb,
            is_result_state,
            |_| true,
        ) || text.char_indices().skip(1).any(|(split, _)| {
            let (inflection, particle) = text.split_at(split);
            Self::has_matching_vowel_auxiliary_inflection(
                inflection,
                PredicatePos::Verb,
                is_result_state,
                |ending| {
                    ending.is_some_and(|rule| {
                        matches!(
                            rule.as_str(),
                            "ending.nominalizer" | "ending.nominalizer-gi"
                        )
                    })
                },
            ) && complete_suffix(&self.resource, particle, StructuralPos::is_particle)
        })
    }

    #[must_use]
    pub fn has_attached_resultative_inflection(&self, text: &str, host_pos: PredicatePos) -> bool {
        Self::has_matching_vowel_auxiliary_inflection(
            text,
            host_pos,
            |lemma| lemma == ATTACHED_RESULTATIVE_LEMMA,
            |_| true,
        )
    }

    /// Finds the adjective and attached change-of-state auxiliary (KRDict 77247).
    #[must_use]
    pub fn has_adjective_change_of_state(&self, text: &str) -> bool {
        let connective = |pos| pos == StructuralPos::EC;
        text.char_indices().skip(1).any(|(split, _)| {
            let (host, auxiliary) = text.split_at(split);
            ends_in_vowel_connective_surface(host)
                && crate::predicate::has_complete_resultative_inflection(auxiliary)
                && (predicate_inflected_path(
                    &self.resource,
                    host,
                    |pos| pos == StructuralPos::VA,
                    connective,
                ) || derived_inflected_path(
                    &self.resource,
                    host,
                    |pos| pos == StructuralPos::XSA,
                    connective,
                ))
        })
    }

    #[must_use]
    pub fn has_adnominal_auxiliary_pair(&self, host: &str, modifier: &str) -> bool {
        let compatible = if host.ends_with('고') {
            go_auxiliary_inflections(modifier).any(|form| matches_predicate_branch(modifier, form))
                && self.has_complete_connective_path(host)
        } else {
            host.ends_with('지')
                && matches_negative_auxiliary_inflection(modifier, PredicatePos::AuxiliaryVerb)
                && self.has_negative_connective_host(host)
        };
        compatible
            && self.supports_auxiliary_sequence_matching(
                modifier,
                crate::DEFAULT_LATTICE_NODE_LIMIT,
                |_| true,
                |positions| positions.last() == Some(&StructuralPos::ETM),
            )
            && !self.has_exact_nominal_surface(modifier)
            && !self.has_compound_noun_surface(modifier)
            && complete_nominal_particle_host_with(
                &self.resource,
                modifier,
                has_grammatical_particle_chain,
            )
            .is_none()
    }

    #[must_use]
    pub fn has_progressive_or_desiderative_ending(
        &self,
        connective: &str,
        auxiliary: &str,
    ) -> bool {
        if !Self::has_matching_vowel_auxiliary_inflection(
            connective,
            PredicatePos::Verb,
            |_| true,
            |ending| ending.is_some_and(|rule| rule.as_str() == "ending.connective-go"),
        ) {
            return false;
        }
        go_auxiliary_inflections(auxiliary).any(|form| matches_predicate_branch(auxiliary, form))
            && self.supports_auxiliary_sequence_matching(
                auxiliary,
                crate::DEFAULT_LATTICE_NODE_LIMIT,
                |_| true,
                |positions| positions.last() == Some(&StructuralPos::EF),
            )
    }

    #[cfg(any(test, feature = "syntax-diagnostics"))]
    #[must_use]
    pub(super) fn has_go_auxiliary_form(&self, text: &str) -> bool {
        go_auxiliary_inflections(text).any(|form| matches_predicate_branch(text, form))
    }

    #[must_use]
    pub fn has_progressive_auxiliary_inflection(&self, text: &str) -> bool {
        let forms = || {
            go_auxiliary_inflections(text).filter(|form| form.pos == PredicatePos::AuxiliaryVerb)
        };
        forms().any(|form| matches_predicate_branch(text, form))
            || (PROGRESSIVE_OR_DESIDERATIVE_AUXILIARIES
                .iter()
                .any(|(lemma, pos)| {
                    *pos == PredicatePos::AuxiliaryVerb
                        && text.chars().next() == lemma.chars().next()
                })
                && text.char_indices().skip(2).any(|(split, _)| {
                    let (inflection, particle) = text.split_at(split);
                    super::lexical::has_grammatical_particle_chain(inflection, particle)
                        && forms().any(|form| {
                            matches_predicate_branch_with_ending(inflection, form, |ending| {
                                ending.is_some_and(|rule| {
                                    matches!(
                                        rule.as_str(),
                                        "ending.nominalizer" | "ending.nominalizer-gi"
                                    )
                                })
                            })
                        })
                }))
    }

    #[cfg(any(feature = "syntax-diagnostics", test))]
    pub(super) fn has_any_vowel_auxiliary(text: &str) -> bool {
        // Token discovery precedes choosing a verb or adjective host. The
        // relation verifier still checks the specific host on each edge.
        vowel_candidates(text).any(|entry| {
            completes_attached_predicate(text, entry.form)
                && matches_predicate_branch(text, entry.form)
        })
    }

    pub(super) fn has_matching_vowel_auxiliary_inflection(
        text: &str,
        host_pos: PredicatePos,
        accepts_lemma: impl Fn(&str) -> bool,
        accepts_ending: impl Fn(Option<&crate::RuleId>) -> bool,
    ) -> bool {
        vowel_candidates(text).any(
            |VowelAuxiliaryInflection {
                 lemma, host, form, ..
             }| {
                accepts_lemma(lemma)
                    && host.accepts(host_pos)
                    && completes_attached_predicate(text, form)
                    && matches_predicate_branch_with_ending(text, form, &accepts_ending)
            },
        )
    }

    /// 관형형을 요구하는 보조 용언이면 선행 어절 부분의 결합 가능성을 반환한다.
    /// 다른 문형은 해당 문형의 검증기에 맡긴다.
    #[must_use]
    pub fn adnominal_auxiliary_host(&self, host: &str, stem: &str) -> Option<bool> {
        let &(_, _, _, future, present_or_past) = ADNOMINAL_AUXILIARIES
            .iter()
            .find(|(lemma, ..)| lemma.strip_suffix('다') == Some(stem))?;
        let last = host.chars().next_back().and_then(decompose_syllable)?;
        let compatible = match last.jongseong {
            crate::hangul::JONG_RIEUL => future,
            crate::hangul::JONG_NIEUN => present_or_past,
            _ => false,
        };
        Some(compatible && super::lexical::adnominal_before_auxiliary(&self.resource, host))
    }

    #[must_use]
    pub fn has_adnominal_auxiliary_tail(
        &self,
        text: &str,
        future: bool,
        present_or_past: bool,
    ) -> bool {
        if !ADNOMINAL_AUXILIARIES
            .iter()
            .any(|(lemma, _, _, _, _)| text.chars().next() == lemma.chars().next())
        {
            return false;
        }
        let forms = auxiliary_inflections();
        (future && matches_predicate_inflection(text, &forms.future))
            || (present_or_past && matches_predicate_inflection(text, &forms.present_or_past))
    }

    #[must_use]
    pub fn supports_auxiliary_with_fused_prefinal(&self, text: &str, node_limit: usize) -> bool {
        self.supports_auxiliary_sequence_matching(
            text,
            node_limit,
            |endings| endings.first() == Some(&StructuralPos::EP),
            |_| true,
        )
    }

    fn supports_auxiliary_sequence_matching(
        &self,
        text: &str,
        node_limit: usize,
        accepts_auxiliary_endings: impl Fn(&[StructuralPos]) -> bool,
        accepts_last_segment: impl Fn(&[StructuralPos]) -> bool,
    ) -> bool {
        if text.is_empty() {
            return false;
        }
        let mut visited = vec![false; text.len() + 1];
        let mut pending = vec![0];
        let mut nodes = 0;
        while let Some(start) = pending.pop() {
            if nodes > node_limit {
                return false;
            }
            if start == text.len() && start > 0 {
                return true;
            }
            self.resource.common_prefix_positions(
                &text.as_bytes()[start..],
                |length, positions| {
                    if length == 0 || start + length > text.len() {
                        return;
                    }
                    nodes += 1;
                    let allowed = if start == 0 {
                        positions.first() == Some(&StructuralPos::VX)
                            && positions[1..].iter().all(|pos| pos.is_ending())
                            && accepts_auxiliary_endings(&positions[1..])
                    } else {
                        positions.iter().all(|pos| pos.is_ending())
                    };
                    if allowed {
                        let end = start + length;
                        if !visited[end] && (end != text.len() || accepts_last_segment(positions)) {
                            visited[end] = true;
                            pending.push(end);
                        }
                    }
                },
            );
        }
        false
    }

    #[must_use]
    pub fn whole_predicate_conflicts(
        &self,
        text: &str,
        anchor_len: usize,
        pos: PredicatePos,
    ) -> bool {
        self.whole_predicate_conflicts_at(text, 0..anchor_len, pos)
    }

    #[must_use]
    pub fn whole_predicate_conflicts_at(
        &self,
        text: &str,
        anchor: Range<usize>,
        pos: PredicatePos,
    ) -> bool {
        self.whole_predicate_conflicts_matching(text, anchor, pos, |_| true)
    }

    #[must_use]
    pub fn whole_predicate_conflicts_without_auxiliary(
        &self,
        text: &str,
        anchor_len: usize,
        pos: PredicatePos,
    ) -> bool {
        self.whole_predicate_conflicts_matching(text, 0..anchor_len, pos, |positions| {
            !is_attached_auxiliary_whole_path(positions)
        })
    }

    fn whole_predicate_conflicts_matching(
        &self,
        text: &str,
        anchor: Range<usize>,
        pos: PredicatePos,
        competes: impl Fn(&[StructuralPos]) -> bool,
    ) -> bool {
        if anchor.is_empty()
            || anchor.end > text.len()
            || !text.is_char_boundary(anchor.start)
            || !text.is_char_boundary(anchor.end)
        {
            return false;
        }
        let mut whole_predicate = false;
        let mut aligned_query_stem = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |length, analysis| {
                if length != text.len() {
                    return;
                }
                let Some(first) = analysis.positions().first() else {
                    return;
                };
                if !first.is_predicate() {
                    return;
                }
                whole_predicate |= competes(analysis.positions());
                aligned_query_stem |= analysis.components().any(|component| {
                    component.span == anchor && predicate_pos_matches(component.pos, pos)
                });
            });
        whole_predicate && !aligned_query_stem
    }

    #[must_use]
    pub fn has_declared_compound_predicate_component(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
    ) -> bool {
        let mut aligned = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |length, analysis| {
                if aligned
                    || length < anchor.end
                    || compound_predicate_pos(analysis.positions()).is_none()
                {
                    return;
                }
                aligned = analysis.components().any(|component| {
                    component.span == anchor
                        && source_positions
                            .iter()
                            .any(|pos| predicate_pos_matches(component.pos, pos))
                });
            });
        aligned
    }

    #[must_use]
    pub fn has_source_aligned_compound_predicate_component(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
        node_limit: usize,
    ) -> bool {
        self.source_aligned_compound_predicate_component(text, anchor, source_positions, node_limit)
            .unwrap_or(false)
    }

    /// 단일 어간이나 접사의 내부 경계와 독립 동사의 활용이 겹치는 경우.
    #[must_use]
    pub fn splits_internal_stem(
        &self,
        word: &str,
        core: Range<usize>,
        lemma: &str,
        positions: PredicatePosSet,
        limit: usize,
    ) -> bool {
        const INTERNAL: &[(&str, &str)] =
            include!("../../../../data/rules/stdict-internal-stems.rs");
        let Some(prefix) = word.get(..core.start) else {
            return false;
        };
        let Some(tail) = word.get(core.start..) else {
            return false;
        };
        let Some(stem) = lemma.strip_suffix('다') else {
            return false;
        };
        // 키-어와 켜-어의 축약이 같은 음절에서 끝난다.
        let end = if stem == "켜" && tail.starts_with(['켜', '켰']) {
            "키"
        } else {
            stem
        };
        let internal = INTERNAL.iter().any(|&(left, right)| {
            right == end
                && (left == prefix
                    || (left == "시"
                        && prefix.strip_suffix(left).is_some_and(|base| {
                            self.has_exact_common_noun_surface(base)
                                || self.has_compound_noun_surface(base)
                        })))
        });
        internal
            && !self.has_vowel_connective_host(prefix)
            && !self.has_declared_compound_predicate_component(word, core.clone(), positions)
            && matches!(
                self.source_aligned_compound_predicate_component(word, core, positions, limit),
                Ok(false)
            )
    }

    #[must_use]
    pub fn overlaps_nominal_derivation(&self, word: &str, core: Range<usize>) -> bool {
        let start = core.start;
        let Some(tail) = word.get(start..) else {
            return false;
        };
        let prefix = &word[..start];
        // -품(358762), -배기(430751), -기(47499)의 앞 명사와
        // 뒤 조사를 한 경계에서 확인한다.
        let (base, suffix) = if tail.starts_with('품') {
            (prefix, "품")
        } else if tail.starts_with("배기") {
            (prefix, "배기")
        } else if word.get(core.end..).is_some_and(|s| s.starts_with('기'))
            && !self.has_exact_non_copula_predicate_surface(&word[..core.end])
            && prefix.ends_with(|c| crate::decompose_syllable(c).is_some_and(|s| s.jongseong != 0))
        {
            (&word[..core.end], "기")
        } else {
            return false;
        };
        let (host, particles) = word.split_at(base.len() + suffix.len());
        self.has_exact_common_noun_surface(base)
            && if suffix == "기" {
                // 기구 접미사와의 결합은 어기와 분절이 확인된 경우만 쓴다.
                // 반-세기(131144)에서 반세를 어기로 취하지 않는다.
                const BASES: &[&str] = include!("../../../../data/rules/nikl-instrument-bases.rs");
                BASES.binary_search(&base).is_ok() && self.has_source_nominal_suffix(suffix)
            } else {
                self.has_exact_common_noun_surface(host)
            }
            && !self.has_vowel_connective_host(prefix)
            && (particles.is_empty()
                || has_grammatical_particle_chain(host, particles)
                || suffix
                    .chars()
                    .next_back()
                    .is_some_and(|last| verify_copula_surface_after_nominal(last, particles)))
    }

    /// 사전 파생 관계는 활용 전 어간으로, 합성 성분은 원문에서 확인한다.
    #[must_use]
    pub fn crosses_inflected_voice_suffix(
        &self,
        word: &str,
        core: Range<usize>,
        suffix: &str,
        positions: PredicatePosSet,
        limit: usize,
    ) -> bool {
        let Some(prefix) = word.get(..core.start) else {
            return false;
        };
        if prefix.chars().count() != 1
            || !prefix.ends_with(crate::hangul::has_final)
            || !has_exact_sequence(&self.resource, prefix, &[StructuralPos::VV])
            || self.has_complete_connective_path(prefix)
        {
            return false;
        }
        let stem = format!("{prefix}{suffix}");
        crate::predicate::is_single_syllable_voice_derivative(&stem)
            && has_exact_sequence(&self.resource, &stem, &[StructuralPos::VV])
            && !self.has_declared_compound_predicate_component(word, core.clone(), positions)
            && matches!(
                self.source_aligned_compound_predicate_component(word, core, positions, limit),
                Ok(false)
            )
    }

    /// An isolated dictionary entry for the tail cannot join two bare stems.
    #[must_use]
    pub fn crosses_bound_stem(
        &self,
        word: &str,
        core: Range<usize>,
        positions: PredicatePosSet,
        limit: usize,
    ) -> bool {
        let Some(prefix) = word.get(..core.start) else {
            return false;
        };
        let mut chars = prefix.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !crate::hangul::has_final(first) || chars.next().is_some() {
            return false;
        }
        // ㄹ + 리 also occurs after a changed 르 stem. A homographic noun
        // cannot serve as the missing connective of a second verb.
        let liquid = crate::hangul::has_rieul_final(first)
            && word.get(core.clone()) == Some("리")
            && !self.has_complete_connective_path(prefix);
        let voice = (liquid
            || (word
                .get(..core.end)
                .is_some_and(crate::predicate::is_single_syllable_voice_derivative)
                && self.has_only_bound_predicate_stem(prefix)
                && has_exact_sequence(&self.resource, prefix, &[StructuralPos::VV])))
            && word
                .get(..core.end)
                .is_some_and(|stem| has_exact_sequence(&self.resource, stem, &[StructuralPos::VV]));
        // -았-(표준 457085), -겠-(394738) 등의 앞에 남은 어간은
        // 연결 어미 없이 독립 동사를 이을 수 없다.
        let prefinal = word.get(core.clone()).is_some_and(|part| {
            has_exact_sequence(&self.resource, part, &[StructuralPos::EP])
                && !has_exact_sequence(&self.resource, part, &[StructuralPos::VV])
        }) && self.has_only_bound_predicate_stem(prefix)
            && [StructuralPos::VV, StructuralPos::VA]
                .iter()
                .any(|pos| has_exact_sequence(&self.resource, prefix, &[*pos]))
            && !self.has_complete_connective_path(prefix)
            && self.supports_ending_suffix_path(word, core.end, limit);
        (voice || prefinal)
            && !self.has_declared_compound_predicate_component(word, core.clone(), positions)
            && matches!(
                self.source_aligned_compound_predicate_component(word, core, positions, limit),
                Ok(false)
            )
    }

    fn source_aligned_compound_predicate_component(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
        node_limit: usize,
    ) -> Result<bool, ConstraintUnavailable> {
        if anchor.is_empty()
            || anchor.start == 0
            || anchor.end > text.len()
            || !text.is_char_boundary(anchor.start)
            || !text.is_char_boundary(anchor.end)
        {
            return Err(ConstraintUnavailable::InvalidSpans);
        }
        let graph = EdgeGraph::collect(&self.resource, text, node_limit)?;
        let facts = CommonPathFacts::collect(text, &graph);
        let components = compound_predicate_components(
            text,
            &self.resource,
            &graph,
            &facts.predicate_boundaries,
            &facts.terminal_ending_positions,
        );
        Ok(supports_compound_predicate_component(
            &components,
            &anchor,
            |component_pos| {
                source_positions
                    .iter()
                    .any(|pos| predicate_pos_matches(component_pos.as_str(), pos))
            },
            || {
                // A whole edge itself completes the path from the first byte to the last.
                graph.starting_at(0).iter().any(|edge| {
                    if edge.span.end != text.len() {
                        return false;
                    }
                    let mut positions = graph
                        .positions(edge)
                        .iter()
                        .filter_map(|pos| pos.fine_pos());
                    matches!(
                        positions.next(),
                        Some(DataFinePos::Mm | DataFinePos::Mag | DataFinePos::Maj)
                    ) && positions.next().is_none()
                })
            },
        ))
    }

    /// 수량구의 단위 명사에 붙은 접미사와 조사를 관형형으로 잘못 분리하는지 확인한다.
    #[must_use]
    pub fn splits_counted_suffix(
        &self,
        count: &str,
        word: &str,
        core: Range<usize>,
        positions: PredicatePosSet,
        limit: usize,
    ) -> bool {
        let (Some(unit), Some(suffix), Some(tail)) = (
            word.get(..core.start),
            word.get(core.clone()),
            word.get(core.end..),
        ) else {
            return false;
        };
        if !self.has_source_nominal_suffix(suffix)
            || !self.has_exact_counter(unit)
            || !self.has_counted_unit_frame(count, unit)
            || !has_grammatical_particle_chain(suffix, tail)
            || self.has_attested_predicate_ending_path(word)
            || self.has_declared_compound_predicate_component(word, core.clone(), positions)
        {
            return false;
        }
        // 시간의 시+간처럼 단위 내부의 별도 EC가 받침으로 끝나면
        // 붙여 쓸 모음 연결형이 아니다. 통째 활용과 명시된 합성 분절은 보존한다.
        let split_ending = unit.char_indices().skip(1).any(|(start, _)| {
            let ending = &unit[start..];
            ending.ends_with(crate::has_final)
                && self.has_source_nominal_suffix(ending)
                && has_exact_sequence(&self.resource, ending, &[StructuralPos::EC])
        }) && !self.has_vowel_connective_host(unit);
        match self.source_aligned_compound_predicate_component(word, core, positions, limit) {
            Ok(aligned) => split_ending || (!aligned && !self.has_complete_connective_path(unit)),
            Err(_) => false,
        }
    }

    /// 명사 내부의 관형형 앞에 붙은 체언은 -아/-어 연결형 자리를 채울 수 없다.
    #[must_use]
    pub fn splits_prefixed_noun(
        &self,
        word: &str,
        core: Range<usize>,
        positions: PredicatePosSet,
        limit: usize,
    ) -> bool {
        let Some(prefix) = word.get(..core.start) else {
            return false;
        };
        core.end == word.len()
            && super::lexical::splits_prefixed_noun(&self.resource, word, prefix)
            && !self.has_exact_non_copula_predicate_surface(word)
            && !self.has_attested_predicate_ending_path(word)
            && !self.has_declared_compound_predicate_component(word, core.clone(), positions)
            && matches!(
                self.source_aligned_compound_predicate_component(word, core, positions, limit),
                Ok(false)
            )
    }

    /// A nominal prefix cannot introduce an attached verb inside a derived noun.
    #[must_use]
    pub fn splits_nominal_base_before_suffix(
        &self,
        word: &str,
        core: Range<usize>,
        positions: PredicatePosSet,
        limit: usize,
    ) -> bool {
        let (Some(prefix), Some(base), Some(suffix)) = (
            word.get(..core.start),
            word.get(..core.end),
            word.get(core.end..),
        ) else {
            return false;
        };
        !prefix.is_empty()
            && self.has_source_nominal_suffix(suffix)
            && (self.has_exact_common_noun_surface(base)
                || self.has_exact_proper_name_surface(base))
            && (self.has_exact_common_noun_surface(prefix)
                || self.has_exact_proper_name_surface(prefix))
            && !self.has_complete_connective_path(prefix)
            && !self.has_exact_non_copula_predicate_surface(base)
            && !self.has_attested_predicate_ending_path(word)
            && !self.has_declared_compound_predicate_component(word, core.clone(), positions)
            && matches!(
                self.source_aligned_compound_predicate_component(word, core, positions, limit),
                Ok(false)
            )
    }

    /// Checks a predicate start strictly inside the first verified case particle.
    #[must_use]
    pub fn predicate_starts_inside_case_particle(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
        particles: &crate::ParticleVerifier,
    ) -> bool {
        let Some(prefix) = text.get(..anchor.start) else {
            return false;
        };
        let Some(stem) = text.get(..anchor.end) else {
            return false;
        };
        if anchor.is_empty() || source_positions == PredicatePosSet::EMPTY {
            return false;
        }
        let overlaps_particle = prefix.char_indices().skip(1).any(|(start, _)| {
            let (host, following) = text.split_at(start);
            particles.has_initial_case_crossing(host, following, anchor.start - start)
                && super::lexical::case_particle_host(&self.resource, host)
        });
        overlaps_particle
            && !complete_connective_path(&self.resource, prefix)
            && !self.has_exact_non_copula_predicate_surface(stem)
            && !self.has_declared_compound_predicate_component(text, anchor, source_positions)
    }

    /// Checks a complete nominal and its particle chain at an apparent verb start.
    #[must_use]
    pub fn has_bound_particle_tail(&self, prefix: &str, tail: &str) -> bool {
        let host = match tail {
            "까지" => prefix.strip_suffix('에').unwrap_or(prefix),
            "보다" => prefix,
            "만" | "든" => {
                let Some(base) = prefix
                    .strip_suffix("으로")
                    .or_else(|| prefix.strip_suffix('로'))
                else {
                    return false;
                };
                base
            }
            "차도" => {
                let Some(base) = prefix.strip_suffix('조') else {
                    return false;
                };
                base
            }
            _ => return false,
        };
        if host.is_empty()
            || (ends_in_vowel_connective_surface(prefix)
                && (prefix == host || self.has_vowel_connective_host(prefix)))
        {
            return false;
        }
        let particle = format!("{}{tail}", &prefix[host.len()..]);
        has_grammatical_particle_chain(host, &particle)
            && super::lexical::case_particle_host(&self.resource, host)
            && !self.has_exact_non_copula_predicate_surface(prefix)
    }

    /// Checks an attached predicate after a source-attested present declarative.
    #[must_use]
    pub fn predicate_follows_present_declarative(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
    ) -> bool {
        let (Some(prefix), Some(stem)) = (text.get(..anchor.start), text.get(..anchor.end)) else {
            return false;
        };
        if !prefix
            .strip_suffix('다')
            .and_then(|host| host.chars().next_back())
            .and_then(decompose_syllable)
            .is_some_and(|host| host.jongseong == crate::hangul::JONG_NIEUN)
        {
            return false;
        }
        let mut terminal = false;
        let mut open = false;
        self.resource
            .exact_positions(prefix.as_bytes(), |positions| {
                let [first, endings @ ..] = positions else {
                    return;
                };
                if !matches!(
                    *first,
                    StructuralPos::VV | StructuralPos::VA | StructuralPos::VX | StructuralPos::XSV
                ) || !endings.iter().all(|pos| pos.is_ending())
                {
                    return;
                }
                terminal |= endings.last() == Some(&StructuralPos::EF);
                open |= endings.is_empty() || endings.last() == Some(&StructuralPos::EC);
            });
        terminal
            && !open
            && !self.has_exact_non_copula_predicate_surface(stem)
            && !self.has_declared_compound_predicate_component(text, anchor, source_positions)
    }

    /// Checks for a complete predicate crossing an unlicensed fused boundary.
    #[must_use]
    pub fn predicate_crosses_unfusible_connective(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
        node_limit: usize,
    ) -> bool {
        if !text
            .get(..anchor.start)
            .is_some_and(is_unfusible_connective_syllable)
            || anchor.is_empty()
            || !text.is_char_boundary(anchor.end)
            || source_positions == PredicatePosSet::EMPTY
        {
            return false;
        }
        let mut unaligned_connective = false;
        let mut aligned_connective = false;
        let mut aligned_predicate = false;
        let mut crossing = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |length, analysis| {
                let positions = analysis.positions();
                if length == anchor.start
                    && matches!(
                        positions,
                        [StructuralPos::VV | StructuralPos::VA, StructuralPos::EC]
                    )
                {
                    if analysis.components().any(|component| component.pos == "EC") {
                        aligned_connective = true;
                    } else {
                        unaligned_connective = true;
                    }
                }
                if length < anchor.end {
                    return;
                }
                let Some((head, endings)) = positions.split_first() else {
                    return;
                };
                if head.is_predicate()
                    && complete_inflected_ending(&self.resource, text, length, endings, |last| {
                        matches!(last, StructuralPos::EC | StructuralPos::EF)
                    })
                {
                    crossing = true;
                    aligned_predicate |= analysis.components().any(|component| {
                        component.span == anchor
                            && source_positions
                                .iter()
                                .any(|pos| predicate_pos_matches(component.pos, pos))
                    });
                }
            });
        crossing
            && unaligned_connective
            && !aligned_connective
            && !aligned_predicate
            && self.source_aligned_compound_predicate_component(
                text,
                anchor,
                source_positions,
                node_limit,
            ) == Ok(false)
    }

    /// Checks the POS of an aligned predicate tail in a nominal-led lexical compound.
    #[must_use]
    pub fn conflicts_with_declared_nominal_predicate_tail(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
        node_limit: usize,
    ) -> bool {
        let Some((stem, ending)) = text.split_at_checked(anchor.end) else {
            return false;
        };
        if anchor.start == 0
            || anchor.is_empty()
            || ending.is_empty()
            || source_positions == PredicatePosSet::EMPTY
        {
            return false;
        }
        let mut incompatible = false;
        let mut compatible = false;
        self.resource
            .common_prefix_analysis_refs(stem.as_bytes(), |length, analysis| {
                if length != stem.len()
                    || !analysis.positions().iter().any(|pos| pos.is_predicate())
                {
                    return;
                }
                compatible |= analysis.positions().iter().any(|pos| {
                    source_positions
                        .iter()
                        .any(|source| structural_predicate_pos_matches(*pos, source))
                });
                let mut components = analysis.components();
                let Some(first) = components.next() else {
                    return;
                };
                let Some(last) = components.last() else {
                    return;
                };
                if first.span.start == 0
                    && DataFinePos::parse(first.pos).is_some_and(DataFinePos::is_nominal)
                    && last.span == anchor
                    && DataFinePos::parse(last.pos).is_some_and(DataFinePos::is_predicate)
                {
                    let matches = source_positions
                        .iter()
                        .any(|pos| predicate_pos_matches(last.pos, pos));
                    compatible |= matches;
                    incompatible |= !matches;
                }
            });
        incompatible
            && !compatible
            && complete_suffix(&self.resource, ending, StructuralPos::is_ending)
            && self.source_aligned_compound_predicate_component(
                text,
                anchor,
                source_positions,
                node_limit,
            ) == Ok(false)
    }

    #[must_use]
    pub fn has_attached_auxiliary_whole_path(&self, text: &str) -> bool {
        let mut supported = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            supported |= is_attached_auxiliary_whole_path(positions);
        });
        supported
    }

    /// Checks whether an attested host crosses an internal predicate stem before a vowel auxiliary.
    #[must_use]
    pub fn has_crossing_vowel_auxiliary_host(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
        node_limit: usize,
    ) -> bool {
        let Some(prefix) = text.get(..anchor.start) else {
            return false;
        };
        if self.has_complete_connective_path(prefix)
            || self.has_complete_nominal_surface(prefix)
            || self.has_whole_modifier(prefix)
            || self.has_source_nominal_prefix(prefix)
        {
            return false;
        }
        let Some(following) = text.get(anchor.end..) else {
            return false;
        };
        following.char_indices().any(|(offset, _)| {
            let (host, auxiliary) = text.split_at(anchor.end + offset);
            ends_in_vowel_connective_surface(host)
                && [PredicatePos::Verb, PredicatePos::Adjective]
                    .into_iter()
                    .any(|pos| {
                        predicate_inflected_path(
                            &self.resource,
                            host,
                            |head| structural_predicate_pos_matches(head, pos),
                            |ending| ending == StructuralPos::EC,
                        ) && self.has_vowel_auxiliary_inflection(auxiliary, pos)
                    })
        }) && self.source_aligned_compound_predicate_component(
            text,
            anchor,
            source_positions,
            node_limit,
        ) == Ok(false)
    }

    #[must_use]
    pub fn has_unambiguous_predicate_surface(
        &self,
        text: &str,
        source_positions: PredicatePosSet,
    ) -> bool {
        let mut found = false;
        let mut conflicting = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            let compatible = positions.split_first().is_some_and(|(first, endings)| {
                source_positions
                    .iter()
                    .any(|pos| structural_predicate_pos_matches(*first, pos))
                    && endings.iter().all(|pos| pos.is_ending())
            });
            let predicate_only = positions.split_first().is_some_and(|(first, endings)| {
                first.is_predicate() && endings.iter().all(|pos| pos.is_ending())
            });
            found |= compatible;
            conflicting |= !predicate_only;
        });
        found && !conflicting
    }

    #[must_use]
    pub fn has_derived_predicate_connective_surface(
        &self,
        text: &str,
        source_positions: PredicatePosSet,
    ) -> bool {
        let mut found = false;
        self.resource
            .common_prefix_positions(text.as_bytes(), |length, root| {
                if length >= text.len() || !matches!(root, [StructuralPos::NNG | StructuralPos::XR])
                {
                    return;
                }
                let tail = &text[length..];
                found |= (source_positions.contains(PredicatePos::Verb)
                    && has_exact_sequence(
                        &self.resource,
                        tail,
                        &[StructuralPos::XSV, StructuralPos::EC],
                    ))
                    || (source_positions.contains(PredicatePos::Adjective)
                        && has_exact_sequence(
                            &self.resource,
                            tail,
                            &[StructuralPos::XSA, StructuralPos::EC],
                        ));
            });
        found
    }

    /// Checks the nominal boundary crossed by a partial connective or nominalization.
    #[must_use]
    pub fn has_nominal_attachment_after_connective(
        &self,
        text: &str,
        core_end: usize,
        ending_end: usize,
        source_positions: PredicatePosSet,
    ) -> bool {
        let Some((host, tail)) = text.split_at_checked(ending_end) else {
            return false;
        };
        // 피-(360443) + 명사. -지 뒤에 명사 잔여부를 바로 붙일 수 없다.
        if text.get(..core_end) == Some("피")
            && host.get(core_end..) == Some("지")
            && self.has_source_nominal_prefix("피")
            && self.has_exact_common_noun_surface(&text[core_end..])
            && self.has_exact_common_noun_surface(tail)
            && !self.has_attested_predicate_ending_path(tail)
        {
            return true;
        }
        if core_end >= ending_end
            || !has_exact_sequence(&self.resource, host, &[StructuralPos::NNG])
                && !has_exact_sequence(&self.resource, host, &[StructuralPos::XR])
        {
            return false;
        }
        let mut derived = self.has_inflected_derivational_suffix(tail, ['하', '해']);
        // 조건 어미 뒤에 명사와 지정사 인용형을 한 어절로 이을 수 없다.
        if host.get(core_end..) == Some("면")
            && self.has_exact_common_noun_surface(host)
            && tail.strip_suffix("라는").is_some_and(|noun| {
                self.has_exact_common_noun_surface(noun)
                    && noun
                        .chars()
                        .next_back()
                        .is_some_and(|last| verify_copula_surface_after_nominal(last, "라는"))
            })
        {
            derived = true;
        }
        // 표준국어대사전 474134의 -적은 명사나 명사구에 붙는다.
        // 별도 어절의 의존 명사 적(478505)은 이 경계에 포함되지 않는다.
        if matches!(host.get(core_end..), Some("기" | "실"))
            && let Some(rest) = tail.strip_prefix('적')
            && self.has_source_nominal_suffix("적")
            && self.has_exact_common_noun_surface(host)
        {
            derived |= rest.is_empty()
                || has_grammatical_particle_chain("적", rest)
                || verify_copula_surface_after_nominal('적', rest);
        }
        // -고·-지는 지정사의 체언이나 -어 드리다의 모음 연결형이 될 수 없다.
        if matches!(host.get(core_end..), Some("고" | "지")) {
            derived |= self.has_source_nominal_suffix(tail)
                && !self.has_exact_ending_surface(tail)
                && self.has_exact_common_noun_surface(host);
            derived |= (DOEDA_HOSTS.binary_search(&host).is_ok()
                && self.has_inflected_derivational_suffix(tail, ['되', '돼']))
                || (tail.starts_with('드')
                    && has_exact_sequence(&self.resource, "드리", &[StructuralPos::XSV])
                    && Self::has_matching_vowel_auxiliary_inflection(
                        tail,
                        PredicatePos::Verb,
                        |lemma| lemma == "드리다",
                        |_| true,
                    ))
                || (tail
                    .chars()
                    .next()
                    .is_some_and(|c| crate::drop_final(c).unwrap_or(c) == '이')
                    && host
                        .chars()
                        .next_back()
                        .is_some_and(|last| verify_copula_surface_after_nominal(last, tail)));
        }
        let mut compound = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |length, analysis| {
                if length <= ending_end {
                    return;
                }
                // The apparent ending may stop at the first constituent of a
                // nominal compound. Require an aligned, complete nominal host.
                if !derived && length < text.len() && analysis.positions() == [StructuralPos::NNG] {
                    let mut parts = analysis.components();
                    if parts
                        .next()
                        .is_some_and(|p| p.span == (0..ending_end) && p.pos == "NNG")
                        && parts
                            .next()
                            .is_some_and(|p| p.span == (ending_end..length) && p.pos == "NNG")
                        && parts.next().is_none()
                    {
                        derived =
                            self.has_inflected_derivational_suffix(&text[length..], ['하', '해']);
                    }
                }
                if compound_predicate_pos(analysis.positions()).is_none() {
                    return;
                }
                compound |= analysis.components().any(|part| {
                    part.span == (0..core_end)
                        && source_positions
                            .iter()
                            .any(|pos| predicate_pos_matches(part.pos, pos))
                });
            });
        derived && !compound
    }

    #[must_use]
    pub fn has_conflicting_derived_ha_suffix(
        &self,
        text: &str,
        anchor: Range<usize>,
        source_positions: PredicatePosSet,
    ) -> bool {
        let Some((host, suffix)) = text.split_at_checked(anchor.start) else {
            return false;
        };
        if !self.has_inflected_derivational_suffix(suffix, ['하', '해']) {
            return false;
        }
        let mut derived_root = false;
        let mut aligned_compound_predicate = false;
        self.resource
            .common_prefix_analysis_refs(text.as_bytes(), |length, analysis| {
                if length == anchor.start {
                    derived_root |= matches!(
                        analysis.positions(),
                        [StructuralPos::NNG | StructuralPos::XR]
                    );
                }
                if length != text.len() {
                    return;
                }
                aligned_compound_predicate |= compound_predicate_pos(analysis.positions())
                    .is_some_and(|pos| {
                        source_positions
                            .iter()
                            .any(|source| predicate_pos_matches(pos.as_str(), source))
                            && analysis.components().any(|component| {
                                component.span == anchor && component.pos == pos.as_str()
                            })
                    });
            });
        if aligned_compound_predicate {
            return false;
        }
        if derived_root {
            return !(host.ends_with("하여") && complete_connective_path(&self.resource, host));
        }
        // The attached auxiliary -어하다 needs a vowel connective (stdict 363685).
        // An arbitrary EC, such as conditional -면, does not license this join.
        (HA_ROOTS.binary_search(&host).is_ok() || self.has_change_of_state_nominal(host))
            && !(ends_in_vowel_connective_surface(host)
                && complete_connective_path(&self.resource, host))
    }

    /// 표준국어대사전 415398·92686. 독립 동사는 띄어 쓰고 보조 동사는 -어 뒤에 붙는다.
    #[must_use]
    pub fn conflicts_with_attached_deurida(
        &self,
        text: &str,
        anchor: Range<usize>,
        positions: PredicatePosSet,
    ) -> bool {
        let Some((host, _)) = text.split_at_checked(anchor.start) else {
            return false;
        };
        self.has_exact_common_noun_surface(host)
            && (!ends_in_vowel_connective_surface(host)
                || (DEURIDA_HOSTS.binary_search(&host).is_ok()
                    && !self.has_exact_non_copula_predicate_surface(host)
                    // -하-의 모음 연결형은 하여 또는 해다.
                    && (host.ends_with('하')
                        || !self.has_derived_predicate_connective_surface(host, positions))))
            && has_exact_sequence(&self.resource, "드리", &[StructuralPos::XSV])
            // 격자의 임의 EC + VX 경로에도 같은 -어 제약이 적용된다.
            && !self.has_declared_compound_predicate_component(text, anchor, positions)
            && !self.has_compound_head(host, text, "드리")
    }

    // 표준국어대사전 379257의 -화(化). 접두사와 명사 어기가 모두 정렬되어야 한다.
    fn has_change_of_state_nominal(&self, host: &str) -> bool {
        let Some(base) = host.strip_suffix('화').filter(|base| !base.is_empty()) else {
            return false;
        };
        let noun =
            |s| self.has_exact_common_noun_surface(s) || self.has_exact_proper_name_surface(s);
        self.has_source_nominal_suffix("화")
            && (noun(base)
                || derivation::CHANGE_NOMINALS.binary_search(&host).is_ok()
                || base.char_indices().skip(1).any(|(split, _)| {
                    self.has_source_nominal_prefix(&base[..split]) && noun(&base[split..])
                }))
    }

    /// Validates the derivational suffix -되- after a nominal or a root (KRDict 74902).
    #[must_use]
    pub fn has_conflicting_doeda_suffix(&self, text: &str, anchor: Range<usize>) -> bool {
        let Some((host, suffix)) = text.split_at_checked(anchor.start) else {
            return false;
        };
        let licenses_independent_verb = host.ends_with(['게', '면'])
            || host
                .strip_suffix(['도', '야'])
                .is_some_and(ends_in_vowel_connective_surface);
        if (DOEDA_HOSTS.binary_search(&host).is_err() && !self.has_change_of_state_nominal(host))
            || !self.has_inflected_derivational_suffix(suffix, ['되', '돼'])
            || (licenses_independent_verb
                && host
                    .char_indices()
                    .any(|(start, _)| complete_connective_path(&self.resource, &host[start..])))
        {
            return false;
        }
        !self.has_declared_compound_predicate_component(
            text,
            anchor,
            PredicatePosSet::one(PredicatePos::Verb),
        )
    }

    /// Checks whether an internal -되 ending would split an attested -되- derivation.
    #[must_use]
    pub fn connective_splits_doeda_suffix(
        &self,
        text: &str,
        core: Range<usize>,
        connective_end: usize,
        source_positions: PredicatePosSet,
    ) -> bool {
        let Some((through_ending, following)) = text.split_at_checked(connective_end) else {
            return false;
        };
        let Some(host) = through_ending.strip_suffix('되') else {
            return false;
        };
        let stem = host.len()..connective_end;
        if core.start == 0
            || core.end > stem.start
            || DOEDA_HOSTS.binary_search(&host).is_err()
            || self.has_declared_compound_predicate_component(text, core, source_positions)
        {
            return false;
        }
        following
            .char_indices()
            .skip(1)
            .map(|(end, _)| end)
            .chain(std::iter::once(following.len()))
            .any(|end| {
                end != 0
                    && self.has_inflected_derivational_suffix(
                        &text[stem.start..connective_end + end],
                        ['되', '돼'],
                    )
            })
    }

    /// A shared derivational path supports both readings. Return the boundary
    /// of the roots, leaving the choice of recovery policy to the caller.
    pub fn shared_derivation(
        &self,
        source: &str,
        corrected: &str,
        edit_end: usize,
    ) -> crate::Judgment<usize> {
        let mut result = crate::Judgment::Undetermined(crate::Uncertainty::NoSelectedPath);
        self.resource
            .common_prefix_positions(source.as_bytes(), |end, tags| {
                if end < edit_end || tags != [StructuralPos::XR] {
                    return;
                }
                let Some((root, suffix)) = corrected.split_at_checked(end) else {
                    return;
                };
                if !suffix.is_empty()
                    && suffix == &source[end..]
                    && root != &source[..end]
                    && has_exact_sequence(&self.resource, root, &[StructuralPos::XR])
                    && (self.has_inflected_derivational_suffix(suffix, ['하', '해'])
                        || self.has_inflected_derivational_suffix(suffix, ['되', '돼']))
                {
                    result = crate::Judgment::Satisfied(end);
                }
            });
        result
    }

    fn has_inflected_derivational_suffix(&self, tail: &str, stem_forms: [char; 2]) -> bool {
        if !tail.chars().next().is_some_and(|initial| {
            crate::hangul::replace_final(initial, crate::hangul::JONG_NONE)
                .is_some_and(|base| stem_forms.contains(&base))
        }) {
            return false;
        }
        let mut found = false;
        self.resource
            .common_prefix_positions(tail.as_bytes(), |end, positions| {
                let [
                    derivation @ (StructuralPos::XSV | StructuralPos::XSA),
                    endings @ ..,
                ] = positions
                else {
                    return;
                };
                if endings.is_empty()
                    && !stem_forms
                        .iter()
                        .any(|stem| end == stem.len_utf8() && tail.starts_with(*stem))
                {
                    return;
                }
                if found {
                    return;
                }
                let remaining = &tail[end..];
                found = complete_inflected_ending(&self.resource, tail, end, endings, |pos| {
                    matches!(
                        pos,
                        StructuralPos::EF
                            | StructuralPos::EC
                            | StructuralPos::ETM
                            | StructuralPos::ETN
                    )
                }) || remaining.char_indices().any(|(split, _)| {
                    let particles = &remaining[split..];
                    complete_inflected_ending(
                        &self.resource,
                        &tail[..end + split],
                        end,
                        endings,
                        |pos| match pos {
                            StructuralPos::ETN => complete_suffix(
                                &self.resource,
                                particles,
                                StructuralPos::is_particle,
                            ),
                            StructuralPos::EC => {
                                self.has_nominal_focus_particle_tail(particles)
                                    && super::lexical::has_auxiliary_particle_chain(
                                        &tail[..end + split],
                                        particles,
                                    )
                            }
                            _ => false,
                        },
                    )
                }) || (*derivation == StructuralPos::XSV
                    && remaining.char_indices().any(|(split, _)| {
                        let auxiliary = &remaining[split..];
                        tail[..end + split].ends_with('고')
                            && complete_inflected_ending(
                                &self.resource,
                                &tail[..end + split],
                                end,
                                endings,
                                |pos| pos == StructuralPos::EC,
                            )
                            && self.has_progressive_auxiliary_inflection(auxiliary)
                    }));
            });
        found
    }

    #[must_use]
    pub fn has_extended_predicate_prefix_path(
        &self,
        text: &str,
        core_len: usize,
        source_positions: PredicatePosSet,
        node_limit: usize,
    ) -> bool {
        if core_len >= text.len() || !text.is_char_boundary(core_len) {
            return false;
        }
        let mut prefix_ends = Vec::new();
        self.resource
            .common_prefix_positions(text.as_bytes(), |length, positions| {
                if length > core_len
                    && length < text.len()
                    && positions.first().is_some_and(|actual| {
                        positions.len() == 1
                            && source_positions
                                .iter()
                                .any(|pos| structural_predicate_pos_matches(*actual, pos))
                    })
                {
                    prefix_ends.push(length);
                }
            });
        prefix_ends
            .into_iter()
            .any(|end| self.supports_ending_suffix_path(text, end, node_limit))
    }

    #[must_use]
    pub fn has_unambiguous_attached_auxiliary_whole_path(&self, text: &str) -> bool {
        let mut found = false;
        let mut conflicting = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            let compatible = is_attached_auxiliary_whole_path(positions);
            found |= compatible;
            conflicting |= !compatible;
        });
        found && !conflicting
    }

    #[must_use]
    pub fn has_complete_attached_auxiliary_path(&self, text: &str, node_limit: usize) -> bool {
        EdgeGraph::collect(&self.resource, text, node_limit)
            .is_ok_and(|graph| has_complete_attached_auxiliary_path(text.len(), &graph))
    }

    /// 질의 어간 바로 뒤에서 시작한 연결 어미가 보조 용언 앞까지 닿는지 확인한다.
    #[must_use]
    pub fn has_split_predicate_connective(
        &self,
        host: &str,
        core_len: usize,
        positions: PredicatePosSet,
    ) -> bool {
        let Some((stem, ending)) = host.split_at_checked(core_len) else {
            return false;
        };
        has_exact_sequence(&self.resource, ending, &[StructuralPos::EC])
            && has_exact_fine_pos(&self.resource, stem, |actual| {
                positions
                    .iter()
                    .any(|pos| predicate_pos_matches(actual.as_str(), pos))
            })
    }

    #[must_use]
    pub fn supports_nominalized_auxiliary(&self, tail: &str, node_limit: usize) -> bool {
        self.supports_auxiliary_sequence_matching(
            tail,
            node_limit,
            |_| true,
            |positions| positions.last() == Some(&StructuralPos::ETN),
        )
    }

    #[must_use]
    pub fn has_nominalized_attached_auxiliary_path(&self, text: &str, node_limit: usize) -> bool {
        EdgeGraph::collect(&self.resource, text, node_limit).is_ok_and(|graph| {
            crate::structure::paths::predicate::has_attached_auxiliary_path_ending_in(
                text.len(),
                &graph,
                |pos| pos == StructuralPos::ETN,
            )
        })
    }

    #[must_use]
    pub fn has_complete_nominal_surface(&self, text: &str) -> bool {
        !text.is_empty() && complete_nominal_host(&self.resource, text)
    }

    /// Whether the final letter name follows a complete sequence of letter names.
    #[must_use]
    pub fn ends_in_letter_name(word: &str, suffix: &str) -> bool {
        super::selection::components::ends_in_letter_name(word, suffix)
    }

    #[must_use]
    pub fn has_exact_nominal_surface(&self, text: &str) -> bool {
        has_exact_fine_pos(&self.resource, text, DataFinePos::is_nominal)
    }

    #[must_use]
    pub fn has_exact_common_noun_surface(&self, text: &str) -> bool {
        has_exact_fine_pos(&self.resource, text, |pos| pos == DataFinePos::Nng)
    }

    #[must_use]
    pub fn has_exact_independent_nominal_surface(&self, text: &str) -> bool {
        has_exact_fine_pos(&self.resource, text, |pos| {
            matches!(
                pos,
                DataFinePos::Nng | DataFinePos::Nnp | DataFinePos::Np | DataFinePos::Nr
            )
        })
    }

    #[must_use]
    pub fn has_exact_dependent_noun_surface(&self, text: &str) -> bool {
        has_exact_sequence(&self.resource, text, &[StructuralPos::NNB])
    }

    #[must_use]
    pub fn has_polite_nominal_reply(&self, previous: &str, host: &str, pos: DataFinePos) -> bool {
        pos.is_nominal()
            && self.has_whole_determiner(previous)
            && !has_exact_fine_pos(&self.resource, previous, |pos| {
                matches!(pos, DataFinePos::Mag | DataFinePos::Maj)
            })
            && has_exact_fine_pos(&self.resource, host, |candidate| candidate == pos)
            && has_exact_sequence(&self.resource, "요", &[StructuralPos::JX])
    }

    #[must_use]
    pub fn has_adnominal_dependent_noun(&self, previous: &str, text: &str) -> bool {
        has_exact_sequence(&self.resource, text, &[StructuralPos::NNB])
            && (super::lexical::complete_predicate_adnominal_path(&self.resource, previous)
                || super::lexical::complete_derived_adnominal_path(&self.resource, previous))
    }

    #[must_use]
    pub fn has_dependent_noun_particle_contraction(
        &self,
        previous: &str,
        text: &str,
        object: bool,
        node_limit: usize,
    ) -> bool {
        self.has_dependent_noun_particle_contraction_surface(text, object)
            && self
                .check_dependent_noun_particle_contraction_context(previous, node_limit)
                .unwrap_or(false)
    }

    #[doc(hidden)]
    #[must_use]
    pub fn has_dependent_noun_particle_contraction_surface(
        &self,
        text: &str,
        object: bool,
    ) -> bool {
        let particle = if object {
            StructuralPos::JKO
        } else {
            StructuralPos::JX
        };
        has_exact_sequence(&self.resource, text, &[StructuralPos::NNB, particle])
    }

    #[doc(hidden)]
    pub fn check_dependent_noun_particle_contraction_context(
        &self,
        previous: &str,
        node_limit: usize,
    ) -> Result<bool, ConstraintUnavailable> {
        if super::lexical::complete_predicate_adnominal_path(&self.resource, previous)
            || super::lexical::complete_derived_adnominal_path(&self.resource, previous)
        {
            return Ok(true);
        }
        let graph = EdgeGraph::collect(&self.resource, previous, node_limit)?;
        Ok(
            crate::structure::paths::predicate::has_attached_auxiliary_path_ending_in(
                previous.len(),
                &graph,
                |pos| pos == StructuralPos::ETM,
            ),
        )
    }

    #[must_use]
    pub fn has_composed_noun_tail(&self, text: &str) -> bool {
        !text.is_empty()
            && !self.has_exact_nominal_surface(text)
            && complete_suffix(&self.resource, text, |pos| {
                matches!(
                    pos,
                    StructuralPos::NNG
                        | StructuralPos::NNP
                        | StructuralPos::NNB
                        | StructuralPos::NNBC
                )
            })
    }

    #[must_use]
    pub fn has_compound_noun_surface(&self, text: &str) -> bool {
        if text.chars().take(4).count() < 4 {
            return false;
        }
        let mut reachable = vec![false; text.len() + 1];
        reachable[0] = true;
        for (start, _) in text.char_indices() {
            if !reachable[start] {
                continue;
            }
            self.resource.common_prefix_positions(
                &text.as_bytes()[start..],
                |length, positions| {
                    let end = start + length;
                    if length == text.len()
                        || !matches!(positions, [StructuralPos::NNG | StructuralPos::NNP])
                    {
                        return;
                    }
                    if let Some(noun) = text.get(start..end)
                        && noun.chars().nth(1).is_some()
                        && !self.has_exact_action_predicate_surface(noun)
                    {
                        reachable[end] = true;
                    }
                },
            );
        }
        reachable[text.len()]
    }

    #[must_use]
    pub fn has_final_copula_after_nominal(&self, text: &str) -> bool {
        self.has_final_copula_after(text, |host| self.has_complete_nominal_surface(host))
    }

    fn has_final_copula_after(&self, text: &str, accepts_host: impl Fn(&str) -> bool) -> bool {
        text.char_indices().skip(1).any(|(split, initial)| {
            (initial == '이' || crate::drop_final(initial) == Some('이'))
                && (&text[split..] == "이다"
                    || self.has_exact_predicate_ending_path_matching(
                        &text[split..],
                        |pos| pos == StructuralPos::VCP,
                        |ending| ending == StructuralPos::EF,
                    ))
                && accepts_host(&text[..split])
        })
    }

    #[must_use]
    pub fn has_nominal_oblique(&self, text: &str) -> bool {
        text.char_indices().skip(1).any(|(split, _)| {
            has_exact_sequence(&self.resource, &text[split..], &[StructuralPos::JKB])
                && self.has_complete_nominal_surface(&text[..split])
        })
    }

    #[must_use]
    pub fn has_derived_ha_past(&self, host: &str, ending: &str) -> bool {
        let Some(noun) = host.strip_suffix('하') else {
            return false;
        };
        let Some(tail) = ending.strip_prefix('였').filter(|tail| !tail.is_empty()) else {
            return false;
        };
        !self.has_exact_nominal_surface(host)
            && self.has_complete_nominal_surface(noun)
            && has_exact_sequence(&self.resource, "하", &[StructuralPos::XSV])
            && has_exact_sequence(&self.resource, "였", &[StructuralPos::EP])
            && complete_suffix(&self.resource, tail, StructuralPos::is_ending)
    }

    #[must_use]
    pub fn has_nominal_genitive_surface(&self, text: &str) -> bool {
        text.strip_suffix('의').is_some_and(|host| {
            !self.has_exact_nominal_surface(text) && self.has_complete_nominal_surface(host)
        })
    }

    #[must_use]
    pub fn has_pronominal_genitive_surface(&self, text: &str) -> bool {
        has_exact_sequence(
            &self.resource,
            text,
            &[StructuralPos::NP, StructuralPos::JKG],
        )
    }

    #[must_use]
    pub fn has_joined_nominal_modifier(&self, modifier: &str, head: &str, whole: &str) -> bool {
        (self.has_nominal_genitive_surface(modifier)
            || super::lexical::complete_predicate_adnominal_path(&self.resource, modifier)
            || super::lexical::complete_derived_adnominal_path(&self.resource, modifier))
            && self.has_independent_nominal_head(head)
            && !self.has_exact_nominal_surface(whole)
            && !self.has_whole_modifier(whole)
    }

    #[must_use]
    pub fn has_derived_predicate_adnominal_surface(&self, text: &str) -> bool {
        super::lexical::complete_derived_adnominal_path(&self.resource, text)
    }

    #[must_use]
    pub fn has_nominal_with_optional_particles(&self, text: &str) -> bool {
        self.has_complete_nominal_surface(text)
            || complete_nominal_particle_host(&self.resource, text).is_some()
    }

    #[must_use]
    pub fn has_attested_nominal_with_verified_particles(&self, text: &str) -> bool {
        self.has_exact_nominal_surface(text)
            || text.char_indices().skip(1).any(|(split, _)| {
                let (host, particles) = text.split_at(split);
                self.has_exact_nominal_surface(host)
                    && has_grammatical_particle_chain(host, particles)
            })
    }

    #[must_use]
    pub fn has_exact_noun_with_optional_particles(&self, text: &str) -> bool {
        let mut matched = false;
        self.resource
            .common_prefix_positions(text.as_bytes(), |len, positions| {
                if matches!(
                    positions,
                    [StructuralPos::NNG | StructuralPos::NNP | StructuralPos::NNBC]
                ) && (len == text.len()
                    || complete_suffix(&self.resource, &text[len..], StructuralPos::is_particle))
                {
                    matched = true;
                }
            });
        matched
    }

    #[must_use]
    pub fn has_explicit_copula_after_nominal(&self, text: &str) -> bool {
        text.char_indices().skip(1).any(|(split, initial)| {
            crate::drop_final(initial).unwrap_or(initial) == '이'
                && text[..split]
                    .chars()
                    .next_back()
                    .is_some_and(|last| verify_copula_surface_after_nominal(last, &text[split..]))
                && self.has_complete_nominal_surface(&text[..split])
        })
    }

    #[must_use]
    pub fn has_reduced_copula_after_nominal(&self, text: &str) -> bool {
        !self.has_exact_nominal_surface(text)
            && !self.has_independent_final_predicate(text)
            && text.char_indices().skip(1).any(|(split, _)| {
                let (host, ending) = text.split_at(split);
                host.chars().next_back().is_some_and(|last| {
                    if ending == "다" {
                        crate::decompose_syllable(last)
                            .is_some_and(|syllable| syllable.jongseong == 0)
                    } else {
                        crate::is_omitted_copula_ending(ending)
                            && verify_copula_surface_after_nominal(last, ending)
                    }
                }) && self.has_exact_nominal_surface(host)
            })
    }

    #[must_use]
    pub fn has_scope_nominal_host(&self, text: &str) -> bool {
        if self.has_exact_nominal_surface(text) {
            return true;
        }
        self.has_complete_nominal_surface(text)
            && !self.has_whole_modifier(text)
            && !self.has_derived_predicate_connective_surface(
                text,
                PredicatePosSet::one(PredicatePos::Verb)
                    | PredicatePosSet::one(PredicatePos::Adjective),
            )
            && !complete_ha_predicate_path(&self.resource, text)
            && !self.has_scope_competing_connective(text)
            && !self.has_object_marked_nominal(text)
            && !self.has_subject_marked_nominal(text)
            && !text.strip_suffix(['은', '는']).is_some_and(|host| {
                self.has_complete_nominal_surface(host)
                    && host.chars().next_back().is_some_and(|last| {
                        crate::drop_final(last).is_some() == text.ends_with('은')
                    })
            })
            && (self.has_unambiguous_proper_name_surface(text) || !self.has_nominal_oblique(text))
    }

    #[must_use]
    pub fn has_scope_dependent_noun(&self, text: &str) -> bool {
        SCOPE_DEPENDENT_NOUNS.contains(&text)
            && has_exact_sequence(&self.resource, text, &[StructuralPos::NNB])
    }

    pub fn has_scope_competing_connective(&self, text: &str) -> bool {
        text.char_indices().any(|(start, _)| {
                let mut complete = false;
                self.resource.common_prefix_positions(&text.as_bytes()[start..], |length, positions| {
                    if start + length != text.len() {
                        return;
                    }
                    complete |= if start == 0 {
                        matches!(positions, [predicate, middle @ .., StructuralPos::EC]
                            if predicate.is_predicate_tag() && middle.iter().all(|pos| pos.is_ending()))
                    } else {
                        matches!(positions, [middle @ .., StructuralPos::EC] if middle.iter().all(|pos| pos.is_ending()))
                            && exact_analysis_starts_with_pos(&self.resource, &text[..start], StructuralPos::is_predicate_tag)
                            || matches!(positions, [StructuralPos::VCP, middle @ .., StructuralPos::EC]
                                if middle.iter().all(|pos| pos.is_ending()))
                                && self.has_nominal_with_optional_particles(&text[..start])
                    };
                });
                complete
        })
    }

    #[must_use]
    pub fn has_competing_nominal_after_connective(
        &self,
        text: &str,
        connective_end: usize,
    ) -> bool {
        text.char_indices().any(|(split, _)| {
            split > connective_end
                && self.has_exact_nominal_surface(&text[..split])
                && self.has_nominal_with_optional_particles(&text[split..])
        }) || self.has_exact_nominal_surface(text)
    }

    #[must_use]
    pub fn has_independent_nominal_head(&self, text: &str) -> bool {
        if self.has_complete_nominal_surface(text) {
            return !has_exact_sequence(&self.resource, text, &[StructuralPos::NNB]);
        }
        complete_nominal_particle_host(&self.resource, text).is_some_and(|span| {
            !has_exact_sequence(&self.resource, &text[span], &[StructuralPos::NNB])
        })
    }

    #[must_use]
    pub fn has_inflected_counted_unit(&self, previous: &str, text: &str) -> bool {
        text.strip_suffix("째")
            .is_some_and(|unit| self.has_counted_unit_frame(previous, unit))
            || complete_nominal_particle_host(&self.resource, text)
                .is_some_and(|host| self.has_counted_unit_frame(previous, &text[host]))
            || self.has_counted_unit_frame(previous, text)
    }

    #[must_use]
    pub fn has_standalone_counted_unit(&self, count: &str, unit: &str) -> bool {
        self.is_counter_quantity(count) && self.has_exact_counter(unit)
    }

    #[must_use]
    pub fn has_counted_unit_with_copula(&self, count: &str, text: &str) -> bool {
        self.is_counter_quantity(count)
            && text.char_indices().skip(1).any(|(split, _)| {
                let (unit, ending) = text.split_at(split);
                self.has_exact_counter(unit)
                    && unit
                        .chars()
                        .next_back()
                        .is_some_and(|last| verify_copula_surface_after_nominal(last, ending))
            })
    }

    fn is_counter_quantity(&self, count: &str) -> bool {
        UNSPECIFIED_COUNTER_QUANTITIES.contains(&count)
            || INDEFINITE_COUNTER_QUANTITIES.contains(&count)
            || self.has_measure_count(count)
            || count
                .strip_suffix(APPROXIMATE_CARDINAL_SUFFIX)
                .is_some_and(|cardinal| {
                    (!cardinal.is_empty() && cardinal.bytes().all(|byte| byte.is_ascii_digit()))
                        || Self::is_mixed_cardinal(cardinal)
                        || has_exact_fine_pos(&self.resource, cardinal, |pos| {
                            pos == DataFinePos::Nr
                        })
                })
    }

    #[must_use]
    pub fn starts_with_quantity_approximation_suffix(text: &str) -> bool {
        quantity_approximation_prefix(text).is_some()
    }

    #[must_use]
    pub fn is_quantity_approximation_suffix(text: &str) -> bool {
        QUANTITY_APPROXIMATION_SUFFIXES.contains(&text)
    }

    #[must_use]
    pub fn has_complete_quantity_approximation(tail: &str) -> bool {
        quantity_approximation_prefix(tail).is_some_and(|suffix| {
            let particles = &tail[suffix.len()..];
            particles.is_empty() || has_grammatical_particle_chain(suffix, particles)
        })
    }

    #[must_use]
    pub fn has_counted_unit_approximation(&self, unit: &str, tail: &str, count: &str) -> bool {
        self.is_counted_approximation_unit(unit, count)
            && Self::has_complete_quantity_approximation(tail)
    }

    #[must_use]
    pub fn has_counted_quantity_approximation(
        &self,
        host: &str,
        tail: &str,
        previous: Option<&str>,
    ) -> bool {
        Self::has_complete_quantity_approximation(tail)
            && ((!host.is_empty() && host.bytes().all(|byte| byte.is_ascii_digit()))
                || Self::is_mixed_cardinal(host)
                || has_exact_fine_pos(&self.resource, host, |pos| pos == DataFinePos::Nr)
                || previous.is_some_and(|count| self.is_counted_approximation_unit(host, count))
                || host.char_indices().skip(1).any(|(split, _)| {
                    self.is_counted_approximation_unit(&host[split..], &host[..split])
                }))
    }

    fn is_counted_approximation_unit(&self, unit: &str, count: &str) -> bool {
        self.has_exact_counter(unit)
            && (self.is_counter_quantity(count) || Self::is_mixed_cardinal(count))
    }

    #[must_use]
    pub fn currency_counter_suffix(&self, text: &str) -> Option<&'static str> {
        // 파운드 also counts weight, so it can take part in a currency conversion
        // without being excluded from object counters.
        PRICE_COUNTER_UNITS
            .iter()
            .copied()
            .chain(["파운드"])
            .find(|&unit| text.ends_with(unit) && self.has_exact_counter(unit))
    }

    #[must_use]
    pub fn has_exact_counter(&self, unit: &str) -> bool {
        has_exact_sequence(&self.resource, unit, &[StructuralPos::NNBC])
    }

    #[must_use]
    pub fn has_counted_unit_frame(&self, previous: &str, unit: &str) -> bool {
        exact_analysis_starts_with_pos(&self.resource, unit, |pos| pos == StructuralPos::NNBC)
            && ((!previous.is_empty() && previous.bytes().all(|byte| byte.is_ascii_digit()))
                || has_exact_fine_pos(&self.resource, previous, |pos| pos == DataFinePos::Nr)
                || Self::is_mixed_cardinal(previous)
                || (has_exact_fine_pos(&self.resource, previous, |pos| pos == DataFinePos::Mm)
                    && !(has_exact_fine_pos(&self.resource, unit, |pos| pos == DataFinePos::Vx)
                        && self.has_exact_predicate_connective_path(
                            previous,
                            PredicatePosSet::one(PredicatePos::Verb),
                        ))))
    }

    #[must_use]
    pub fn is_mixed_cardinal(text: &str) -> bool {
        Self::mixed_cardinal_end(text, |offset| offset == text.len()).is_some()
    }

    /// 혼합 수량과 단위 명사의 경계. 조·해처럼 자릿값과 겹치는 단위도 확인한다.
    #[must_use]
    pub fn mixed_cardinal_unit_start(&self, text: &str) -> Option<usize> {
        Self::mixed_cardinal_end(text, |offset| {
            offset < text.len() && self.has_exact_counter(&text[offset..])
        })
    }

    fn mixed_cardinal_end(text: &str, accepts: impl Fn(usize) -> bool) -> Option<usize> {
        let mut small_rank = 4;
        let mut large_rank = 6;
        let mut digit_run = false;
        let mut has_digits = false;
        let mut has_rank = false;
        for (offset, character) in text.char_indices() {
            if character.is_ascii_digit() {
                digit_run = true;
                has_digits = true;
                continue;
            }
            if has_rank && accepts(offset) {
                return Some(offset);
            }
            let (rank, large) = match character {
                '십' => (1, false),
                '백' => (2, false),
                '천' => (3, false),
                '만' => (1, true),
                '억' => (2, true),
                '조' => (3, true),
                '경' => (4, true),
                '해' => (5, true),
                _ => return None,
            };
            if !digit_run && (!large || small_rank == 4) {
                return None;
            }
            let ceiling = if large {
                &mut large_rank
            } else {
                &mut small_rank
            };
            if rank >= *ceiling {
                return None;
            }
            *ceiling = rank;
            if large {
                small_rank = 4;
            }
            digit_run = false;
            has_rank = true;
        }
        (has_digits && has_rank && accepts(text.len())).then_some(text.len())
    }

    #[must_use]
    pub fn has_time_approximation(&self, unit: &str, count: &str, tail: &str) -> bool {
        let Some(rest) = tail.strip_prefix('경') else {
            return false;
        };
        // 한국어기초사전 72353. 시각과 날짜 단위에는 기간과 달리 시와 월도 쓰인다.
        (DURATION_UNITS.contains(&unit) || matches!(unit, "시" | "월"))
            && !count.is_empty()
            && count.bytes().all(|b| b.is_ascii_digit())
            && self.has_exact_numeric_unit(unit)
            && self.has_source_nominal_suffix("경")
            && (rest.is_empty()
                || has_grammatical_particle_chain("경", rest)
                || verify_copula_surface_after_nominal('경', rest))
    }

    #[must_use]
    pub fn has_duration_suffix_host(
        &self,
        unit: &str,
        count: Option<&str>,
        attached: bool,
    ) -> bool {
        (!attached && DURATION_NOUNS.contains(&unit))
            || (DURATION_UNITS.contains(&unit)
                && count.is_some_and(|count| {
                    self.has_measure_count(count)
                        || Self::is_mixed_cardinal(count)
                        || self.has_standalone_counted_unit(count, unit)
                }))
    }

    fn has_measure_count(&self, text: &str) -> bool {
        Self::is_native_count(text)
            || (!text.is_empty()
                && has_exact_fine_pos(&self.resource, text, |pos| pos == DataFinePos::Nr))
    }

    pub(super) fn is_possible_count(text: &str) -> bool {
        Self::is_native_count(text)
            || UNSPECIFIED_COUNTER_QUANTITIES.contains(&text)
            || INDEFINITE_COUNTER_QUANTITIES.contains(&text)
    }

    fn is_native_count(text: &str) -> bool {
        // A native counting modifier can combine a tens word with a shortened ones form.
        const NATIVE_TENS: &[&str] = &[
            "열", "스물", "서른", "마흔", "쉰", "예순", "일흔", "여든", "아흔",
        ];
        const NATIVE_ONES: &[&str] = &[
            "한", "두", "세", "석", "서", "네", "넉", "너", "다섯", "여섯", "일곱", "여덟", "아홉",
        ];
        !text.is_empty()
            && (text.bytes().all(|byte| byte.is_ascii_digit())
                || text == "몇"
                || text == "스무"
                || NATIVE_ONES.contains(&text)
                || NATIVE_TENS.iter().any(|tens| {
                    text.strip_prefix(tens)
                        .is_some_and(|ones| ones.is_empty() || NATIVE_ONES.contains(&ones))
                }))
    }

    #[must_use]
    pub fn has_attached_unspecified_count(&self, count: &str, token: &str) -> bool {
        if !UNSPECIFIED_COUNTER_QUANTITIES.contains(&count) {
            return false;
        }
        let Some(following) = token.strip_prefix(count) else {
            return false;
        };
        let mut matched = false;
        self.resource
            .common_prefix_positions(following.as_bytes(), |len, positions| {
                matched |= positions == [StructuralPos::NNBC]
                    && complete_suffix(
                        &self.resource,
                        &following[len..],
                        StructuralPos::is_particle,
                    );
            });
        if !matched || self.has_exact_adverb_surface(token) {
            return false;
        }
        let mut competing_nominal = false;
        self.resource
            .common_prefix_positions(token.as_bytes(), |len, positions| {
                competing_nominal |= len > count.len()
                    && matches!(positions, [pos, particles @ ..] if pos.is_nominal()
                        && particles.iter().all(|pos| pos.is_particle()))
                    && complete_suffix(&self.resource, &token[len..], StructuralPos::is_particle);
            });
        !competing_nominal
    }

    #[must_use]
    pub fn has_copula_conditional_adverbial_host(&self, text: &str) -> bool {
        has_exact_fine_pos(&self.resource, text, |pos| pos == DataFinePos::Mag)
            || complete_nominal_particle_host_with(&self.resource, text, |host, particle| {
                complete_suffix(&self.resource, particle, |pos| {
                    matches!(pos, StructuralPos::JKB | StructuralPos::JX)
                }) && super::lexical::PARTICLE_VERIFIER
                    .verify_exact(host, particle)
                    .is_some_and(|matched| {
                        !matched.rule_path.iter().any(|rule| {
                            matches!(
                                rule.as_str(),
                                "particle.subject"
                                    | "particle.subject.honorific"
                                    | "particle.object"
                                    | "particle.genitive"
                            )
                        })
                    })
            })
            .is_some()
    }

    #[must_use]
    pub fn has_adjective_adnominal_surface(&self, text: &str) -> bool {
        super::lexical::adjective_adnominal_path(&self.resource, text)
    }

    #[must_use]
    pub fn has_attached_adjective_adnominal(&self, text: &str, split: usize) -> bool {
        let Some((left, right)) = text.split_at_checked(split) else {
            return false;
        };
        !left.is_empty()
            && self.has_adjective_adnominal_surface(right)
            && super::lexical::complete_modifier_prefix(&self.resource, left)
    }

    #[must_use]
    pub fn has_predicate_adnominal_analysis(&self, text: &str) -> bool {
        super::lexical::complete_predicate_adnominal_path(&self.resource, text)
            || super::lexical::complete_derived_adnominal_path(&self.resource, text)
    }

    #[must_use]
    pub fn has_verb_adnominal_analysis(&self, text: &str) -> bool {
        self.has_verb_ending_analysis(text, StructuralPos::ETM)
    }

    /// 표준국어대사전 407005·264585·260707의 관형사형 어미가 명사를 요구하는지 확인한다.
    #[must_use]
    pub fn requires_adnominal_head(&self, text: &str) -> bool {
        let Some(stem) = text
            .strip_suffix(['는', '은', '을'])
            .filter(|s| !s.is_empty())
        else {
            return false;
        };
        if self.has_nominal_with_optional_particles(text)
            || !self.ends_in_predicate_adnominal(text)
            || !has_exact_sequence(&self.resource, &text[stem.len()..], &[StructuralPos::ETM])
        {
            return false;
        }
        let Ok(graph) = EdgeGraph::collect(&self.resource, text, crate::DEFAULT_LATTICE_NODE_LIMIT)
        else {
            return false;
        };
        let forward = forward_positions(text.len(), &graph);
        let mut predicate = false;
        for edge in graph.edges() {
            if !forward[edge.span.start] {
                continue;
            }
            // 단독 -는·-은·-을에 중복된 EC·EF 표지와 더 긴 별개 어미를 구분한다.
            if edge.span.end == text.len()
                && edge.span.start < stem.len()
                && (edge.span.start > 0
                    || edge.positions.first().is_some_and(|p| p.is_predicate_tag()))
                && matches!(
                    edge.positions.last().copied(),
                    Some(StructuralPos::EC | StructuralPos::EF)
                )
            {
                return false;
            }
            if edge.span.start == 0
                && edge.span.end <= stem.len()
                && let [first, rest @ ..] = edge.positions
                && first.is_predicate_tag()
                && rest.iter().all(|pos| *pos == StructuralPos::EP)
                && (edge.span.end == stem.len()
                    || complete_suffix(&self.resource, &stem[edge.span.end..], |pos| {
                        pos == StructuralPos::EP
                    }))
            {
                predicate = true;
            }
        }
        predicate
    }

    /// Checks a separate `-을` after a predicate stem with no competing stem segmentation.
    #[must_use]
    #[inline(never)]
    pub fn has_required_separate_adnominal_ending(&self, text: &str, node_limit: usize) -> bool {
        let Some(stem) = text.strip_suffix('을').filter(|stem| !stem.is_empty()) else {
            return false;
        };
        self.has_predicate_adnominal_analysis(text)
            && self.visit_separate_predicate_stems(
                text,
                stem.len(),
                StructuralPos::ETM,
                node_limit,
                |_| true,
            )
    }

    /// Returns a single host class only when every available split agrees on that class.
    #[must_use]
    pub fn separate_negative_host_pos(
        &self,
        text: &str,
        particles: &crate::ParticleVerifier,
        node_limit: usize,
    ) -> Option<crate::CoarsePos> {
        let (at, host, valid) = if let Some((at, '진' | '질')) = text.char_indices().next_back() {
            // Prove the contraction and examine source alternatives on the original surface.
            (
                at,
                text,
                self.has_negative_connective_host_with_particles(text, particles),
            )
        } else {
            let (at, ending) = text.rmatch_indices(NEGATIVE_CONNECTIVE_ENDINGS).next()?;
            let (host, tail) = text.split_at(at + ending.len());
            if ending == "치" {
                if at == 0
                    || text[..at].contains(NEGATIVE_CONNECTIVE_ENDINGS)
                    || !crate::predicate::ha_aspirates_after(&text[..at])
                    || !accepts_negative_connective_particles(particles, host, tail)
                {
                    return None;
                }
                return self
                    .attested_contracted_negative_host_pos(&text[..at], host)
                    .filter(|_| !self.has_attested_nominal_with_verified_particles(text));
            }
            let valid = accepts_negative_connective_particles(particles, host, tail)
                && self.has_negative_connective_host(host)
                && (tail.is_empty() || !self.has_nominal_with_optional_particles(text));
            (at, host, valid)
        };
        if at == 0 || !valid || text[..at].contains('지') {
            return None;
        }
        let mut result = None;
        self.visit_separate_predicate_stems(host, at, StructuralPos::EC, node_limit, |pos| {
            let pos = match pos {
                StructuralPos::VV => crate::CoarsePos::Verb,
                StructuralPos::VA => crate::CoarsePos::Adjective,
                _ => return false,
            };
            let matches = result.is_none_or(|earlier| earlier == pos);
            result = Some(pos);
            matches
        })
        .then_some(result)
        .flatten()
    }

    fn attested_contracted_negative_host_pos(
        &self,
        base: &str,
        host: &str,
    ) -> Option<crate::CoarsePos> {
        let mut result = None;
        let mut unresolved = false;
        self.resource.exact_positions(host.as_bytes(), |positions| {
            let pos = match positions {
                [StructuralPos::VV, StructuralPos::EC] => crate::CoarsePos::Verb,
                [StructuralPos::VA, StructuralPos::EC] => crate::CoarsePos::Adjective,
                _ => {
                    unresolved = true;
                    return;
                }
            };
            unresolved |= result.is_some_and(|earlier| earlier != pos);
            result = Some(pos);
        });
        if unresolved {
            return None;
        }
        let result = result?;
        // An EC tag alone does not identify -지. Confirm the recoverable
        // -하- stem, including the dictionary's ㅎ spelling of aspirated stems.
        let stems = [format!("{base}하"), format!("{base}ㅎ")];
        let has_stem = |pos| {
            stems
                .iter()
                .any(|stem| has_exact_sequence(&self.resource, stem, &[pos]))
        };
        let canonical = match (has_stem(StructuralPos::VV), has_stem(StructuralPos::VA)) {
            (true, false) => crate::CoarsePos::Verb,
            (false, true) => crate::CoarsePos::Adjective,
            _ => return None,
        };
        (canonical == result).then_some(result)
    }

    fn visit_separate_predicate_stems(
        &self,
        text: &str,
        split: usize,
        connective: StructuralPos,
        node_limit: usize,
        mut visit: impl FnMut(StructuralPos) -> bool,
    ) -> bool {
        let Ok(graph) = EdgeGraph::collect(&self.resource, text, node_limit) else {
            return false;
        };
        let forward = forward_positions(text.len(), &graph);
        forward[split]
            && graph.edges().iter().all(|edge| {
                if !forward[edge.span.start] || edge.span.end < split {
                    return true;
                }
                match edge.positions {
                    [predicate, prefinals @ .., ending]
                        if edge.span.start == 0
                            && edge.span.end == text.len()
                            && *ending == connective =>
                    {
                        predicate.is_predicate_tag()
                            && prefinals.iter().all(|pos| *pos == StructuralPos::EP)
                            && visit(*predicate)
                    }
                    [predicate, prefinals @ ..]
                        if edge.span.start == 0 && edge.span.end == split =>
                    {
                        predicate.is_predicate_tag()
                            && prefinals.iter().all(|pos| *pos == StructuralPos::EP)
                            && visit(*predicate)
                    }
                    _ => edge.span.start == split,
                }
            })
    }

    /// Observes a whole-token adverb and checks for paths that can end its scope.
    #[must_use]
    pub fn is_adverb_without_nominal_or_clause_path(&self, text: &str) -> bool {
        self.has_exact_adverb_surface(text)
            && !self.has_exact_conjunctive_adverb(text)
            && !self.has_nominal_with_optional_particles(text)
            && !self.has_explicit_copula_after_nominal(text)
            && !self.has_predicate_adnominal_analysis(text)
            && self.final_predicate_paths(text) == (false, false)
            && !super::lexical::complete_connective_path(&self.resource, text)
    }

    /// 관형형을 받는 보조 용언과 명사에서 파생된 서술어는 수식 경계를 열어 둔다.
    #[must_use]
    pub fn closes_clause_after_modifier(&self, text: &str) -> bool {
        self.has_final_predicate_without_nominal_head(text)
            && !self.has_adnominal_auxiliary_tail(text, false, true)
            && !exact_analysis_starts_with_pos(&self.resource, text, |pos| {
                pos == StructuralPos::NNB
            })
            && !text.char_indices().skip(1).any(|(split, _)| {
                let (host, ending) = text.split_at(split);
                if has_exact_sequence(&self.resource, host, &[StructuralPos::NNB])
                    && (self.has_exact_ending_surface(ending)
                        // 표준국어대사전 393238·390852의 거(것)는 관형절 뒤
                        // 지정사 축약형이다. 단위·열거 의존 명사에는 이 분절을 적용하지 않는다.
                        || host == "거" && complete_inflected_ending(&self.resource, text, split, &[], |pos| {
                            pos == StructuralPos::EF
                        }))
                {
                    return true;
                }
                host.chars()
                    .next_back()
                    .is_some_and(|last| verify_copula_surface_after_nominal(last, ending))
                    && self.has_complete_nominal_surface(host)
            })
            && predicate_inflected_path(
                &self.resource,
                text,
                |pos| matches!(pos, StructuralPos::VV | StructuralPos::VA),
                |pos| pos == StructuralPos::EF,
            )
            && !derived_inflected_path(
                &self.resource,
                text,
                |_| true,
                |pos| pos == StructuralPos::EF,
            )
    }

    /// Verifies a finite predicate and preserves alternative nominal hosts and copula splits.
    #[must_use]
    #[inline(never)]
    pub fn has_final_predicate_without_nominal_head(&self, text: &str) -> bool {
        let (final_predicate, final_auxiliary) = self.final_predicate_paths(text);
        (final_predicate || final_auxiliary)
            && !self.has_nominal_with_optional_particles(text)
            && !self.has_explicit_copula_after_nominal(text)
            && !text.char_indices().skip(1).any(|(split, _)| {
                let (host, ending) = text.split_at(split);
                host.chars().next_back().is_some_and(|last| {
                    crate::decompose_syllable(last).is_some_and(|syllable| {
                        syllable.jongseong == 0
                            && (ending == "다" || crate::is_omitted_copula_ending(ending))
                    })
                }) && self.has_complete_nominal_surface(host)
            })
    }

    #[must_use]
    pub fn has_verb_nominalized_subject(&self, text: &str) -> bool {
        let has_nominalization = |host: &str| {
            host.ends_with(|last| {
                last == '기'
                    || crate::decompose_syllable(last)
                        .is_some_and(|syllable| syllable.jongseong == crate::hangul::JONG_MIEUM)
            }) && self.has_verb_ending_analysis(host, StructuralPos::ETN)
        };
        has_nominalization(text)
            || text.char_indices().skip(1).any(|(split, _)| {
                let (host, tail) = text.split_at(split);
                has_nominalization(host)
                    && complete_suffix(&self.resource, tail, |pos| {
                        matches!(pos, StructuralPos::JKS | StructuralPos::JX)
                    })
            })
    }

    fn has_verb_ending_analysis(&self, text: &str, ending: StructuralPos) -> bool {
        let accepts_ending = |pos| pos == ending;
        predicate_inflected_path(
            &self.resource,
            text,
            |pos| pos == StructuralPos::VV,
            accepts_ending,
        ) || derived_inflected_path(
            &self.resource,
            text,
            |pos| pos == StructuralPos::XSV,
            accepts_ending,
        )
    }

    /// A complete modifier must end at the adnominal marker, including fused ㄴ/ㄹ.
    #[must_use]
    pub fn ends_in_predicate_adnominal(&self, text: &str) -> bool {
        super::has_adnominal_final(text) && self.has_predicate_adnominal_surface(text)
    }

    #[must_use]
    pub fn has_predicate_adnominal_surface(&self, text: &str) -> bool {
        let mut matched = false;
        let mut modifier = false;
        self.resource
            .common_prefix_positions(text.as_bytes(), |length, positions| {
                let Some((first, endings)) = positions.split_first() else {
                    return;
                };
                if length == text.len() {
                    modifier |= matches!(
                        *first,
                        StructuralPos::MM | StructuralPos::MAG | StructuralPos::MAJ
                    );
                }
                matched |= first.is_predicate()
                    && complete_inflected_ending(&self.resource, text, length, endings, |last| {
                        last == StructuralPos::ETM
                    });
            });
        matched && !modifier
    }

    #[must_use]
    pub fn has_interrogative_ji_ending(&self, text: &str) -> bool {
        let Some(host) = text.strip_suffix('지') else {
            return false;
        };
        let rieul = host
            .chars()
            .next_back()
            .is_some_and(crate::hangul::has_rieul_final);
        if rieul || host.ends_with(['는', '던']) {
            return super::lexical::complete_interrogative_ji_path(&self.resource, text)
                || ((rieul || host.ends_with('는')) && self.has_predicate_adnominal_surface(host));
        }
        host.chars()
            .next_back()
            .and_then(crate::hangul::decompose_syllable)
            .is_some_and(|syllable| syllable.jongseong == crate::hangul::JONG_NIEUN)
            && self.has_adjective_adnominal_surface(host)
            && !super::lexical::complete_past_verbal_adnominal_path(&self.resource, host)
    }

    #[must_use]
    pub fn has_nga_interrogative(&self, text: &str) -> bool {
        let Some(prefix) = text.strip_suffix('가').filter(|prefix| {
            prefix
                .chars()
                .next_back()
                .and_then(decompose_syllable)
                .is_some_and(|syllable| syllable.jongseong == crate::hangul::JONG_NIEUN)
        }) else {
            return false;
        };
        let adnominal = |pos| pos == StructuralPos::ETM;
        (prefix.ends_with('는') && self.has_predicate_adnominal_analysis(prefix))
            || predicate_inflected_path(
                &self.resource,
                prefix,
                |pos| {
                    matches!(
                        pos,
                        StructuralPos::VA | StructuralPos::VCP | StructuralPos::VCN
                    )
                },
                adnominal,
            )
            || derived_inflected_path(
                &self.resource,
                prefix,
                |pos| pos == StructuralPos::XSA,
                adnominal,
            )
            || predicate_inflected_path(
                &self.resource,
                text,
                StructuralPos::is_predicate_tag,
                |pos| pos == StructuralPos::EF,
            )
            || derived_inflected_path(
                &self.resource,
                text,
                |_| true,
                |pos| pos == StructuralPos::EF,
            )
    }

    #[must_use]
    pub fn has_sipda_inflection(text: &str) -> bool {
        text.starts_with('싶')
            && go_auxiliary_inflections(text).any(|form| {
                form.pos == PredicatePos::AuxiliaryAdjective
                    && matches_predicate_branch_with_ending(text, form, |rule| rule.is_some())
            })
    }

    #[must_use]
    pub fn has_exact_proper_name_surface(&self, text: &str) -> bool {
        has_exact_fine_pos(&self.resource, text, |pos| pos == DataFinePos::Nnp)
    }

    #[must_use]
    pub fn has_exact_pronoun_surface(&self, text: &str) -> bool {
        has_exact_sequence(&self.resource, text, &[StructuralPos::NP])
    }

    #[must_use]
    pub fn has_surname_title(&self, surname: &str, title: &str) -> bool {
        title == "씨"
            && has_exact_sequence(&self.resource, title, &[StructuralPos::NNB])
            && self.has_exact_proper_name_surface(surname)
    }

    #[must_use]
    pub fn has_topic_marked_nominal(&self, text: &str) -> bool {
        text.strip_suffix(['은', '는']).is_some_and(|host| {
            host.chars()
                .next_back()
                .is_some_and(|last| crate::hangul::has_final(last) == text.ends_with('은'))
                && self.has_complete_nominal_surface(host)
                && has_exact_sequence(&self.resource, &text[host.len()..], &[StructuralPos::JX])
        }) || self.has_pronoun_topic_contraction(text)
    }

    #[must_use]
    pub fn has_nominal_focus_particle_tail(&self, tail: &str) -> bool {
        !tail.is_empty() && complete_suffix(&self.resource, tail, |pos| pos == StructuralPos::JX)
    }

    #[must_use]
    pub fn has_unambiguous_proper_name_surface(&self, text: &str) -> bool {
        self.has_exact_proper_name_surface(text)
            && !exact_analysis_starts_with_pos(&self.resource, text, |pos| {
                pos != StructuralPos::NNP
            })
    }

    #[must_use]
    pub fn has_exact_pronoun_case_surface(&self, text: &str) -> bool {
        let mut matched = false;
        self.resource.exact_positions(text.as_bytes(), |positions| {
            matched |= matches!(
                positions,
                [StructuralPos::NP, StructuralPos::JKS | StructuralPos::JKC]
            );
        });
        matched
    }

    #[must_use]
    pub fn has_exact_action_predicate_surface(&self, text: &str) -> bool {
        exact_analysis_starts_with_pos(&self.resource, text, |pos| {
            matches!(pos, StructuralPos::VV | StructuralPos::VX)
        })
    }

    /// Verifies the action stem in the volitional -ㅁ세/-음세 (KRDict 78483).
    #[must_use]
    pub fn has_volitional_verb_surface(&self, text: &str) -> bool {
        use crate::hangul::{
            JONG_MIEUM, JONG_NONE, JONG_RIEUL, JONG_RIEUL_MIEUM, decompose_syllable, replace_final,
        };
        let Some(host) = text.strip_suffix('세') else {
            return false;
        };
        if let Some(stem) = host.strip_suffix('음')
            && self.has_exact_action_predicate_surface(stem)
        {
            return true;
        }
        let Some((start, last)) = host.char_indices().next_back() else {
            return false;
        };
        let Some(syllable) = decompose_syllable(last) else {
            return false;
        };
        let final_sound = match syllable.jongseong {
            JONG_MIEUM => JONG_NONE,
            JONG_RIEUL_MIEUM => JONG_RIEUL,
            _ => return false,
        };
        replace_final(last, final_sound).is_some_and(|last| {
            self.has_exact_action_predicate_surface(&format!("{}{last}", &host[..start]))
        })
    }

    #[must_use]
    pub fn has_exact_adjective_surface(&self, text: &str) -> bool {
        exact_analysis_starts_with_pos(&self.resource, text, |pos| pos == StructuralPos::VA)
    }

    #[must_use]
    pub fn has_adjective_ge_adverbial(&self, text: &str) -> bool {
        let Some(stem) = text.strip_suffix('게') else {
            return false;
        };
        if self.has_exact_nominal_surface(text) {
            return false;
        }
        if self.has_exact_non_copula_predicate_surface(stem) {
            return self.has_exact_adjective_surface(stem);
        }
        let ending = |pos| matches!(pos, StructuralPos::EC | StructuralPos::EF);
        predicate_inflected_path(&self.resource, text, |pos| pos == StructuralPos::VA, ending)
            || derived_inflected_path(
                &self.resource,
                text,
                |pos| pos == StructuralPos::XSA,
                ending,
            )
    }

    #[must_use]
    pub fn has_exact_non_copula_predicate_surface(&self, text: &str) -> bool {
        exact_analysis_starts_with_pos(&self.resource, text, |pos| {
            pos.is_predicate() && pos != StructuralPos::VCP
        })
    }

    #[must_use]
    pub fn has_attached_auxiliary_final_predicate(&self, text: &str, node_limit: usize) -> bool {
        !self.has_exact_nominal_surface(text)
            && EdgeGraph::collect(&self.resource, text, node_limit).is_ok_and(|graph| {
                crate::structure::paths::predicate::has_attached_auxiliary_path_ending_in(
                    text.len(),
                    &graph,
                    |pos| pos == StructuralPos::EF,
                )
            })
    }

    #[must_use]
    pub fn has_final_adjective_by_ending(&self, text: &str) -> bool {
        text.char_indices().skip(1).any(|(split, _)| {
            let (stem, tail) = text.split_at(split);
            self.has_exact_adjective_surface(stem)
                && (has_exact_sequence(&self.resource, tail, &[StructuralPos::EF])
                    || tail.strip_prefix('습').is_some_and(|ending| {
                        stem.chars().next_back().is_some_and(|last| {
                            crate::hangul::has_final(last) && !crate::hangul::has_rieul_final(last)
                        }) && crate::verify_predicate_continuation(
                            crate::ContinuationState::BieupFinal,
                            PredicatePos::Adjective,
                            stem,
                            ending,
                        )
                        .is_some_and(|matched| {
                            matched.consumed_bytes == ending.len()
                                && matched.rule_path.last().is_some_and(|rule| {
                                    rule.as_str() == "ending.polite-declarative"
                                })
                        })
                    }))
        })
    }

    #[must_use]
    #[inline(never)]
    pub fn has_independent_final_predicate(&self, text: &str) -> bool {
        let (final_predicate, final_auxiliary) = self.final_predicate_paths(text);
        final_predicate && !final_auxiliary && !self.has_exact_nominal_surface(text)
    }

    #[inline(never)]
    pub(super) fn final_predicate_paths(&self, text: &str) -> (bool, bool) {
        let has_final_ending = |length: usize, endings: &[StructuralPos]| {
            complete_inflected_ending(&self.resource, text, length, endings, |pos| {
                pos == StructuralPos::EF
            })
        };
        let mut has_final_predicate = false;
        let mut has_final_auxiliary = false;
        self.resource
            .common_prefix_positions(text.as_bytes(), |length, positions| {
                let Some((&predicate, endings)) = positions.split_first() else {
                    return;
                };
                match predicate {
                    StructuralPos::VV | StructuralPos::VA => {
                        has_final_predicate |= has_final_ending(length, endings);
                    }
                    StructuralPos::VX => {
                        has_final_auxiliary |= has_final_ending(length, endings);
                    }
                    StructuralPos::NNG | StructuralPos::XR
                        if length < text.len() && endings.is_empty() =>
                    {
                        self.resource.common_prefix_positions(
                            &text.as_bytes()[length..],
                            |suffix_len, positions| {
                                if let Some((&suffix, endings)) = positions.split_first()
                                    && matches!(suffix, StructuralPos::XSV | StructuralPos::XSA)
                                    && has_final_ending(length + suffix_len, endings)
                                {
                                    has_final_predicate = true;
                                }
                            },
                        );
                    }
                    _ => {}
                }
            });
        (has_final_predicate, has_final_auxiliary)
    }
}

fn accepts_negative_connective_particles(
    verifier: &crate::ParticleVerifier,
    host: &str,
    tail: &str,
) -> bool {
    tail.is_empty()
        || verifier.verify_auxiliary_exact(host, tail).is_some()
        || verifier.verify_exact(host, tail).is_some_and(|matched| {
            matches!(matched.rule_path.as_slice(), [rule] if rule.as_str() == "particle.object")
        })
}

fn symbolic_numeric_unit_name(unit: &str) -> Option<&'static str> {
    if unit == "%" {
        return Some("퍼센트");
    }
    SI_UNIT_NAMES.iter().find_map(|&(symbol, name)| {
        unit.strip_suffix(symbol)
            .is_some_and(|prefix| SI_PREFIX_SYMBOLS.contains(&prefix))
            .then_some(name)
    })
}

fn quantity_approximation_prefix(tail: &str) -> Option<&'static str> {
    QUANTITY_APPROXIMATION_SUFFIXES
        .iter()
        .copied()
        .find(|&suffix| tail.starts_with(suffix))
}
