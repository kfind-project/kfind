use std::collections::HashSet;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::sync::Arc;

use kfind_data::{
    DataFinePos, ParticleHost, ParticleRuleRole, has_superseded_mecab_predicate_pos,
    is_mecab_inflected_predicate_alias,
};
use kfind_morph::{
    CoarsePos, FinePos, ParticleAllomorph, ParticleChainModel, ParticleTransition, PredicateEntry,
    PredicatePos, QueryMorphPattern, RuleId,
};

use crate::compile::ContinuationRuleGaps;
use crate::lexicons::predicate_shape_alternation;
use crate::{BoundaryPolicy, CompileOptions, ExpandMode, Lexicons, QueryAtom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisSource {
    BuiltinLexicon,
    EnrichedLexicon,
    FullPosLexicon,
    UserLexicon,
    ProductiveSuffix,
    Heuristic,
    Forced,
}

impl AnalysisSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BuiltinLexicon => "builtin-lexicon",
            Self::EnrichedLexicon => "enriched-lexicon",
            Self::FullPosLexicon => "full-pos-lexicon",
            Self::UserLexicon => "user-lexicon",
            Self::ProductiveSuffix => "productive-suffix",
            Self::Heuristic => "heuristic",
            Self::Forced => "forced",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NominalOverride {
    pub rule_id: RuleId,
    pub surface: Box<str>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NominalMorphology {
    pub overrides: Box<[NominalOverride]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleMorphology {
    pub variants: Box<[Box<str>]>,
    pub rule_id: Option<RuleId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Morphology {
    Predicate(PredicateEntry),
    Nominal(NominalMorphology),
    Particle(ParticleMorphology),
    Exact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    pub lemma: Box<str>,
    pub coarse_pos: CoarsePos,
    pub fine_pos: FinePos,
    pub morphology: Morphology,
    pub source: AnalysisSource,
}

impl Analysis {
    /// Extended evidence. Source offsets are absolute UTF-8 byte offsets.
    #[allow(clippy::too_many_arguments)]
    pub fn located_evidence(
        &self,
        path: &[RuleId],
        surface: &str,
        corrected: bool,
        links: &[kfind_data::evidence::Auxiliary],
        start: usize,
        discontinuous: bool,
        read: impl Fn(std::ops::Range<usize>) -> String,
    ) -> kfind_morph::LocatedEvidence {
        use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};
        let view = self.evidence(path, surface, corrected, links);
        let mut mappings = vec![];
        let mut normalize = |base: usize, raw: &str| {
            let normalized = raw.nfc().collect::<String>();
            if normalized != raw {
                let mut left = 0;
                for (i, ch) in normalized.char_indices() {
                    let width = ch.nfd().count();
                    let mut count = 0;
                    for c in raw[left..].chars() {
                        left += c.len_utf8();
                        count += c.nfd().count();
                        if count >= width {
                            break;
                        }
                    }
                    mappings.push((base + i + ch.len_utf8(), base + left));
                }
            }
            normalized
        };
        let normalized;
        let token = if is_nfc_quick(surface.chars()) == IsNormalized::Yes {
            surface
        } else {
            normalized = normalize(start, surface);
            &normalized
        };
        let mut out = kfind_morph::locate(view, path, token, start, discontinuous, |r| {
            normalize(r.start, &read(r))
        });
        if !mappings.is_empty() {
            let _: Result<(), std::convert::Infallible> = out.map_ranges(|r| {
                if !links.iter().any(|a| a.host == *r || a.auxiliary == *r) {
                    for offset in [&mut r.start, &mut r.end] {
                        if let Some((_, mapped)) = mappings.iter().find(|(from, _)| from == offset)
                        {
                            *offset = *mapped;
                        }
                    }
                }
                Ok(())
            });
        }
        out
    }
    /// Reads evidence from this query analysis and one matching origin.
    #[must_use]
    pub fn evidence(
        &self,
        path: &[RuleId],
        surface: &str,
        corrected: bool,
        links: &[kfind_data::evidence::Auxiliary],
    ) -> kfind_morph::MorphologyEvidence {
        let entry = match &self.morphology {
            Morphology::Predicate(entry) => Some(entry),
            _ => None,
        };
        use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};
        let normalized;
        let surface = if entry.is_some() && is_nfc_quick(surface.chars()) != IsNormalized::Yes {
            normalized = surface.nfc().collect::<String>();
            normalized.as_str()
        } else {
            surface
        };
        let mut view = kfind_morph::inflection_evidence(entry, path, surface, corrected);
        if !corrected
            && self.fine_pos == FinePos::Verb
            && let Some(ending) = &view.ending
        {
            view.auxiliaries.extend(
                links
                    .iter()
                    .filter(|link| {
                        link.host_lemma == self.lemma
                            && matches!(
                                (link.relation, ending.canonical.as_str()),
                                ("go", "-고")
                                    | ("negative", "-지")
                                    | ("vowel" | "result-state", "-아")
                            )
                    })
                    .cloned(),
            );
            if !view.auxiliaries.is_empty() {
                view.coverage.auxiliaries = "partial";
                view.coverage
                    .reasons
                    .retain(|r| *r != "no-auxiliary-observation");
                view.coverage.reasons.push("auxiliary-lemma-unresolved");
            }
        }
        view
    }

    pub(crate) fn structural_pattern_defaults(&self) -> Vec<QueryMorphPattern> {
        let lexical_form = match &self.morphology {
            Morphology::Predicate(predicate) => predicate
                .lemma
                .strip_suffix('다')
                .unwrap_or(&predicate.lemma),
            Morphology::Nominal(_) | Morphology::Particle(_) | Morphology::Exact => &self.lemma,
        };
        QueryMorphPattern::from_fine_pos(self.fine_pos, lexical_form)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalyzeError {
    InvalidForcedPredicateLemma { lemma: Box<str>, pos: CoarsePos },
}

impl Display for AnalyzeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidForcedPredicateLemma { lemma, pos } => write!(
                formatter,
                "forced {pos:?} query `{lemma}` must be a non-empty -다 lemma"
            ),
        }
    }
}

impl Error for AnalyzeError {}

pub trait QueryAnalyzer: Send + Sync {
    fn analyze(&self, atom: &QueryAtom) -> Result<Vec<Analysis>, AnalyzeError>;
}

#[derive(Debug, Clone)]
pub struct LexiconQueryAnalyzer {
    lexicons: Arc<Lexicons>,
    particle_rules: ParticleCompileRules,
}

impl LexiconQueryAnalyzer {
    #[must_use]
    pub fn new(lexicons: Arc<Lexicons>) -> Self {
        let particle_rules = ParticleCompileRules::new(&lexicons);
        Self {
            lexicons,
            particle_rules,
        }
    }

    #[must_use]
    pub fn lexicons(&self) -> &Arc<Lexicons> {
        &self.lexicons
    }

    pub fn load_full_pos(&mut self, input: &[u8]) -> Result<(), kfind_data::DataError> {
        Arc::make_mut(&mut self.lexicons).load_full_pos(input)
    }

    pub fn load_enriched_predicates(&mut self, input: &str) -> Result<(), kfind_data::DataError> {
        Arc::make_mut(&mut self.lexicons)
            .load_enriched_predicates("enriched predicate resource", input)
    }

    pub(crate) fn particle_rules(&self) -> &ParticleCompileRules {
        &self.particle_rules
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ParticleCompileRules {
    pub estimated_matcher_bytes: usize,
    pub known: Arc<HashSet<Box<str>>>,
    pub continuation_gaps: ContinuationRuleGaps,
    pub predicate: Arc<[RuleId]>,
    pub particle: Arc<[RuleId]>,
    pub allomorphs: Arc<[ParticleAllomorph]>,
    pub transitions: Arc<[ParticleTransition]>,
    pub auxiliary: Arc<[RuleId]>,
    pub adverb_initial: Arc<[RuleId]>,
    pub predicate_ending_initial: Arc<[RuleId]>,
}

impl ParticleCompileRules {
    fn new(lexicons: &Lexicons) -> Self {
        let known = lexicons
            .rules()
            .all_ids()
            .map(Box::<str>::from)
            .collect::<HashSet<_>>();
        let model = ParticleChainModel::default();
        let predicate = collect_allowed_rules(&known, |_| true);
        let particle = collect_allowed_rules(&known, |id| id.starts_with("particle."));
        let auxiliary =
            collect_particle_rules(lexicons, |rule| rule.role == ParticleRuleRole::Auxiliary);
        let adverb_initial = collect_particle_rules(lexicons, |rule| {
            rule.role == ParticleRuleRole::Auxiliary && rule.hosts.contains(&ParticleHost::Adverb)
        });
        let predicate_ending_initial = collect_particle_rules(lexicons, |rule| {
            rule.role == ParticleRuleRole::Auxiliary
                && rule.hosts.contains(&ParticleHost::PredicateEnding)
        });
        // 모든 질의가 같은 규칙과 이형태를 공유한다. 사전별로 한 번만 크기를 합산한다.
        let estimated_matcher_bytes = [
            &predicate,
            &particle,
            &auxiliary,
            &adverb_initial,
            &predicate_ending_initial,
        ]
        .into_iter()
        .flat_map(|rules| rules.iter())
        .map(|rule| rule.as_str().len())
        .sum::<usize>()
            + model
                .allomorphs
                .iter()
                .map(|form| std::mem::size_of::<ParticleAllomorph>() + form.surface.len())
                .sum::<usize>();
        Self {
            estimated_matcher_bytes,
            predicate,
            particle,
            continuation_gaps: ContinuationRuleGaps::from_known(&known),
            known: Arc::new(known),
            allomorphs: model.allomorphs,
            transitions: model.transitions,
            auxiliary,
            adverb_initial,
            predicate_ending_initial,
        }
    }
}

fn collect_allowed_rules(
    known: &HashSet<Box<str>>,
    include: impl Fn(&str) -> bool,
) -> Arc<[RuleId]> {
    let mut rules = known
        .iter()
        .filter(|id| include(id))
        .map(|id| RuleId::from(id.to_string()))
        .collect::<Vec<_>>();
    rules.sort();
    rules.into()
}

fn collect_particle_rules(
    lexicons: &Lexicons,
    include: impl Fn(&kfind_data::ParticleTransitionRule) -> bool,
) -> Arc<[RuleId]> {
    let mut rules = lexicons
        .rules()
        .particles
        .iter()
        .filter(|rule| include(rule))
        .map(|rule| RuleId::from(rule.id.clone()))
        .collect::<Vec<_>>();
    rules.sort();
    rules.into()
}

impl QueryAnalyzer for LexiconQueryAnalyzer {
    fn analyze(&self, atom: &QueryAtom) -> Result<Vec<Analysis>, AnalyzeError> {
        self.analyze_atom(atom, &CompileOptions::default(), true)
    }
}

impl LexiconQueryAnalyzer {
    pub(crate) fn analyze_atom(
        &self,
        atom: &QueryAtom,
        options: &CompileOptions,
        single_word: bool,
    ) -> Result<Vec<Analysis>, AnalyzeError> {
        if atom.quoted_literal || atom.forced_pos == Some(CoarsePos::Literal) {
            return Ok(vec![exact_analysis(
                &atom.raw,
                atom.forced_pos.unwrap_or(CoarsePos::Literal),
                AnalysisSource::Forced,
            )]);
        }

        if atom.auxiliary_only {
            return Ok(self.lexicons.lookup_auxiliary(&atom.raw, atom.forced_pos));
        }
        if let Some(forced_pos) = atom.forced_pos {
            return self.analyze_forced(&atom.raw, forced_pos, options);
        }

        let mut analyses = self.automatic_analyses(atom, options);
        if single_word
            && options.expand != ExpandMode::Literal
            && !analyses
                .iter()
                .any(|a| a.fine_pos == FinePos::GeneralAdverb)
            && kfind_morph::ConstraintResolver::is_attested_adverb_base(&atom.raw)
        {
            analyses.push(exact_analysis(
                &atom.raw,
                CoarsePos::Adverb,
                AnalysisSource::Heuristic,
            ));
        }
        Ok(analyses)
    }

    fn automatic_analyses(&self, atom: &QueryAtom, options: &CompileOptions) -> Vec<Analysis> {
        let (mut exact, auxiliary) = self.lexicons.lookup_inflections(&atom.raw, None);
        if auxiliary || !exact.is_empty() {
            exact.retain(|analysis| analysis.coarse_pos != CoarsePos::Particle);
            if exact.is_empty() {
                exact.push(exact_analysis(
                    &atom.raw,
                    CoarsePos::Literal,
                    AnalysisSource::Heuristic,
                ));
            }
            return exact;
        }
        if let Some(productive) = self.lexicons.productive_predicate(&atom.raw) {
            return vec![productive];
        }
        if let Some(predicate) = crate::auxiliary::change_of_state(&self.lexicons, &atom.raw) {
            return vec![predicate];
        }
        if atom.raw.ends_with('다') {
            if options.expand != ExpandMode::Literal
                && let Some(predicate) = crate::lexicons::embedded_predicate(&atom.raw)
            {
                return vec![predicate];
            }
            return vec![exact_analysis(
                &atom.raw,
                CoarsePos::Literal,
                AnalysisSource::Heuristic,
            )];
        }
        if is_hangul_atom(&atom.raw) {
            return vec![
                Analysis {
                    lemma: atom.raw.clone(),
                    coarse_pos: CoarsePos::Noun,
                    fine_pos: FinePos::CommonNoun,
                    morphology: Morphology::Nominal(NominalMorphology::default()),
                    source: AnalysisSource::Heuristic,
                },
                exact_analysis(&atom.raw, CoarsePos::Literal, AnalysisSource::Heuristic),
            ];
        }
        vec![exact_analysis(
            &atom.raw,
            CoarsePos::Literal,
            AnalysisSource::Heuristic,
        )]
    }

    fn analyze_forced(
        &self,
        lemma: &str,
        forced_pos: CoarsePos,
        options: &CompileOptions,
    ) -> Result<Vec<Analysis>, AnalyzeError> {
        let (mut matching, auxiliary) = self.lexicons.lookup_inflections(lemma, Some(forced_pos));
        if !matching.is_empty() {
            let includes_full_pos = matching
                .iter()
                .any(|a| a.source == AnalysisSource::FullPosLexicon);
            for analysis in &mut matching {
                analysis.source = AnalysisSource::Forced;
            }
            if forced_pos == CoarsePos::Noun && includes_full_pos {
                append_missing_forced_noun_analyses(lemma, &mut matching);
            }
            return Ok(matching);
        }
        if options.expand != ExpandMode::Literal
            && (self.lexicons.has_curated_pos(lemma)
                || (auxiliary && matches!(forced_pos, CoarsePos::Verb | CoarsePos::Adjective)))
        {
            return Ok(Vec::new());
        }

        if matches!(forced_pos, CoarsePos::Verb | CoarsePos::Adjective) {
            let Some(stem) = lemma.strip_suffix('다').filter(|stem| !stem.is_empty()) else {
                return Err(AnalyzeError::InvalidForcedPredicateLemma {
                    lemma: lemma.into(),
                    pos: forced_pos,
                });
            };
            let predicate_pos = if forced_pos == CoarsePos::Verb {
                PredicatePos::Verb
            } else {
                PredicatePos::Adjective
            };
            let source_pos = if predicate_pos == PredicatePos::Verb {
                DataFinePos::Vv
            } else {
                DataFinePos::Va
            };
            if options.expand != ExpandMode::Literal
                && has_superseded_mecab_predicate_pos(stem, source_pos.as_str())
            {
                return Ok(Vec::new());
            }
            if let Some(mut productive) = self.lexicons.productive_predicate(lemma)
                && productive.coarse_pos == forced_pos
            {
                productive.source = AnalysisSource::Forced;
                return Ok(vec![productive]);
            }
            if options.boundary == BoundaryPolicy::Smart
                && options.expand != ExpandMode::Literal
                && is_mecab_inflected_predicate_alias(stem, source_pos)
            {
                return Ok(Vec::new());
            }
            let predicate = PredicateEntry::new(
                lemma,
                predicate_pos,
                predicate_shape_alternation(lemma, forced_pos)
                    .unwrap_or(kfind_morph::LexicalAlternation::Regular),
            );
            return Ok(vec![Analysis {
                lemma: lemma.into(),
                coarse_pos: forced_pos,
                fine_pos: predicate_pos.fine(),
                morphology: Morphology::Predicate(predicate),
                source: AnalysisSource::Forced,
            }]);
        }

        Ok(forced_non_predicates(lemma, forced_pos))
    }
}

fn append_missing_forced_noun_analyses(lemma: &str, analyses: &mut Vec<Analysis>) {
    for fine_pos in [
        FinePos::CommonNoun,
        FinePos::ProperNoun,
        FinePos::DependentNoun,
    ] {
        if analyses
            .iter()
            .all(|analysis| analysis.fine_pos != fine_pos)
        {
            analyses.push(forced_non_predicate_analysis(
                lemma,
                CoarsePos::Noun,
                fine_pos,
            ));
        }
    }
}

fn forced_non_predicates(lemma: &str, pos: CoarsePos) -> Vec<Analysis> {
    let fine_positions = match pos {
        CoarsePos::Noun => &[
            FinePos::CommonNoun,
            FinePos::ProperNoun,
            FinePos::DependentNoun,
        ][..],
        CoarsePos::Pronoun => &[FinePos::Pronoun],
        CoarsePos::Numeral => &[FinePos::Numeral],
        CoarsePos::Determiner => &[FinePos::Determiner],
        CoarsePos::Adverb => &[FinePos::GeneralAdverb],
        CoarsePos::Particle => &[FinePos::Particle],
        CoarsePos::Interjection => &[FinePos::Interjection],
        CoarsePos::Literal => &[FinePos::Literal],
        CoarsePos::Verb | CoarsePos::Adjective => unreachable!("predicate handled separately"),
    };
    fine_positions
        .iter()
        .copied()
        .map(|fine_pos| forced_non_predicate_analysis(lemma, pos, fine_pos))
        .collect()
}

fn forced_non_predicate_analysis(lemma: &str, pos: CoarsePos, fine_pos: FinePos) -> Analysis {
    Analysis {
        lemma: lemma.into(),
        coarse_pos: pos,
        fine_pos,
        morphology: match pos {
            CoarsePos::Noun | CoarsePos::Pronoun | CoarsePos::Numeral => {
                Morphology::Nominal(NominalMorphology::default())
            }
            CoarsePos::Particle => Morphology::Particle(ParticleMorphology {
                variants: vec![Box::<str>::from(lemma)].into_boxed_slice(),
                rule_id: None,
            }),
            CoarsePos::Determiner
            | CoarsePos::Adverb
            | CoarsePos::Interjection
            | CoarsePos::Literal => Morphology::Exact,
            CoarsePos::Verb | CoarsePos::Adjective => {
                unreachable!("predicate handled separately")
            }
        },
        source: AnalysisSource::Forced,
    }
}

pub(crate) fn exact_analysis(lemma: &str, pos: CoarsePos, source: AnalysisSource) -> Analysis {
    let fine_pos = match pos {
        CoarsePos::Noun => FinePos::CommonNoun,
        CoarsePos::Pronoun => FinePos::Pronoun,
        CoarsePos::Numeral => FinePos::Numeral,
        CoarsePos::Verb => FinePos::Verb,
        CoarsePos::Adjective => FinePos::Adjective,
        CoarsePos::Determiner => FinePos::Determiner,
        CoarsePos::Adverb => FinePos::GeneralAdverb,
        CoarsePos::Particle => FinePos::Particle,
        CoarsePos::Interjection => FinePos::Interjection,
        CoarsePos::Literal => FinePos::Literal,
    };
    Analysis {
        lemma: lemma.into(),
        coarse_pos: pos,
        fine_pos,
        morphology: Morphology::Exact,
        source,
    }
}

fn is_hangul_atom(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|character| {
        matches!(
            character as u32,
            0x1100..=0x11ff | 0x3130..=0x318f | 0xa960..=0xa97f | 0xac00..=0xd7a3 | 0xd7b0..=0xd7ff
        )
    })
}
