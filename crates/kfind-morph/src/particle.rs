//! Nominal particle allomorphs and bounded particle-chain verification.

use std::sync::Arc;

use kfind_data::{ParticleRuleRole, ParticleSelection, ParticleTransitionRule};

use crate::hangul::{JONG_RIEUL, decompose_syllable};
use crate::{Judgment, RuleId, Uncertainty};

const CONTRACTED_CASE_TOPICS: &[(&str, &str, &str)] = &[
    ("까진", "까지", "particle.limit.ggaji"),
    ("부턴", "부터", "particle.from"),
    ("에겐", "에게", "particle.dative"),
    ("한텐", "한테", "particle.dative"),
    ("껜", "께", "particle.dative"),
    ("엔", "에", "particle.locative"),
    ("에선", "에서", "particle.source"),
    ("선", "서", "particle.source"),
    ("보단", "보다", "particle.comparison.boda"),
    ("으론", "으로", "particle.direction"),
    ("론", "로", "particle.direction"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParticleKind {
    Catalog,
    Topic,
    Subject,
    HonorificSubject,
    Object,
    Comitative,
    InformalComitative,
    Connector,
    Instrumental,
    Dative,
    Locative,
    Source,
    Possessive,
    Additive,
    Restrictive,
    Limit,
    StartingPoint,
    Even,
    Similarity,
    Conformance,
    Distributive,
    Extent,
    Exclusion,
    Comparison,
    Contrast,
    Alternative,
    Concessive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParticleRole {
    Case,
    Auxiliary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FinalCondition {
    Any,
    Vowel,
    Consonant,
    VowelOrRieul,
    ConsonantExceptRieul,
}

impl FinalCondition {
    pub fn judge(self, previous: char) -> Judgment<Self> {
        if self == Self::Any {
            return Judgment::Satisfied(self);
        }
        let Some(last) = decompose_syllable(previous) else {
            return Judgment::Undetermined(Uncertainty::UnknownPronunciation);
        };
        let accepted = match self {
            Self::Any => true,
            Self::Vowel => last.jongseong == 0,
            Self::Consonant => last.jongseong != 0,
            Self::VowelOrRieul => matches!(last.jongseong, 0 | JONG_RIEUL),
            Self::ConsonantExceptRieul => !matches!(last.jongseong, 0 | JONG_RIEUL),
        };
        if accepted {
            Judgment::Satisfied(self)
        } else {
            Judgment::Violated(self)
        }
    }

    #[must_use]
    pub fn accepts(self, previous: char) -> bool {
        matches!(self.judge(previous), Judgment::Satisfied(_))
    }
}

/// Finds the last letter or digit of a written host immediately before a direct particle.
#[doc(hidden)]
#[must_use]
pub fn written_particle_host_end(mut left: &str) -> Option<char> {
    while let Some(closing) = left.chars().next_back() {
        let opening = match closing {
            ')' => '(',
            ']' => '[',
            '}' => '{',
            '”' => '“',
            '’' => '‘',
            '」' => '「',
            '』' => '『',
            '"' | '\'' => closing,
            '+' | '#' | '_' => {
                return left
                    .trim_end_matches(['+', '#', '_'])
                    .chars()
                    .next_back()
                    .filter(char::is_ascii_alphanumeric);
            }
            _ => return closing.is_alphanumeric().then_some(closing),
        };
        let before = &left[..left.len() - closing.len_utf8()];
        let mut nested = 0;
        let (start, _) = before.char_indices().rev().find(|&(_, ch)| {
            if ch == opening {
                if nested == 0 {
                    return true;
                }
                nested -= 1;
            } else if ch == closing {
                nested += 1;
            }
            false
        })?;
        left = before[start + opening.len_utf8()..].trim_end();
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleAllomorph {
    pub kind: ParticleKind,
    pub role: ParticleRole,
    pub surface: Box<str>,
    pub condition: FinalCondition,
    pub rule_id: RuleId,
}

impl ParticleAllomorph {
    /// 부사격 조사 뒤 강조와 체언 바로 뒤 주격은 표면형을 공유한다.
    #[must_use]
    pub fn can_start_chain(&self) -> bool {
        self.rule_id.as_str() != "particle.emphasis"
    }

    #[must_use]
    pub fn new(
        kind: ParticleKind,
        role: ParticleRole,
        surface: impl Into<Box<str>>,
        condition: FinalCondition,
        rule_id: impl Into<RuleId>,
    ) -> Self {
        Self {
            kind,
            role,
            surface: surface.into(),
            condition,
            rule_id: rule_id.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleTransition {
    pub rule_id: RuleId,
    pub next: Box<[RuleId]>,
}

impl ParticleTransition {
    #[must_use]
    pub fn new(rule_id: impl Into<RuleId>, next: impl Into<Box<[RuleId]>>) -> Self {
        Self {
            rule_id: rule_id.into(),
            next: next.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleChainModel {
    pub allomorphs: Arc<[ParticleAllomorph]>,
    pub transitions: Arc<[ParticleTransition]>,
    pub allow_plural: bool,
    pub max_rules: usize,
}

impl ParticleChainModel {
    #[must_use]
    pub fn with_graph(
        allomorphs: Arc<[ParticleAllomorph]>,
        transitions: Arc<[ParticleTransition]>,
    ) -> Self {
        Self {
            allomorphs,
            transitions,
            allow_plural: true,
            max_rules: 4,
        }
    }
}

impl Default for ParticleChainModel {
    fn default() -> Self {
        static MODEL: std::sync::LazyLock<ParticleChainModel> = std::sync::LazyLock::new(|| {
            let rules = &crate::EMBEDDED_RULES
                .as_ref()
                .expect("validated embedded rules")
                .particles;
            let mut allomorphs = Vec::new();
            for rule in rules {
                // 나열 상대항이 필요한 접속 조사는 어절 하나의 조사 연쇄에 속하지 않는다.
                if rule.id == "particle.connector-ni" {
                    continue;
                }
                let role = match rule.role {
                    ParticleRuleRole::Plural => continue,
                    ParticleRuleRole::Case => ParticleRole::Case,
                    ParticleRuleRole::Auxiliary => ParticleRole::Auxiliary,
                };
                let kind = particle_kind(&rule.id);
                for (index, surface) in rule.forms.iter().enumerate() {
                    let condition = match (rule.selection, index) {
                        (ParticleSelection::Literal, _) => FinalCondition::Any,
                        (ParticleSelection::FinalPair, 0) => FinalCondition::Consonant,
                        (ParticleSelection::FinalPair, _) => FinalCondition::Vowel,
                        (ParticleSelection::EuroRo, 0) => FinalCondition::ConsonantExceptRieul,
                        (ParticleSelection::EuroRo, _) => FinalCondition::VowelOrRieul,
                    };
                    allomorphs.push(ParticleAllomorph::new(
                        kind,
                        role,
                        surface.clone(),
                        condition,
                        RuleId::from_static(&rule.id),
                    ));
                }
            }
            let transitions = rules
                .iter()
                .map(|rule| {
                    ParticleTransition::new(
                        RuleId::from_static(&rule.id),
                        rule.next
                            .iter()
                            .map(|id| RuleId::from_static(id))
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    )
                })
                .collect::<Vec<_>>();
            ParticleChainModel::with_graph(allomorphs.into(), transitions.into())
        });
        MODEL.clone()
    }
}

fn particle_kind(id: &str) -> ParticleKind {
    use ParticleKind::*;
    match id {
        "particle.subject" => Subject,
        "particle.subject.honorific" => HonorificSubject,
        "particle.object" => Object,
        "particle.topic" | "particle.topic.iran-ran" => Topic,
        "particle.comitative" => Comitative,
        "particle.comitative.irang-rang" | "particle.comitative.hago" => InformalComitative,
        "particle.connector-myeon" => Connector,
        "particle.direction" | "particle.capacity.roseo" | "particle.instrument.rosseo" => {
            Instrumental
        }
        "particle.dative" | "particle.dative.deoreo" | "particle.dative.bogo" => Dative,
        "particle.locative" | "particle.locative.edaga" => Locative,
        "particle.source" | "particle.source.egeseo" | "particle.source.hanteseo" => Source,
        "particle.genitive" => Possessive,
        "particle.additive" => Additive,
        "particle.only" | "particle.restrictive.ppun" => Restrictive,
        "particle.limit.ggaji" | "particle.limit.torok" => Limit,
        "particle.from" => StartingPoint,
        "particle.even.jocha" | "particle.even.majeo" => Even,
        "particle.similarity.gachi" | "particle.similarity.cheoreom" => Similarity,
        "particle.conformance.daero" => Conformance,
        "particle.distributive.mada" => Distributive,
        "particle.extent.mankeum" => Extent,
        "particle.exclusive.bakke" => Exclusion,
        "particle.comparison.boda" => Comparison,
        "particle.contrast.keonyeong" => Contrast,
        "particle.alternative.ina-na"
        | "particle.alternative.ideun-deun"
        | "particle.alternative.ideunji-deunji" => Alternative,
        "particle.concessive.irado-rado" | "particle.concessive.inama-nama" => Concessive,
        _ => Catalog,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleMatch {
    /// Byte offset of the verified token end in `core + following`.
    pub token_end: usize,
    /// Number of bytes consumed from `following`.
    pub consumed_bytes: usize,
    pub rule_path: Vec<RuleId>,
}

#[derive(Debug, Clone)]
pub struct ParticleVerifier {
    model: ParticleChainModel,
    non_ascii_initials_only: bool,
    initials: u64,
}

impl Default for ParticleVerifier {
    fn default() -> Self {
        Self::new(ParticleChainModel::default())
    }
}

impl ParticleVerifier {
    #[must_use]
    pub fn new(model: ParticleChainModel) -> Self {
        let mut initials = 0;
        let mut non_ascii_initials_only = true;
        for form in &*model.allomorphs {
            let Some(first) = form.surface.chars().next() else {
                initials = u64::MAX;
                non_ascii_initials_only = false;
                break;
            };
            non_ascii_initials_only &= !first.is_ascii();
            initials |= Self::initial_bit(first);
        }
        Self {
            model,
            non_ascii_initials_only,
            initials,
        }
    }

    // 곱셈 해시의 상위 6비트로 첫 글자를 분류한다. 충돌은 실제 이형태 검사에서 구분한다.
    fn initial_bit(first: char) -> u64 {
        1 << (u32::from(first).wrapping_mul(0x9e37_79b9) >> 26)
    }

    #[must_use]
    fn may_start_allomorph(&self, remaining: &str) -> bool {
        if self.non_ascii_initials_only && remaining.as_bytes().first().is_some_and(u8::is_ascii) {
            return false;
        }
        remaining
            .chars()
            .next()
            .is_none_or(|first| self.initials & Self::initial_bit(first) != 0)
    }

    #[must_use]
    pub fn model(&self) -> &ParticleChainModel {
        &self.model
    }

    /// 조사 결합 조건을 적용하기 전에 등록된 이형태 중 접두어가 일치하는 것만 검사한다.
    pub fn has_prefix_matching(
        &self,
        remaining: &str,
        accepts: impl Fn(&ParticleAllomorph) -> bool,
    ) -> bool {
        self.may_start_allomorph(remaining)
            && self
                .model
                .allomorphs
                .iter()
                .any(|form| remaining.starts_with(form.surface.as_ref()) && accepts(form))
    }

    /// Returns the longest grammatical particle-chain prefix after `core`.
    #[must_use]
    pub fn verify_prefix(&self, core: &str, following: &str) -> ParticleMatch {
        self.verify_prefix_for_host(core, following, true, None)
    }

    /// Admits shortened source combinations when the caller verifies the nominal host.
    #[must_use]
    pub fn verify_structural_nominal_prefix(
        &self,
        core: &str,
        following: &str,
        verifies_short_source_host: impl Fn() -> bool,
    ) -> ParticleMatch {
        self.verify_prefix_for_host(core, following, true, Some(&verifies_short_source_host))
    }

    /// Returns the prefix before a final contracted case and topic pair.
    #[must_use]
    pub fn before_contracted_case_topic<'a>(prefix: &'a str, rules: &[RuleId]) -> Option<&'a str> {
        let [.., case, topic] = rules else {
            return None;
        };
        if topic.as_str() != "particle.topic" {
            return None;
        }
        CONTRACTED_CASE_TOPICS
            .iter()
            .find_map(|(short, full, rule)| {
                if case.as_str() != *rule || !prefix.ends_with(short) {
                    return None;
                }
                let unchanged = short
                    .chars()
                    .zip(full.chars())
                    .take_while(|(short, full)| short == full)
                    .map(|(character, _)| character.len_utf8())
                    .sum::<usize>();
                prefix.get(..prefix.len() - short.len() + unchanged)
            })
    }

    /// Returns the longest particle prefix after a non-nominal host.
    #[must_use]
    pub fn verify_non_nominal_prefix(&self, core: &str, following: &str) -> ParticleMatch {
        self.verify_prefix_for_host(core, following, false, None)
    }

    fn verify_prefix_for_host(
        &self,
        core: &str,
        following: &str,
        nominal_host: bool,
        verifies_short_source_host: Option<&dyn Fn() -> bool>,
    ) -> ParticleMatch {
        let mut consumed = 0;
        let mut rule_path = Vec::new();
        let mut previous = core.chars().next_back();
        let mut previous_rule = None;
        let mut first_particle = true;
        let mut previous_was_nominal_initial = false;
        let plural;

        if self.model.allow_plural && self.model.max_rules > 0 && following.starts_with('들') {
            consumed += '들'.len_utf8();
            previous = Some('들');
            plural = RuleId::from_static("particle.plural");
            rule_path.push(plural.clone());
            previous_rule = Some(&plural);
        }

        while consumed < following.len() && rule_path.len() < self.model.max_rules {
            let remaining = &following[consumed..];
            if nominal_host
                && rule_path.len() + 2 <= self.model.max_rules
                && let Some(&(short, full, rule)) =
                    CONTRACTED_CASE_TOPICS.iter().find(|(short, _, _)| {
                        remaining.starts_with(short)
                            && (*short != "선"
                                || verifies_short_source_host.is_some_and(|verify| verify()))
                    })
                && let Some(case) =
                    self.longest_match(full, previous, previous_rule, previous_was_nominal_initial)
                && case.rule_id.as_str() == rule
                && case.surface.as_ref() == full
                && let Some(topic) = self.longest_match(
                    "는",
                    full.chars().next_back(),
                    Some(if first_particle {
                        self.nominal_initial_rule(&case.rule_id)
                    } else {
                        &case.rule_id
                    }),
                    false,
                )
                && topic.rule_id.as_str() == "particle.topic"
            {
                consumed += short.len();
                rule_path.push(case.rule_id.clone());
                rule_path.push(topic.rule_id.clone());
                previous = short.chars().next_back();
                previous_rule = Some(&topic.rule_id);
                previous_was_nominal_initial = false;
                first_particle = false;
                continue;
            }
            let Some(particle) = self.longest_match(
                remaining,
                previous,
                previous_rule,
                previous_was_nominal_initial,
            ) else {
                break;
            };
            // 축약형 ‘서’ 뒤의 강조는 ‘선’과 마찬가지로 체언 경계를
            // 확인한 경로에서만 승인한다. 표면형만으로는 주격과 겹친다.
            if particle.rule_id.as_str() == "particle.emphasis"
                && following[..consumed] == *"서"
                && !verifies_short_source_host.is_some_and(|verify| verify())
            {
                break;
            }
            consumed += particle.surface.len();
            previous = particle.surface.chars().next_back();
            rule_path.push(particle.rule_id.clone());
            previous_rule = Some(&particle.rule_id);
            previous_was_nominal_initial = nominal_host && first_particle;
            first_particle = false;
        }

        ParticleMatch {
            token_end: core.len() + consumed,
            consumed_bytes: consumed,
            rule_path,
        }
    }

    /// Verifies that all of `following` is one bounded plural/particle chain.
    #[must_use]
    pub fn verify_exact(&self, core: &str, following: &str) -> Option<ParticleMatch> {
        let matched = self.verify_prefix(core, following);
        (matched.consumed_bytes == following.len()).then_some(matched)
    }

    pub(crate) fn has_initial_case_crossing(
        &self,
        core: &str,
        following: &str,
        offset: usize,
    ) -> bool {
        self.longest_match(following, core.chars().next_back(), None, false)
            .is_some_and(|first| {
                first.role == ParticleRole::Case
                    && 0 < offset
                    && offset < first.surface.len()
                    && self
                        .verify_exact(core, following)
                        .is_some_and(|matched| matched.rule_path.first() == Some(&first.rule_id))
            })
    }

    pub(crate) fn violates_single_allomorph(&self, core: &str, following: &str) -> bool {
        matches!(
            self.judge_single_allomorph(core, following),
            Judgment::Violated(_)
        )
    }

    /// The iterator retains all readings of the claimed marker. A violation
    /// requires every reading to conflict with the same host.
    pub fn judge_single_allomorph<'a>(
        &'a self,
        core: &str,
        following: &'a str,
    ) -> Judgment<impl Iterator<Item = &'a ParticleAllomorph> + 'a> {
        let (Some(previous), Some(marker)) = (core.chars().next_back(), following.chars().next())
        else {
            return Judgment::Undetermined(Uncertainty::InsufficientSpan);
        };
        if decompose_syllable(previous).is_none() {
            return Judgment::Undetermined(Uncertainty::UnknownPronunciation);
        }
        if following.len() != marker.len_utf8()
            || (self.model.allow_plural && following == "들")
            || CONTRACTED_CASE_TOPICS
                .iter()
                .any(|(short, _, _)| *short == following)
        {
            return Judgment::Undetermined(Uncertainty::MissingContext);
        }
        if decompose_syllable(marker).is_none() {
            return Judgment::Undetermined(Uncertainty::UnsupportedRule);
        }
        let mut forms = self
            .model
            .allomorphs
            .iter()
            .filter(move |form| form.surface.as_ref() == following);
        let Some(first) = forms.next() else {
            return Judgment::Undetermined(Uncertainty::UnsupportedRule);
        };
        let readings = std::iter::once(first).chain(forms);
        if readings
            .clone()
            .any(|form| form.condition.accepts(previous))
        {
            Judgment::Satisfied(readings)
        } else {
            Judgment::Violated(readings)
        }
    }

    #[doc(hidden)]
    pub fn conflicting_allomorphs<'a>(
        &'a self,
        core: &str,
        following: &'a str,
    ) -> Option<impl Iterator<Item = &'a ParticleAllomorph> + 'a> {
        match self.judge_single_allomorph(core, following) {
            Judgment::Violated(forms) => Some(forms),
            _ => None,
        }
    }

    /// Verifies a non-empty particle chain whose every rule is auxiliary.
    #[must_use]
    pub fn verify_auxiliary_exact(&self, core: &str, following: &str) -> Option<ParticleMatch> {
        let matched = self.verify_non_nominal_prefix(core, following);
        (matched.consumed_bytes == following.len()
            && !matched.rule_path.is_empty()
            && matched.rule_path.iter().all(|rule| {
                self.model.allomorphs.iter().any(|allomorph| {
                    allomorph.rule_id == *rule && allomorph.role == ParticleRole::Auxiliary
                })
            }))
        .then_some(matched)
    }

    fn nominal_initial_rule<'a>(&'a self, rule: &'a RuleId) -> &'a RuleId {
        self.model
            .transitions
            .iter()
            .find(|transition| {
                transition
                    .rule_id
                    .as_str()
                    .strip_suffix(ParticleTransitionRule::NOMINAL_INITIAL_SUFFIX)
                    == Some(rule.as_str())
            })
            .map_or(rule, |transition| &transition.rule_id)
    }

    fn longest_match(
        &self,
        remaining: &str,
        previous: Option<char>,
        previous_rule: Option<&RuleId>,
        previous_was_nominal_initial: bool,
    ) -> Option<&ParticleAllomorph> {
        let previous = previous?;
        if !self.may_start_allomorph(remaining) {
            return None;
        }
        // 길이가 같으면 뒤에 등록된 규칙이 우선한다. 남은 입력을 모두 쓴 후보보다
        // 긴 일치는 없으므로 이때는 앞선 규칙을 더 찾지 않는다.
        let mut longest: Option<&ParticleAllomorph> = None;
        for form in self.model.allomorphs.iter().rev() {
            if longest.is_some_and(|best| form.surface.len() <= best.surface.len())
                || !remaining.starts_with(form.surface.as_ref())
                || !form.condition.accepts(previous)
            {
                continue;
            }
            let prior = if previous_was_nominal_initial {
                previous_rule.map(|rule| self.nominal_initial_rule(rule))
            } else {
                previous_rule
            };
            if !self.transition_allows(prior, form) {
                continue;
            }
            if form.surface.len() == remaining.len() {
                return Some(form);
            }
            longest = Some(form);
        }
        longest
    }

    fn transition_allows(&self, previous: Option<&RuleId>, next: &ParticleAllomorph) -> bool {
        let Some(previous) = previous else {
            return next.can_start_chain();
        };
        self.model
            .transitions
            .iter()
            .find(|transition| transition.rule_id == *previous)
            .is_some_and(|transition| transition.next.contains(&next.rule_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_emphasis_keeps_subject_conditions_separate() {
        let verifier = ParticleVerifier::default();
        for (head, tail, source) in [
            ("교실", "에서", "particle.source"),
            ("친구", "에게서", "particle.source.egeseo"),
            ("아이", "한테서", "particle.source.hanteseo"),
        ] {
            let matched = verifier.verify_prefix(head, &format!("{tail}가 아니라"));
            assert_eq!(matched.consumed_bytes, tail.len() + "가".len());
            assert_eq!(
                matched.rule_path,
                [RuleId::from(source), RuleId::from("particle.emphasis")]
            );
            assert_eq!(
                verifier
                    .verify_prefix(head, &format!("{tail}이"))
                    .consumed_bytes,
                tail.len()
            );
        }
        for verified in [false, true] {
            let matched =
                verifier.verify_structural_nominal_prefix("여기", "서가", || verified);
            assert_eq!(
                matched.consumed_bytes,
                if verified {
                    "서가".len()
                } else {
                    "서".len()
                }
            );
        }
        assert!(verifier.verify_exact("문", "서가").is_none());
        for (head, tail) in [("집", "이"), ("학교", "가")] {
            assert_eq!(
                verifier.verify_prefix(head, tail).rule_path,
                [RuleId::from("particle.subject")]
            );
        }
        assert_eq!(verifier.verify_prefix("집", "가").consumed_bytes, 0);
    }

    #[test]
    fn prefix_filter_preserves_surface_and_rule_checks() {
        let verifier = ParticleVerifier::default();
        for form in &*verifier.model().allomorphs {
            let following = format!("{} 뒤", form.surface);
            assert!(verifier.has_prefix_matching(&following, |item| std::ptr::eq(item, form)));
            assert!(!verifier.has_prefix_matching(&following, |_| false));
        }
        let make = |surface: &str| {
            let marker = ParticleAllomorph::new(
                ParticleKind::Topic,
                ParticleRole::Auxiliary,
                surface,
                FinalCondition::Any,
                "marker",
            );
            ParticleVerifier::new(ParticleChainModel::with_graph(
                Arc::from([marker]),
                Arc::from([]),
            ))
        };
        // 같은 비트를 가진 글자도 표면형이 다르면 일치하지 않는다.
        let custom = make("들어");
        let other = ('가'..='힣')
            .find(|&ch| {
                ch != '들'
                    && ParticleVerifier::initial_bit(ch) == ParticleVerifier::initial_bit('들')
            })
            .unwrap()
            .to_string();
        assert!(custom.may_start_allomorph(&other));
        assert!(!custom.has_prefix_matching(&other, |_| true));
        assert!(!custom.has_prefix_matching("들", |_| true));
        assert!(custom.has_prefix_matching("들어가", |_| true));
        assert!(make(".").has_prefix_matching(". 다음", |_| true));
        assert!(make("").has_prefix_matching("문장", |_| true));
    }

    #[test]
    fn particle_initials_follow_the_supplied_model() {
        let standard = ParticleVerifier::default();
        assert!(standard.non_ascii_initials_only);
        assert_eq!(standard.verify_prefix("길", ". 다음").consumed_bytes, 0);
        assert_eq!(
            standard.verify_prefix("길", "로. 다음").consumed_bytes,
            "로".len()
        );
        let marker = ParticleAllomorph::new(
            ParticleKind::Topic,
            ParticleRole::Auxiliary,
            ".",
            FinalCondition::Any,
            "marker",
        );
        let custom = ParticleVerifier::new(ParticleChainModel::with_graph(
            Arc::from([marker]),
            Arc::from([]),
        ));
        assert_eq!(
            custom.verify_prefix("길", ". 다음").rule_path,
            [RuleId::from("marker")]
        );
    }

    #[test]
    fn embedded_particle_paths_borrow_their_rule_names() {
        let verifier = ParticleVerifier::default();
        for suffix in ["들", "하고", "에게는", "이랑", "들도"] {
            let matched = verifier.verify_exact("학생", suffix).unwrap();
            assert!(!matched.rule_path.is_empty());
            assert!(
                matched
                    .rule_path
                    .iter()
                    .all(|rule| rule.owned_capacity() == 0)
            );
        }
    }

    #[test]
    fn longest_particle_prefers_the_last_eligible_tie() {
        let form = |text: &str, condition, name: &str| {
            ParticleAllomorph::new(
                ParticleKind::Topic,
                ParticleRole::Auxiliary,
                text,
                condition,
                name,
            )
        };
        let verifier = ParticleVerifier::new(ParticleChainModel::with_graph(
            Arc::from([
                form("라도", FinalCondition::Any, "first"),
                form("라도", FinalCondition::Any, "last"),
                form("라", FinalCondition::Any, "short"),
                form("라도", FinalCondition::Consonant, "consonant"),
            ]),
            Arc::from([]),
        ));
        for text in ["라도", "라도."] {
            let matched = verifier.verify_prefix("학교", text);
            assert_eq!(matched.rule_path, [RuleId::from("last")]);
            assert_eq!(matched.consumed_bytes, "라도".len());
            assert_eq!(
                verifier.verify_prefix("책", text).rule_path,
                [RuleId::from("consonant")]
            );
        }
    }

    #[test]
    fn single_marker_proof_preserves_the_rule_and_reason_for_deferral() {
        let verifier = ParticleVerifier::default();
        for (host, marker, reason) in [
            ("", "가", Uncertainty::InsufficientSpan),
            ("AI", "가", Uncertainty::UnknownPronunciation),
            ("학교", "을도", Uncertainty::MissingContext),
            ("학교", "들", Uncertainty::MissingContext),
            ("학교", "엔", Uncertainty::MissingContext),
            ("학교", "힣", Uncertainty::UnsupportedRule),
        ] {
            assert!(
                matches!(verifier.judge_single_allomorph(host, marker), Judgment::Undetermined(actual) if actual == reason)
            );
        }
        for (open, closed) in [("학교", "책"), ("바다", "길")] {
            let Judgment::Satisfied(mut valid) = verifier.judge_single_allomorph(open, "든")
            else {
                panic!("{open}")
            };
            let Judgment::Violated(mut invalid) = verifier.judge_single_allomorph(closed, "든")
            else {
                panic!("{closed}")
            };
            let form = valid.next().unwrap();
            assert_eq!(form.rule_id.as_str(), "particle.alternative.ideun-deun");
            assert_eq!(invalid.next(), Some(form));
        }
    }

    #[test]
    fn one_licensed_reading_prevents_an_allomorph_conflict() {
        let mut verifier = ParticleVerifier::default();
        let mut forms = verifier.model.allomorphs.to_vec();
        let mut alternative = verifier
            .conflicting_allomorphs("학교", "을")
            .unwrap()
            .next()
            .unwrap()
            .clone();
        alternative.condition = FinalCondition::Vowel;
        forms.push(alternative);
        verifier.model.allomorphs = forms.into();
        for (host, tail) in [("학교", "을"), ("책", "을"), ("학교", "을도"), ("집", "엔")]
        {
            assert!(!verifier.violates_single_allomorph(host, tail));
        }
    }

    #[test]
    fn verifies_plural_and_bounded_particle_chains() {
        let verifier = ParticleVerifier::default();
        for suffix in ["", "들", "는", "들에게", "들로부터"] {
            assert!(
                verifier.verify_exact("사용자", suffix).is_some(),
                "rejected 사용자{suffix}"
            );
        }
    }

    #[test]
    fn contracted_locative_topic_consumes_one_syllable_and_two_transitions() {
        let mut verifier = ParticleVerifier::default();
        let matched = verifier
            .verify_exact("학교", "엔")
            .expect("the locative accepts the topic particle");
        assert_eq!(
            matched.rule_path,
            verifier.verify_prefix("학교", "에는").rule_path
        );
        assert_eq!(matched.consumed_bytes, '엔'.len_utf8());
        verifier.model.max_rules = 1;
        assert!(verifier.verify_exact("학교", "엔").is_none());
    }

    #[test]
    fn choice_follows_the_final_vowel_of_the_source_marker() {
        let verifier = ParticleVerifier::default();
        for marker in ["에게서", "한테서", "부터"] {
            for tail in ["든", "든지"] {
                let text = format!("{marker}{tail}");
                let found = verifier.verify_exact("사람", &text).unwrap();
                assert_eq!(found.rule_path.len(), 2);
                assert!(
                    verifier
                        .verify_exact("사람", &format!("{marker}이{tail}"))
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn contracted_limit_and_start_preserve_licensed_topic_transitions() {
        let verifier = ParticleVerifier::default();
        for (noun, short, full) in [
            ("대박", "까진", "까지는"),
            ("오늘", "까진", "까지는"),
            ("내일", "부턴", "부터는"),
            ("학생", "들까진", "들까지는"),
            ("학교", "에서부턴", "에서부터는"),
            ("학교", "까진커녕", "까지는커녕"),
            ("오늘", "부턴커녕", "부터는커녕"),
            ("학생", "들까진커녕", "들까지는커녕"),
            ("학교", "에서부턴커녕", "에서부터는커녕"),
        ] {
            let matched = verifier.verify_exact(noun, short).expect(short);
            assert_eq!(matched.consumed_bytes, short.len());
            assert_eq!(
                matched.rule_path,
                verifier.verify_exact(noun, full).expect(full).rule_path
            );
        }
        for (tail, prefix) in [
            ("까진을", "까진"),
            ("부턴이", "부턴"),
            ("들에서부턴커녕", "들에서부턴"),
        ] {
            assert_eq!(
                verifier.verify_prefix("학교", tail).consumed_bytes,
                prefix.len()
            );
            assert!(verifier.verify_exact("학교", tail).is_none());
        }
        for tail in ["의까진", "까진는"] {
            assert!(verifier.verify_exact("학교", tail).is_none(), "{tail}");
        }
    }

    #[test]
    fn contracts_topic_after_either_source_allomorph() {
        let verifier = ParticleVerifier::default();
        for (contracted, expanded) in [("에선", "에서는"), ("선", "서는")] {
            let matched = verifier.verify_structural_nominal_prefix("학교", contracted, || true);
            let uncontracted = verifier.verify_exact("학교", expanded).expect(expanded);
            assert_eq!(matched.rule_path, uncontracted.rule_path);
            assert_eq!(matched.consumed_bytes, contracted.len());
        }
        assert_eq!(verifier.verify_prefix("학교", "선").consumed_bytes, 0);
        assert_eq!(
            verifier
                .verify_structural_nominal_prefix("학교", "들선", || true)
                .consumed_bytes,
            "들선".len(),
        );
    }

    #[test]
    fn contracted_directional_topics_preserve_the_particle_allomorph() {
        let verifier = ParticleVerifier::default();
        for (host, short, full) in [
            ("차", "론", "로는"),
            ("길", "론", "로는"),
            ("집", "으론", "으로는"),
        ] {
            let contraction = verifier.verify_exact(host, short).expect(short);
            let expansion = verifier.verify_exact(host, full).expect(full);
            assert_eq!(contraction.rule_path, expansion.rule_path);
            assert_eq!(contraction.consumed_bytes, short.len());
        }
        for (host, suffix) in [("차", "으론"), ("길", "으론"), ("집", "론")] {
            assert!(
                verifier.verify_exact(host, suffix).is_none(),
                "{host}{suffix}"
            );
        }
    }

    #[test]
    fn applies_allomorphs_to_the_immediately_preceding_syllable() {
        let verifier = ParticleVerifier::default();
        for (core, suffix) in [
            ("집", "은"),
            ("바다", "는"),
            ("집", "이"),
            ("바다", "가"),
            ("집", "을"),
            ("바다", "를"),
            ("집", "과"),
            ("바다", "와"),
        ] {
            assert!(
                verifier.verify_exact(core, suffix).is_some(),
                "rejected {core}{suffix}"
            );
        }
    }

    #[test]
    fn extent_and_limit_select_the_next_marker_from_their_own_final_sound() {
        let verifier = ParticleVerifier::default();
        for core in ["집", "학교"] {
            for suffix in [
                "까지가",
                "까지를",
                "까지도",
                "만큼이나",
                "만큼의",
                "만큼이라도",
            ] {
                let found = verifier.verify_exact(core, suffix).unwrap();
                assert_eq!(found.rule_path.len(), 2, "{core}{suffix}");
            }
            // 잘못된 이형태와 선행 격조사가 있는 연쇄는 전체 일치할 수 없다.
            for suffix in [
                "까지이",
                "까지을",
                "만큼나",
                "만큼라도",
                "을까지를",
                "를까지를",
            ] {
                assert!(
                    verifier.verify_exact(core, suffix).is_none(),
                    "{core}{suffix}"
                );
            }
        }
    }

    #[test]
    fn topic_does_not_stack_on_subject_object_or_genitive_markers() {
        let verifier = ParticleVerifier::default();
        for suffix in ["이는", "을은", "의는"] {
            assert!(verifier.verify_exact("집", suffix).is_none(), "집{suffix}");
        }
        for suffix in ["가는", "를은"] {
            assert!(
                verifier.verify_exact("바다", suffix).is_none(),
                "바다{suffix}"
            );
        }
        for (core, suffix) in [("선생님", "께서는"), ("학교", "에서는"), ("길", "로는")]
        {
            assert!(
                verifier.verify_exact(core, suffix).is_some(),
                "{core}{suffix}"
            );
        }
    }

    #[test]
    fn rieul_final_selects_ro_instead_of_euro() {
        let verifier = ParticleVerifier::default();
        assert!(verifier.verify_exact("길", "로").is_some());
        assert!(verifier.verify_exact("집", "으로").is_some());
        assert!(verifier.verify_exact("바다", "로").is_some());
        assert!(verifier.verify_exact("학생", "으로서").is_some());
        assert!(verifier.verify_exact("학교", "로써").is_some());
        assert!(verifier.verify_exact("서울", "로서").is_some());
        assert!(verifier.verify_exact("길", "길으로").is_none());
        assert!(verifier.verify_exact("길", "으로").is_none());
        assert!(verifier.verify_exact("집", "로").is_none());
        assert!(verifier.verify_exact("학생", "로서").is_none());
        assert!(verifier.verify_exact("학교", "으로써").is_none());
        assert!(verifier.verify_exact("서울", "으로서").is_none());
    }

    #[test]
    fn connector_myeon_obeys_the_host_final_and_stays_terminal() {
        let verifier = ParticleVerifier::new(ParticleChainModel {
            transitions: Arc::from([ParticleTransition::new(
                "particle.connector-myeon",
                Vec::<RuleId>::new().into_boxed_slice(),
            )]),
            ..ParticleChainModel::default()
        });
        assert!(verifier.verify_exact("백", "이면").is_some());
        assert!(verifier.verify_exact("공부", "면").is_some());
        assert!(verifier.verify_exact("백", "면").is_none());
        assert!(verifier.verify_exact("공부", "이면").is_none());
        assert!(verifier.verify_exact("백", "이면도").is_none());
    }

    #[test]
    fn follows_particle_transitions_instead_of_fixed_role_slots() {
        let verifier = ParticleVerifier::default();
        for suffix in [
            "에서는",
            "까지도",
            "까지만",
            "까지는",
            "까지만은",
            "에게까지만",
            "로부터의",
            "에게로",
            "에서부터",
            "에의",
            "조차도",
            "마저도",
            "들로부터의",
        ] {
            assert!(
                verifier.verify_exact("사용자", suffix).is_some(),
                "rejected 사용자{suffix}"
            );
        }
        for suffix in ["는에게", "도까지", "까지도만", "들로부터까지만"] {
            assert!(
                verifier.verify_exact("사용자", suffix).is_none(),
                "accepted 사용자{suffix}"
            );
        }
    }

    #[test]
    fn rejects_additive_after_structural_case() {
        let verifier = ParticleVerifier::default();
        // 의도적으로 문법격 조사 뒤에 보조사 도를 붙인 연쇄는 거부한다.
        for (core, suffix) in [
            ("집", "이도"),
            ("학교", "가도"),
            ("책", "을도"),
            ("나무", "를도"),
            ("사람", "의도"),
        ] {
            assert!(
                verifier.verify_exact(core, suffix).is_none(),
                "{core}{suffix}"
            );
        }
        for (core, suffix) in [
            ("책", "도"),
            ("책", "만을"),
            ("학교", "에서도"),
            ("선생님", "께서도"),
            ("길", "로도"),
        ] {
            assert!(
                verifier.verify_exact(core, suffix).is_some(),
                "{core}{suffix}"
            );
        }
    }

    #[test]
    fn alternatives_use_the_final_sound_of_the_case_particle() {
        let verifier = ParticleVerifier::default();
        for (host, case) in [
            ("쪽", "으로"),
            ("방법", "으로"),
            ("길", "로"),
            ("경로", "로"),
            ("집", "에서"),
            ("학교", "에서"),
            ("학교", "서"),
        ] {
            for tail in ["든", "든지"] {
                assert!(
                    verifier
                        .verify_exact(host, &format!("{case}{tail}"))
                        .is_some()
                );
                // 모음으로 끝난 조사 뒤에 받침용 이형태를 붙이면 두 번째 조사를 거절한다.
                assert!(
                    verifier
                        .verify_exact(host, &format!("{case}이{tail}"))
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn concessive_after_only_uses_the_final_of_the_particle() {
        let verifier = ParticleVerifier::default();
        for (host, prefix) in [("하루", ""), ("교양", ""), ("사람", "들"), ("국내", "에서")]
        {
            let matched = verifier
                .verify_exact(host, &format!("{prefix}만이라도"))
                .expect("만 뒤의 이라도 전체가 보조사다");
            let rules: Vec<_> = matched.rule_path.iter().map(RuleId::as_str).collect();
            assert!(rules.ends_with(&["particle.only", "particle.concessive.irado-rado"]));
            // 앞 체언의 받침과 관계없이 만 뒤의 모음용 이형태는 거절한다.
            assert!(
                verifier
                    .verify_exact(host, &format!("{prefix}만라도"))
                    .is_none()
            );
        }
        let subject = verifier.verify_exact("사람", "만이").unwrap();
        assert_eq!(
            subject.rule_path.last().unwrap().as_str(),
            "particle.subject"
        );
    }

    #[test]
    fn selects_case_after_the_first_nominal_particle_without_changing_its_id() {
        let verifier = ParticleVerifier::default();
        let matched = verifier
            .verify_exact("사람", "들만으로는")
            .expect("plural nominal accepts only before the directional particle");
        let rules = matched
            .rule_path
            .iter()
            .map(RuleId::as_str)
            .collect::<Vec<_>>();
        assert_eq!(
            rules,
            [
                "particle.plural",
                "particle.only",
                "particle.direction",
                "particle.topic"
            ]
        );
        assert!(verifier.verify_exact("책", "으로만으로").is_none());
        assert_eq!(
            verifier
                .verify_non_nominal_prefix("먹고", "만으로")
                .consumed_bytes,
            "만".len()
        );
    }

    #[test]
    fn covers_dictionary_consensus_nominal_particles_and_allomorphs() {
        let verifier = ParticleVerifier::default();
        for suffix in [
            "께서",
            "같이",
            "대로",
            "더러",
            "마다",
            "만큼",
            "밖에",
            "보고",
            "보다",
            "뿐",
            "처럼",
            "커녕",
            "께서는",
            "뿐만",
            "는커녕",
            "들마다",
            "보다도",
        ] {
            assert!(
                verifier.verify_exact("사용자", suffix).is_some(),
                "rejected 사용자{suffix}"
            );
        }
        for (core, suffix) in [
            ("집", "이나"),
            ("바다", "나"),
            ("집", "이나마"),
            ("바다", "나마"),
            ("집", "이라도"),
            ("바다", "라도"),
            ("집", "이랑"),
            ("바다", "랑"),
            ("집", "은커녕"),
            ("바다", "는커녕"),
        ] {
            assert!(
                verifier.verify_exact(core, suffix).is_some(),
                "rejected {core}{suffix}"
            );
        }
        for (core, suffix) in [
            ("집", "나"),
            ("바다", "이나"),
            ("집", "나마"),
            ("바다", "이나마"),
            ("집", "라도"),
            ("바다", "이라도"),
            ("집", "랑"),
            ("바다", "이랑"),
            ("집", "는커녕"),
            ("바다", "은커녕"),
            ("바다", "ㄴ커녕"),
        ] {
            assert!(
                verifier.verify_exact(core, suffix).is_none(),
                "accepted {core}{suffix}"
            );
        }
    }

    #[test]
    fn reports_consumed_bytes_token_end_and_rules() {
        let verifier = ParticleVerifier::default();
        let matched = verifier.verify_prefix("사용자", "들에게, 다음");
        assert_eq!(matched.consumed_bytes, "들에게".len());
        assert_eq!(matched.token_end, "사용자들에게".len());
        assert_eq!(matched.rule_path[0].as_str(), "particle.plural");
        assert_eq!(matched.rule_path[1].as_str(), "particle.dative");
    }

    #[test]
    fn preserves_vocative_and_contracted_dative_topic_paths() {
        let verifier = ParticleVerifier::default();
        for (host, suffix) in [("거북", "아"), ("아기", "야"), ("친구", "들아")] {
            let matched = verifier.verify_exact(host, suffix).unwrap();
            assert_eq!(
                matched.rule_path.last().unwrap().as_str(),
                "particle.vocative"
            );
        }
        for suffix in ["에겐", "한텐", "껜", "들에겐"] {
            let matched = verifier.verify_exact("친구", suffix).unwrap();
            let [.., dative, topic] = matched.rule_path.as_slice() else {
                panic!("expected dative-topic chain for {suffix}");
            };
            assert_eq!(dative.as_str(), "particle.dative");
            assert_eq!(topic.as_str(), "particle.topic");
        }
        for (host, suffix) in [
            ("거북", "야"),
            ("아기", "아"),
            ("친구", "들야"),
            ("친구", "야가"),
        ] {
            assert!(
                verifier.verify_exact(host, suffix).is_none(),
                "{host}{suffix}"
            );
        }
    }

    #[test]
    fn does_not_guess_pronunciation_for_non_hangul_nominals() {
        let verifier = ParticleVerifier::default();
        assert!(verifier.verify_exact("LLM", "로").is_none());
        assert!(verifier.verify_exact("LLM", "으로").is_none());
    }

    #[test]
    fn transition_graph_rejects_unlisted_particle_chains() {
        let transitions = [
            ParticleTransition::new("particle.topic", Vec::<RuleId>::new().into_boxed_slice()),
            ParticleTransition::new("particle.additive", Vec::<RuleId>::new().into_boxed_slice()),
        ];
        let verifier = ParticleVerifier::new(ParticleChainModel {
            transitions: Arc::from(transitions),
            ..ParticleChainModel::default()
        });

        assert!(verifier.verify_exact("사용자", "는").is_some());
        assert!(verifier.verify_exact("사용자", "는은").is_none());
        assert!(verifier.verify_exact("사용자", "도만").is_none());
    }

    #[test]
    fn auxiliary_chain_verification_excludes_case_particles_and_plural() {
        let verifier = ParticleVerifier::default();

        for suffix in ["는", "도", "만", "조차", "는커녕"] {
            assert!(
                verifier.verify_auxiliary_exact("먹고", suffix).is_some(),
                "auxiliary particle chain was rejected: {suffix}"
            );
        }
        for suffix in ["를", "로", "들"] {
            assert!(
                verifier.verify_auxiliary_exact("먹고", suffix).is_none(),
                "non-auxiliary particle chain was accepted: {suffix}"
            );
        }
    }
}
