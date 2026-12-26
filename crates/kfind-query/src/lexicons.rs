use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};

use kfind_data::{
    DataError, DataFinePos, DecodedPosLexicon, DerivationRule, EndingCategory, LexiconData,
    LexiconSources, RuleSet, UserLexicon, corrected_mecab_predicate_pos, decode_pos_lexicon,
    is_mecab_inflected_predicate_alias, parse_lexicons, parse_predicates_tsv, validate_predicates,
};
use kfind_morph::{CoarsePos, FinePos, LexicalAlternation, PredicateEntry, PredicatePos, RuleId};

use crate::{
    Analysis, AnalysisSource, Morphology, NominalMorphology, NominalOverride, ParticleMorphology,
};

const PREDICATES: &str = include_str!("../../../data/lexicon/predicates.tsv");
const VERB_HOMONYMS: &[&str] = include!("../../../data/rules/mecab-adjective-verb-homonyms.rs");
const AUTO_VV: &[&str] = include!(concat!(env!("OUT_DIR"), "/VV.rs"));
const AUTO_VA: &[&str] = include!(concat!(env!("OUT_DIR"), "/VA.rs"));
pub(crate) const SURNAMES: &[&str] = include!(concat!(env!("OUT_DIR"), "/surnames.rs"));
const NOMINALS: &str = include_str!("../../../data/lexicon/nominals.tsv");
const MODIFIERS: &str = include_str!("../../../data/lexicon/modifiers.tsv");
const PARTICLES: &str = include_str!("../../../data/lexicon/particles.tsv");
use kfind_morph::EMBEDDED_RULES;

static FINAL_ENDING_IDS: LazyLock<Box<[&str]>> =
    LazyLock::new(|| ending_ids(EndingCategory::Final));
static ADNOMINAL_ENDING_IDS: LazyLock<Box<[&str]>> =
    LazyLock::new(|| ending_ids(EndingCategory::Adnominal));

fn ending_ids(category: EndingCategory) -> Box<[&'static str]> {
    let mut ids = EMBEDDED_RULES
        .as_ref()
        .ok()
        .into_iter()
        .flat_map(|rules| &rules.endings)
        .filter(|rule| rule.category == category)
        .map(|rule| rule.id.as_str())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    ids.into_boxed_slice()
}

#[derive(Debug, Clone)]
pub struct Lexicons {
    materialized_entries: BTreeMap<Box<str>, Vec<Analysis>>,
    rules: Arc<RuleSet>,
    full_pos: Option<DecodedPosLexicon>,
    enriched_predicates_loaded: bool,
    voice_targets: BTreeSet<Box<str>>,
    curated_pos: BTreeSet<Box<str>>,
    replaced_full_predicates: BTreeSet<Box<str>>,
    replaced_full_nominals: BTreeSet<Box<str>>,
}

#[derive(Clone, Copy)]
enum Lookup {
    Dictionary,
    Auxiliary(Option<CoarsePos>),
    Query(Option<CoarsePos>),
}

impl Lexicons {
    pub fn embedded() -> Result<Self, DataError> {
        let (lexicon, _) = parse_lexicons(LexiconSources {
            predicates: PREDICATES,
            nominals: NOMINALS,
            modifiers: MODIFIERS,
            particles: PARTICLES,
        })?;
        let rules = EMBEDDED_RULES.as_ref().map_err(Clone::clone)?;
        let mut result = Self {
            materialized_entries: BTreeMap::new(),
            rules: Arc::clone(rules),
            full_pos: None,
            enriched_predicates_loaded: false,
            voice_targets: BTreeSet::new(),
            curated_pos: BTreeSet::new(),
            replaced_full_predicates: BTreeSet::new(),
            replaced_full_nominals: BTreeSet::new(),
        };
        result.insert_core(&lexicon);
        Ok(result)
    }

    pub fn embedded_with(
        full_pos: Option<&[u8]>,
        user: Option<&UserLexicon>,
    ) -> Result<Self, DataError> {
        let mut lexicons = Self::embedded()?;
        if let Some(binary) = full_pos {
            lexicons.load_full_pos(binary)?;
        }
        if let Some(user) = user {
            lexicons.merge_user(user);
        }
        Ok(lexicons)
    }

    pub fn load_full_pos(&mut self, input: &[u8]) -> Result<(), DataError> {
        self.full_pos = Some(decode_pos_lexicon(input)?);
        Ok(())
    }

    /// Validates and merges an external predicate metadata layer.
    pub fn load_enriched_predicates(&mut self, source: &str, input: &str) -> Result<(), DataError> {
        let (records, _) = parse_predicates_tsv(source, input)?;
        validate_predicates(source, &records, &self.rules)?;
        for record in records {
            for derivation in &record.derivations {
                self.voice_targets
                    .insert(derivation.target_lemma.as_str().into());
            }
            self.insert_enriched_analysis(
                record.lemma.clone().into_boxed_str(),
                predicate_analysis(&record, AnalysisSource::EnrichedLexicon),
            );
        }
        self.enriched_predicates_loaded = true;
        Ok(())
    }

    pub fn merge_user(&mut self, user: &UserLexicon) {
        for record in &user.predicates {
            if record.replace {
                self.remove_morphology(&record.entry.lemma, MorphologyKind::Predicate);
                self.replaced_full_predicates
                    .insert(record.entry.lemma.clone().into_boxed_str());
            }
            self.insert_analysis(
                record.entry.lemma.clone().into_boxed_str(),
                predicate_analysis(&record.entry, AnalysisSource::UserLexicon),
                false,
            );
        }
        for record in &user.nominals {
            if record.replace {
                self.remove_morphology(&record.entry.lemma, MorphologyKind::Nominal);
                self.replaced_full_nominals
                    .insert(record.entry.lemma.clone().into_boxed_str());
            }
            self.insert_analysis(
                record.entry.lemma.clone().into_boxed_str(),
                nominal_analysis(
                    &record.entry.lemma,
                    record.entry.pos,
                    &record.entry.overrides,
                    AnalysisSource::UserLexicon,
                ),
                false,
            );
        }
    }

    #[must_use]
    pub fn lookup(&self, surface: &str) -> Cow<'_, [Analysis]> {
        self.lookup_pos(surface, Lookup::Dictionary).0
    }

    pub(crate) fn lookup_auxiliary(
        &self,
        surface: &str,
        requested: Option<CoarsePos>,
    ) -> Vec<Analysis> {
        let mut entries = self
            .lookup_pos(surface, Lookup::Auxiliary(requested))
            .0
            .into_owned();
        if self.replaced_full_predicates.contains(surface) {
            return entries;
        }
        const STANDALONE: &[(&str, PredicatePos, LexicalAlternation)] =
            include!("../../../data/rules/standalone-auxiliaries.rs");
        // MeCab의 VX에는 보조 동사·형용사 구별이 없다. 명시된 품사를
        // 선택하기 전에 VX에서 추론한 동사만 덜어 사용자 분석을 보존한다.
        if !entries.is_empty() && STANDALONE.iter().any(|&(lemma, _, _)| lemma == surface) {
            entries.retain(|analysis| analysis.source != AnalysisSource::FullPosLexicon);
        }
        for &(lemma, pos, alternation) in STANDALONE {
            if lemma == surface && requested.is_none_or(|p| p == pos.coarse()) {
                entries.push(Analysis {
                    lemma: lemma.into(),
                    coarse_pos: pos.coarse(),
                    fine_pos: pos.fine(),
                    morphology: Morphology::Predicate(PredicateEntry::new(lemma, pos, alternation)),
                    source: AnalysisSource::BuiltinLexicon,
                });
            }
        }
        entries
    }

    fn lookup_pos(&self, surface: &str, query: Lookup) -> (Cow<'_, [Analysis]>, bool) {
        let materialized = self
            .materialized_entries
            .get(surface)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let candidates = self
            .full_pos
            .as_ref()
            .filter(|_| materialized.is_empty() || !self.has_curated_pos(surface))
            .map(|lexicon| lexicon.lookup_fine_pos(surface))
            .filter(|entries| entries.len() != 0);
        if candidates.is_none() && matches!(query, Lookup::Dictionary) {
            return (Cow::Borrowed(materialized), false);
        }
        let mut auxiliary = false;
        let mut auxiliary_for_pos = false;
        let mut main_predicate = false;
        let mut select = |pos: FinePos| {
            if let Lookup::Auxiliary(requested) = query {
                return matches!(pos, FinePos::AuxiliaryVerb | FinePos::AuxiliaryAdjective)
                    && requested.is_none_or(|p| p == pos.coarse());
            }
            let Lookup::Query(requested) = query else {
                return true;
            };
            if matches!(pos, FinePos::AuxiliaryVerb | FinePos::AuxiliaryAdjective) {
                auxiliary = true;
                auxiliary_for_pos |= requested.is_none_or(|p| p == pos.coarse());
                return false;
            }
            main_predicate |= matches!(pos, FinePos::Verb | FinePos::Adjective | FinePos::Copula);
            requested.is_none_or(|requested| requested == pos.coarse())
        };
        let mut analyses = Vec::new();
        for analysis in materialized {
            if (candidates.is_none() || analysis.source != AnalysisSource::UserLexicon)
                && select(analysis.fine_pos)
            {
                analyses.push(analysis.clone());
            }
        }
        if let Some(candidates) = candidates {
            let replace_predicates = self.replaced_full_predicates.contains(surface);
            let replace_nominals = self.replaced_full_nominals.contains(surface);
            self.append_full_pos_analyses(
                surface,
                materialized,
                query,
                candidates
                    // Apply only to the original Full POS key, before homonym expansion and select.
                    .filter(|pos| {
                        !matches!(query, Lookup::Query(None))
                            || match pos {
                                DataFinePos::Vv => AUTO_VV.binary_search(&surface).is_err(),
                                DataFinePos::Va => AUTO_VA.binary_search(&surface).is_err(),
                                _ => true,
                            }
                    })
                    .flat_map(|p| {
                        let verb = (p == DataFinePos::Va
                            && VERB_HOMONYMS.binary_search(&surface).is_ok())
                        .then_some(DataFinePos::Vv);
                        std::iter::once(p).chain(verb)
                    })
                    .filter_map(|p| {
                        if replace_predicates && p.is_predicate()
                            || replace_nominals && p.is_nominal()
                        {
                            return None;
                        }
                        let pos = if matches!(p, DataFinePos::Vv | DataFinePos::Va)
                            && let Some(stem) = surface.strip_suffix('다')
                        {
                            if is_mecab_inflected_predicate_alias(stem, p) {
                                return None;
                            }
                            DataFinePos::parse(corrected_mecab_predicate_pos(stem, p.as_str())?)?
                        } else {
                            p
                        };
                        select(data_fine_pos(pos)).then_some(pos)
                    }),
                &mut analyses,
            );
            // 성씨 분절의 고유 명사 근거는 그 성분에만 적용한다.
            if matches!(query, Lookup::Query(None))
                && !replace_nominals
                && SURNAMES.binary_search(&surface).is_ok()
                && !analyses
                    .iter()
                    .chain(materialized)
                    .any(|a| a.fine_pos == FinePos::ProperNoun)
            {
                analyses.push(exact_fine_analysis(
                    surface,
                    FinePos::ProperNoun,
                    AnalysisSource::BuiltinLexicon,
                ));
            }
            for analysis in materialized {
                if analysis.source == AnalysisSource::UserLexicon && select(analysis.fine_pos) {
                    analyses.push(analysis.clone());
                }
            }
        }
        // A VV homonym with a VX verb does not settle an unrelated adjective
        // request. A VX-only entry must never fall through to a guessed predicate.
        (
            Cow::Owned(analyses),
            auxiliary_for_pos || (auxiliary && !main_predicate),
        )
    }

    pub(crate) fn has_curated_pos(&self, lemma: &str) -> bool {
        self.curated_pos.contains(lemma)
    }

    #[must_use]
    pub fn rules(&self) -> &RuleSet {
        &self.rules
    }

    /// Checks whether the embedded rule catalog classifies this ID as a final ending.
    #[must_use]
    pub fn is_final_ending_rule(id: &str) -> bool {
        FINAL_ENDING_IDS.binary_search(&id).is_ok()
    }

    /// Checks whether the embedded rule catalog classifies this ID as an adnominal ending.
    #[must_use]
    pub fn is_adnominal_ending_rule(id: &str) -> bool {
        ADNOMINAL_ENDING_IDS.binary_search(&id).is_ok()
    }

    #[must_use]
    pub fn full_pos_loaded(&self) -> bool {
        self.full_pos.is_some()
    }

    #[must_use]
    pub fn enriched_predicates_loaded(&self) -> bool {
        self.enriched_predicates_loaded
    }

    pub(crate) fn productive_predicate(&self, lemma: &str) -> Option<Analysis> {
        let rule = self
            .rules
            .derivations
            .iter()
            .filter(|rule| rule.suffix.ends_with('다'))
            .filter(|rule| {
                lemma
                    .strip_suffix(&rule.suffix)
                    .is_some_and(|base| !base.is_empty())
            })
            .max_by_key(|rule| rule.suffix.len())?;
        let pos = rule.result_pos;
        if let Some(stem) = lemma.strip_suffix('다') {
            let corrected = corrected_mecab_predicate_pos(stem, pos.as_str())?;
            if corrected != pos.as_str() {
                let pos = DataFinePos::parse(corrected)?;
                let coarse = data_fine_pos(pos).coarse();
                return matches!(pos, DataFinePos::Vv | DataFinePos::Va).then(|| {
                    default_analysis(
                        lemma,
                        pos,
                        predicate_shape_alternation(lemma, coarse),
                        AnalysisSource::ProductiveSuffix,
                    )
                });
            }
        }
        predicate_from_derivation(lemma, rule, AnalysisSource::ProductiveSuffix)
    }

    fn insert_core(&mut self, lexicon: &LexiconData) {
        for record in &lexicon.predicates {
            if record.flags.contains("CURATED_POS") {
                self.curated_pos
                    .insert(record.lemma.clone().into_boxed_str());
            }
            self.insert_analysis(
                record.lemma.clone().into_boxed_str(),
                predicate_analysis(record, AnalysisSource::BuiltinLexicon),
                false,
            );
        }
        for record in &lexicon.nominals {
            if record.flags.contains("CURATED_POS") {
                self.curated_pos
                    .insert(record.lemma.clone().into_boxed_str());
            }
            self.insert_analysis(
                record.lemma.clone().into_boxed_str(),
                nominal_analysis(
                    &record.lemma,
                    record.pos,
                    &record.overrides,
                    AnalysisSource::BuiltinLexicon,
                ),
                false,
            );
        }
        for record in &lexicon.modifiers {
            self.insert_analysis(
                record.lemma.clone().into_boxed_str(),
                exact_fine_analysis(
                    &record.lemma,
                    data_fine_pos(record.pos),
                    AnalysisSource::BuiltinLexicon,
                ),
                false,
            );
        }
        for record in &lexicon.particles {
            let morphology = Morphology::Particle(ParticleMorphology {
                variants: record
                    .variants
                    .iter()
                    .map(|variant| variant.clone().into_boxed_str())
                    .collect(),
                rule_id: Some(RuleId::from(record.rule_id.clone())),
            });
            for variant in &record.variants {
                self.insert_analysis(
                    variant.clone().into_boxed_str(),
                    Analysis {
                        lemma: record.lemma.clone().into_boxed_str(),
                        coarse_pos: CoarsePos::Particle,
                        fine_pos: FinePos::Particle,
                        morphology: morphology.clone(),
                        source: AnalysisSource::BuiltinLexicon,
                    },
                    false,
                );
            }
        }
    }

    fn append_full_pos_analyses(
        &self,
        lemma: &str,
        materialized: &[Analysis],
        query: Lookup,
        candidates: impl Iterator<Item = DataFinePos>,
        analyses: &mut Vec<Analysis>,
    ) {
        for pos in candidates {
            let fine_pos = data_fine_pos(pos);
            // Resolve precedence against the original records. VV lookup uses the
            // main verb alone, including when the atom has no explicit tag.
            let suppressed_by_curated = materialized.iter().any(|analysis| {
                matches!(
                    analysis.source,
                    AnalysisSource::BuiltinLexicon | AnalysisSource::EnrichedLexicon
                ) && if matches!(query, Lookup::Query(_)) && pos == DataFinePos::Vv {
                    analysis.fine_pos == FinePos::Verb && !is_surface_only_analysis(analysis)
                } else if pos == DataFinePos::Vx
                    && (matches!(query, Lookup::Auxiliary(_))
                        || kfind_morph::ConstraintResolver::requires_predicate_host(lemma))
                {
                    analysis.fine_pos == fine_pos
                } else if pos.is_predicate() {
                    analysis.coarse_pos == fine_pos.coarse() && !is_surface_only_analysis(analysis)
                } else {
                    analysis.fine_pos == fine_pos
                }
            });
            if suppressed_by_curated {
                continue;
            }
            let mut analysis = self.full_pos_analysis(lemma, pos);
            const VX_ALTERNATIONS: &[(&str, LexicalAlternation)] =
                include!("../../../data/rules/mecab-auxiliary-alternations.rs");
            if pos == DataFinePos::Vx
                && matches!(query, Lookup::Auxiliary(_))
                && let Some(&(_, alternation)) =
                    VX_ALTERNATIONS.iter().find(|&&(key, _)| key == lemma)
                && let Morphology::Predicate(predicate) = &mut analysis.morphology
            {
                predicate.alternation = alternation;
            }
            if !analyses.contains(&analysis) {
                analyses.push(analysis);
            }
        }
    }

    fn full_pos_analysis(&self, lemma: &str, pos: DataFinePos) -> Analysis {
        let fine_pos = data_fine_pos(pos);
        let productive_alternation = pos.is_predicate().then(|| {
            self.productive_predicate(lemma)
                .filter(|analysis| analysis.coarse_pos == fine_pos.coarse())
                .and_then(|analysis| match analysis.morphology {
                    Morphology::Predicate(predicate) => Some(predicate.alternation),
                    _ => None,
                })
        });
        default_analysis(
            lemma,
            pos,
            productive_alternation
                .flatten()
                .or_else(|| predicate_shape_alternation(lemma, fine_pos.coarse())),
            AnalysisSource::FullPosLexicon,
        )
    }

    pub(crate) fn lookup_with_surface_fallback(&self, lemma: &str) -> Vec<Analysis> {
        self.lookup_inflections(lemma, None).0
    }

    pub(crate) fn lookup_inflections(
        &self,
        lemma: &str,
        requested: Option<CoarsePos>,
    ) -> (Vec<Analysis>, bool) {
        let (entries, auxiliary) = self.lookup_pos(lemma, Lookup::Query(requested));
        let mut analyses = entries.into_owned();
        if lemma.ends_with('다')
            && requested.is_none_or(|pos| pos == CoarsePos::Verb)
            && !analyses.iter().any(|a| a.fine_pos == FinePos::Verb)
            && self.voice_targets.contains(lemma)
            && !self.replaced_full_predicates.contains(lemma)
        {
            analyses.push(default_analysis(
                lemma,
                DataFinePos::Vv,
                Some(LexicalAlternation::Regular),
                AnalysisSource::EnrichedLexicon,
            ));
        }
        let surface_positions = analyses
            .iter()
            .filter_map(|analysis| match &analysis.morphology {
                Morphology::Predicate(predicate)
                    if predicate.alternation == LexicalAlternation::SurfaceOnly =>
                {
                    Some(predicate.pos)
                }
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        for pos in surface_positions {
            if analyses.iter().any(|analysis| {
                matches!(
                    &analysis.morphology,
                    Morphology::Predicate(predicate)
                        if predicate.pos == pos
                            && predicate.alternation != LexicalAlternation::SurfaceOnly
                )
            }) {
                continue;
            }
            let mut fallback = self
                .productive_predicate(lemma)
                .filter(|analysis| analysis.coarse_pos == pos.coarse())
                .unwrap_or_else(|| Analysis {
                    lemma: lemma.into(),
                    coarse_pos: pos.coarse(),
                    fine_pos: pos.fine(),
                    morphology: Morphology::Predicate(PredicateEntry::new(
                        lemma,
                        pos,
                        predicate_shape_alternation(lemma, pos.coarse())
                            .unwrap_or(LexicalAlternation::Regular),
                    )),
                    source: AnalysisSource::EnrichedLexicon,
                });
            fallback.source = AnalysisSource::EnrichedLexicon;
            analyses.push(fallback);
        }
        (analyses, auxiliary)
    }

    fn insert_analysis(&mut self, key: Box<str>, analysis: Analysis, skip: bool) {
        if skip {
            return;
        }
        let entries = self.materialized_entries.entry(key).or_default();
        if !entries.contains(&analysis) {
            entries.push(analysis);
        }
    }

    fn insert_enriched_analysis(&mut self, key: Box<str>, analysis: Analysis) {
        let entries = self.materialized_entries.entry(key).or_default();
        if entries
            .iter()
            .any(|existing| same_lexical_analysis(existing, &analysis))
        {
            return;
        }
        entries.push(analysis);
    }

    fn remove_morphology(&mut self, lemma: &str, kind: MorphologyKind) {
        if let Some(entries) = self.materialized_entries.get_mut(lemma) {
            entries.retain(|analysis| kind.does_not_match(&analysis.morphology));
        }
    }
}

fn same_lexical_analysis(left: &Analysis, right: &Analysis) -> bool {
    left.lemma == right.lemma
        && left.coarse_pos == right.coarse_pos
        && left.fine_pos == right.fine_pos
        && left.morphology == right.morphology
}

fn is_surface_only_analysis(analysis: &Analysis) -> bool {
    matches!(
        &analysis.morphology,
        Morphology::Predicate(predicate)
            if predicate.alternation == LexicalAlternation::SurfaceOnly
    )
}

pub(crate) fn predicate_shape_alternation(
    lemma: &str,
    pos: CoarsePos,
) -> Option<LexicalAlternation> {
    if lemma.ends_with("하다") {
        return Some(LexicalAlternation::Ha);
    }
    if pos == CoarsePos::Adjective
        && ["스럽다", "답다", "롭다"]
            .iter()
            .any(|suffix| lemma.ends_with(suffix))
    {
        return Some(LexicalAlternation::BToWo);
    }
    None
}

#[derive(Clone, Copy)]
enum MorphologyKind {
    Predicate,
    Nominal,
}

impl MorphologyKind {
    fn does_not_match(self, morphology: &Morphology) -> bool {
        !matches!(
            (self, morphology),
            (Self::Predicate, Morphology::Predicate(_)) | (Self::Nominal, Morphology::Nominal(_))
        )
    }
}

fn predicate_analysis(record: &kfind_data::PredicateRecord, source: AnalysisSource) -> Analysis {
    let predicate =
        PredicateEntry::from_lexicon_record(record).expect("predicate POS checked by data parser");
    let pos = predicate.pos;
    Analysis {
        lemma: predicate.lemma.clone(),
        coarse_pos: pos.coarse(),
        fine_pos: pos.fine(),
        morphology: Morphology::Predicate(predicate),
        source,
    }
}

fn nominal_analysis(
    lemma: &str,
    pos: DataFinePos,
    overrides: &[kfind_data::SurfaceOverride],
    source: AnalysisSource,
) -> Analysis {
    Analysis {
        lemma: lemma.into(),
        coarse_pos: data_fine_pos(pos).coarse(),
        fine_pos: data_fine_pos(pos),
        morphology: Morphology::Nominal(NominalMorphology {
            overrides: overrides
                .iter()
                .map(|entry| NominalOverride {
                    rule_id: RuleId::from(entry.rule_id.clone()),
                    surface: entry.surface.clone().into_boxed_str(),
                })
                .collect(),
        }),
        source,
    }
}

fn exact_fine_analysis(lemma: &str, fine_pos: FinePos, source: AnalysisSource) -> Analysis {
    Analysis {
        lemma: lemma.into(),
        coarse_pos: fine_pos.coarse(),
        fine_pos,
        morphology: Morphology::Exact,
        source,
    }
}

// Automatic queries only. See data/enriched/NOTICE.md for source records.
pub(crate) fn embedded_predicate(lemma: &str) -> Option<Analysis> {
    use kfind_morph::PredicateFlags;
    let (pos, flags) = match lemma {
        "뽑다" | "쏟다" | "씹다" | "씻다" => (PredicatePos::Verb, PredicateFlags::NONE),
        "없다" => (PredicatePos::Adjective, PredicateFlags::NEUN_ADNOMINAL_ONLY),
        _ => return None,
    };
    let mut predicate = PredicateEntry::new(lemma, pos, LexicalAlternation::Regular);
    predicate.flags = flags;
    Some(Analysis {
        lemma: lemma.into(),
        coarse_pos: pos.coarse(),
        fine_pos: pos.fine(),
        morphology: Morphology::Predicate(predicate),
        source: AnalysisSource::BuiltinLexicon,
    })
}

fn default_analysis(
    lemma: &str,
    pos: DataFinePos,
    productive_alternation: Option<LexicalAlternation>,
    source: AnalysisSource,
) -> Analysis {
    if pos.is_predicate() {
        let predicate_pos = predicate_pos(pos);
        let mut predicate = PredicateEntry::new(
            lemma,
            predicate_pos,
            productive_alternation.unwrap_or(if pos == DataFinePos::Vcp {
                LexicalAlternation::Copula
            } else {
                LexicalAlternation::Regular
            }),
        );
        const POLITE_VV: &[(&str, &str)] = include!("../../../data/rules/mecab-polite-vv.rs");
        if source == AnalysisSource::FullPosLexicon
            && pos == DataFinePos::Vv
            && let Some(&(_, surface)) = POLITE_VV.iter().find(|&&(key, _)| key == lemma)
        {
            predicate.overrides = Box::new([kfind_morph::SurfaceOverride {
                surface: surface.into(),
                core_len: surface.len(),
                continuation: kfind_morph::ContinuationState::Terminal,
                rule_id: RuleId::from("ending.polite-imperative"),
            }]);
        }
        Analysis {
            lemma: lemma.into(),
            coarse_pos: predicate_pos.coarse(),
            fine_pos: predicate_pos.fine(),
            morphology: Morphology::Predicate(predicate),
            source,
        }
    } else if pos.is_nominal() {
        nominal_analysis(lemma, pos, &[], source)
    } else if pos.is_particle() {
        Analysis {
            lemma: lemma.into(),
            coarse_pos: CoarsePos::Particle,
            fine_pos: FinePos::Particle,
            morphology: Morphology::Particle(ParticleMorphology {
                variants: vec![Box::<str>::from(lemma)].into_boxed_slice(),
                rule_id: None,
            }),
            source,
        }
    } else {
        exact_fine_analysis(lemma, data_fine_pos(pos), source)
    }
}

pub(crate) fn predicate_from_derivation(
    lemma: &str,
    rule: &DerivationRule,
    source: AnalysisSource,
) -> Option<Analysis> {
    let predicate_pos = PredicatePos::from_data_fine_pos(rule.result_pos)?;
    let alternation = rule
        .alternation_id
        .as_deref()
        .and_then(alternation_from_rule_id)
        .unwrap_or(LexicalAlternation::Regular);
    let predicate = PredicateEntry::new(lemma, predicate_pos, alternation);
    Some(Analysis {
        lemma: lemma.into(),
        coarse_pos: predicate_pos.coarse(),
        fine_pos: predicate_pos.fine(),
        morphology: Morphology::Predicate(predicate),
        source,
    })
}

pub(crate) fn data_fine_pos(pos: DataFinePos) -> FinePos {
    match pos {
        DataFinePos::Nng => FinePos::CommonNoun,
        DataFinePos::Nnp => FinePos::ProperNoun,
        DataFinePos::Nnb => FinePos::DependentNoun,
        DataFinePos::Nr => FinePos::Numeral,
        DataFinePos::Np => FinePos::Pronoun,
        DataFinePos::Vv => FinePos::Verb,
        DataFinePos::Va => FinePos::Adjective,
        DataFinePos::Vx => FinePos::AuxiliaryVerb,
        DataFinePos::Vcp => FinePos::Copula,
        DataFinePos::Vcn => FinePos::Adjective,
        DataFinePos::Mm => FinePos::Determiner,
        DataFinePos::Mag => FinePos::GeneralAdverb,
        DataFinePos::Maj => FinePos::ConjunctiveAdverb,
        DataFinePos::Ic => FinePos::Interjection,
        DataFinePos::Jks
        | DataFinePos::Jkc
        | DataFinePos::Jkg
        | DataFinePos::Jko
        | DataFinePos::Jkb
        | DataFinePos::Jkv
        | DataFinePos::Jkq
        | DataFinePos::Jx
        | DataFinePos::Jc => FinePos::Particle,
    }
}

fn predicate_pos(pos: DataFinePos) -> PredicatePos {
    PredicatePos::from_data_fine_pos(pos).expect("predicate POS checked by data parser")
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
        "lexical.copula" => LexicalAlternation::Copula,
        "lexical.suppletive" => LexicalAlternation::Suppletive,
        "lexical.surface-only" => LexicalAlternation::SurfaceOnly,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use kfind_data::{NominalRecord, collect_pos_entries, encode_pos_lexicon};

    use super::*;

    #[test]
    fn loading_full_pos_does_not_materialize_all_entries() {
        let mut lexicons = Lexicons::embedded().unwrap();
        let materialized_before = lexicons.materialized_entries.len();
        let full_data = LexiconData {
            nominals: vec![NominalRecord {
                lemma: "대규모사전".to_owned(),
                pos: DataFinePos::Nng,
                flags: BTreeSet::new(),
                overrides: Vec::new(),
            }],
            ..LexiconData::default()
        };
        let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();

        lexicons.load_full_pos(&binary).unwrap();

        assert_eq!(lexicons.materialized_entries.len(), materialized_before);
        assert!(lexicons.lookup("없는표제어").is_empty());
        assert!(lexicons.lookup("대규모사전").iter().any(|analysis| {
            analysis.source == AnalysisSource::FullPosLexicon
                && analysis.fine_pos == FinePos::CommonNoun
        }));
    }

    #[test]
    fn enriched_predicates_suppress_the_same_full_pos_coarse_pos() {
        let full_data = LexiconData {
            predicates: vec![
                kfind_data::PredicateRecord {
                    lemma: "가르다".to_owned(),
                    pos: DataFinePos::Vv,
                    alternation: kfind_data::DataAlternation::Regular,
                    flags: BTreeSet::new(),
                    overrides: Vec::new(),
                    derivations: Vec::new(),
                },
                kfind_data::PredicateRecord {
                    lemma: "가르다".to_owned(),
                    pos: DataFinePos::Vx,
                    alternation: kfind_data::DataAlternation::Regular,
                    flags: BTreeSet::new(),
                    overrides: Vec::new(),
                    derivations: Vec::new(),
                },
                kfind_data::PredicateRecord {
                    lemma: "가르다".to_owned(),
                    pos: DataFinePos::Va,
                    alternation: kfind_data::DataAlternation::Regular,
                    flags: BTreeSet::new(),
                    overrides: Vec::new(),
                    derivations: Vec::new(),
                },
            ],
            ..LexiconData::default()
        };
        let binary = encode_pos_lexicon(&collect_pos_entries(&full_data)).unwrap();
        let mut lexicons = Lexicons::embedded_with(Some(&binary), None).unwrap();
        lexicons
            .load_enriched_predicates(
                "fixture.tsv",
                "lemma\tpos\talternation\tflags\toverrides\n가르다\tVV\tReuDoubleL\t\t\n",
            )
            .unwrap();

        let analyses = lexicons.lookup("가르다");
        assert!(analyses.iter().any(|analysis| {
            analysis.source == AnalysisSource::EnrichedLexicon && analysis.fine_pos == FinePos::Verb
        }));
        assert!(analyses.iter().any(|analysis| {
            analysis.source == AnalysisSource::FullPosLexicon
                && analysis.fine_pos == FinePos::Adjective
        }));
        assert!(!analyses.iter().any(|analysis| {
            analysis.source == AnalysisSource::FullPosLexicon
                && matches!(analysis.fine_pos, FinePos::Verb | FinePos::AuxiliaryVerb)
        }));
    }

    #[test]
    fn enriched_predicates_are_validated_against_runtime_rules() {
        let mut lexicons = Lexicons::embedded().unwrap();
        let error = lexicons
            .load_enriched_predicates(
                "fixture.tsv",
                "lemma\tpos\talternation\tflags\toverrides\n가르다\tVV\tReo\tEU_DROP\t\n",
            )
            .unwrap_err();

        assert_eq!(error.location.source, "fixture.tsv");
    }
}
