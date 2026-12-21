use super::{
    DAM, DANDA, DIRECTIVE_RAM, PROPOSITIVE_SE, PROPOSITIVE_SENA, PredicateContinuationMatch,
    SHORT_DAN, Suffix, suffix, verify_simple_continuation,
};
use crate::{ContinuationState, PredicatePos, RuleId, has_final, has_rieul_final};

const REPORT_CONTRACTION: &str = "ending.report-contraction";
pub(super) const DAPSIGO_RULE: &str = "ending.connective-dapsigo";

macro_rules! dap_endings {
    ($prefix:literal $(, $prior:literal)*) => {
        &[
            suffix(concat!($prefix, "답니다"), &[$($prior,)* "ending.formal-report-dap"]),
            suffix(concat!($prefix, "답니까"), &[$($prior,)* "ending.formal-report-dap"]),
            suffix(concat!($prefix, "답시고"), &[$($prior,)* DAPSIGO_RULE]),
        ]
    };
}

const DAP_ENDINGS: &[Suffix] = dap_endings!("");
const NEUNDAP_ENDINGS: &[Suffix] = dap_endings!("는");
const SIDAP_ENDINGS: &[Suffix] = dap_endings!("시", "ending.honorific");
const SINDAP_ENDINGS: &[Suffix] = dap_endings!("신", "ending.honorific");
const SYEOTDAP_ENDINGS: &[Suffix] = dap_endings!("셨", "ending.honorific", "ending.past");
const SIGETDAP_ENDINGS: &[Suffix] = dap_endings!("시겠", "ending.honorific", "ending.future");

/// Rejects a bare action-verb connective without a fused declarative or a past/future anchor.
#[doc(hidden)]
#[must_use]
pub fn rejects_unfused_report_connective(
    pos: PredicatePos,
    state: ContinuationState,
    suffix: &str,
) -> bool {
    suffix == "답시고"
        && pos.is_action()
        && !matches!(state, ContinuationState::Past | ContinuationState::Future)
}

pub(super) fn fused_ending_candidates(
    pos: PredicatePos,
    anchor: &str,
    following: &str,
) -> Option<&'static [Suffix]> {
    if !pos.is_action() {
        return None;
    }
    let last = anchor.chars().next_back();
    match following.chars().next()? {
        '세' | '람' if last.is_some_and(|last| !has_final(last)) => {
            Some(&[PROPOSITIVE_SE, PROPOSITIVE_SENA, DIRECTIVE_RAM])
        }
        '단' if following.starts_with(DANDA.surface) => Some(&[DANDA]),
        // Only the fused present form carries ㄴ. A bare ㄹ-drop stem does not.
        '단' if last.is_some_and(has_final) => Some(&[SHORT_DAN]),
        // The connective needs the fused present-declarative coda on this branch.
        '답' if !following.starts_with("답시고") || last.is_some_and(has_final) => {
            Some(DAP_ENDINGS)
        }
        '담' if last.is_some_and(has_final) => Some(&[DAM]),
        _ => None,
    }
}

pub(super) fn formal_ending_candidates(
    state: ContinuationState,
    pos: PredicatePos,
    anchor: &str,
    following: &str,
) -> Option<&'static [Suffix]> {
    use ContinuationState::{Eu, Future, Past, StemEnding};
    match (state, following.chars().next()?) {
        (StemEnding, '는')
            if following.starts_with("는답")
                && pos.is_action()
                && anchor
                    .chars()
                    .next_back()
                    .is_some_and(|last| has_final(last) && !has_rieul_final(last)) =>
        {
            Some(NEUNDAP_ENDINGS)
        }
        (StemEnding, '답')
            if matches!(
                pos,
                PredicatePos::Adjective | PredicatePos::AuxiliaryAdjective
            ) || (pos.is_action() && anchor == "있") =>
        {
            Some(DAP_ENDINGS)
        }
        (Past | Future, '답') => Some(DAP_ENDINGS),
        (Eu, '신') if pos.is_action() && following.starts_with("신답") => Some(SINDAP_ENDINGS),
        (Eu, '시') if following.starts_with("시답") => Some(SIDAP_ENDINGS),
        (Eu, '셨') if following.starts_with("셨답") => Some(SYEOTDAP_ENDINGS),
        (Eu, '시') if following.starts_with("시겠답") => Some(SIGETDAP_ENDINGS),
        _ => None,
    }
}

pub(super) fn verify(
    state: ContinuationState,
    pos: PredicatePos,
    anchor: &str,
    following: &str,
) -> Option<PredicateContinuationMatch> {
    if !matches!(
        state,
        ContinuationState::StemEnding
            | ContinuationState::Eu
            | ContinuationState::NieunEnding
            | ContinuationState::Prospective
            | ContinuationState::Past
            | ContinuationState::Future
            | ContinuationState::ReportEnding
    ) {
        return None;
    }
    if pos.is_action()
        && matches!(
            state,
            ContinuationState::Eu | ContinuationState::Prospective
        )
        && let Some(ending) = verify_honorific_directive(anchor, following)
    {
        return Some(ending);
    }
    let (honorific, following) = honorific_prefix(state, pos, following);
    let initial = following.chars().next()?;
    let last = anchor.chars().next_back();
    // Report-ending anchors are fused -ㄴ declaratives or stems after ㄹ deletion.
    let fused_declarative =
        state == ContinuationState::ReportEnding && pos.is_action() && last.is_some_and(has_final);
    let (prefix, ending) = match initial {
        '대' | '댔'
            if matches!(state, ContinuationState::Past | ContinuationState::Future)
                || fused_declarative
                || !honorific.is_empty()
                || (state == ContinuationState::Prospective && anchor.ends_with('시'))
                || (state == ContinuationState::NieunEnding
                    && pos.is_action()
                    && anchor.ends_with('신'))
                || (state == ContinuationState::StemEnding
                    && !pos.is_action()
                    && pos != PredicatePos::Copula
                    && anchor != "아니") =>
        {
            ("", initial)
        }
        '래' | '랬'
            if pos.is_action()
                && matches!(
                    state,
                    ContinuationState::Eu | ContinuationState::Prospective
                ) =>
        {
            ("", initial)
        }
        '랬' if state == ContinuationState::StemEnding
            && (pos == PredicatePos::Copula || anchor == "아니") =>
        {
            ("", initial)
        }
        '재' | '쟀' if state == ContinuationState::StemEnding && pos.is_action() => ("", initial),
        '냬' if matches!(state, ContinuationState::Past | ContinuationState::Future)
            || (state == ContinuationState::StemEnding && !last.is_some_and(has_rieul_final))
            || (state == ContinuationState::ReportEnding && !fused_declarative)
            || (state == ContinuationState::Eu && (!pos.is_action() || !honorific.is_empty())) =>
        {
            ("", initial)
        }
        '느' if matches!(state, ContinuationState::Past | ContinuationState::Future)
            || (state == ContinuationState::ReportEnding
                && pos.is_action()
                && !fused_declarative)
            || (state == ContinuationState::StemEnding
                && !last.is_some_and(has_rieul_final)
                && (pos.is_action() || anchor.ends_with(['있', '없']))) =>
        {
            ("느", following["느".len()..].chars().next()?)
        }
        '는' if state == ContinuationState::StemEnding
            && pos.is_action()
            && last.is_some_and(|last| has_final(last) && !has_rieul_final(last)) =>
        {
            ("는", following["는".len()..].chars().next()?)
        }
        _ => return None,
    };
    let past = matches!(ending, '댔' | '랬' | '쟀');
    if (prefix == "느" && ending != '냬') || (prefix == "는" && !matches!(ending, '대' | '댔'))
    {
        return None;
    }
    let contracted_len = prefix.len() + ending.len_utf8();
    let remaining = &following[contracted_len..];
    let mut rule_path = Vec::new();
    if !honorific.is_empty() {
        rule_path.push(RuleId::from("ending.honorific"));
        if honorific.starts_with('셨') {
            rule_path.push(RuleId::from("ending.past"));
        }
        if honorific.ends_with('겠') {
            rule_path.push(RuleId::from("ending.future"));
        }
    }
    rule_path.push(RuleId::from(REPORT_CONTRACTION));
    let trailing = if past {
        let matched = verify_simple_continuation(
            ContinuationState::Past,
            PredicatePos::Verb,
            &following[..contracted_len],
            remaining,
        )?;
        if matched.consumed_bytes == 0 {
            return None;
        }
        rule_path.push(RuleId::from("ending.past"));
        rule_path.extend(matched.rule_path);
        matched.consumed_bytes
    } else if remaining.starts_with('요') {
        rule_path.push(RuleId::from("ending.polite-yo"));
        '요'.len_utf8()
    } else if remaining.starts_with('서') {
        rule_path.push(RuleId::from_static("ending.report-causal"));
        '서'.len_utf8()
    } else if matches!(ending, '대' | '래') && remaining.starts_with('도') {
        rule_path.push(RuleId::from_static("ending.report-concessive"));
        '도'.len_utf8()
    } else {
        0
    };
    let consumed_bytes = honorific.len() + contracted_len + trailing;
    Some(PredicateContinuationMatch {
        token_end: anchor.len() + consumed_bytes,
        consumed_bytes,
        rule_path,
    })
}

fn verify_honorific_directive(anchor: &str, following: &str) -> Option<PredicateContinuationMatch> {
    let tail = following.strip_prefix('라')?;
    let prefinal = tail.chars().next()?;
    let (state, rule) = match prefinal {
        '셨' => (ContinuationState::Past, "ending.past"),
        '셔' => (ContinuationState::AOrEo, "ending.aoeo"),
        _ => return None,
    };
    let (honorific, remaining) = tail.split_at(prefinal.len_utf8());
    let ending = verify_simple_continuation(state, PredicatePos::Verb, honorific, remaining)?;
    if ending.consumed_bytes == 0
        && (state == ContinuationState::Past
            || remaining.starts_with(|ch: char| ch.is_alphanumeric() || ch == '_'))
    {
        return None;
    }
    let consumed_bytes = '라'.len_utf8() + honorific.len() + ending.consumed_bytes;
    Some(PredicateContinuationMatch {
        token_end: anchor.len() + consumed_bytes,
        consumed_bytes,
        rule_path: [
            "ending.directive-quotative",
            REPORT_CONTRACTION,
            "ending.honorific",
            rule,
        ]
        .into_iter()
        .map(RuleId::from_static)
        .chain(ending.rule_path)
        .collect(),
    })
}

fn honorific_prefix(state: ContinuationState, pos: PredicatePos, following: &str) -> (&str, &str) {
    if state != ContinuationState::Eu || !following.starts_with(['시', '신', '셨']) {
        return ("", following);
    }
    for prefix in ["셨겠", "시겠", "셨", "신", "시"] {
        if let Some(tail) = following.strip_prefix(prefix) {
            let eligible = match prefix {
                "신" => pos.is_action() && tail.starts_with(['대', '댔']),
                "시" => {
                    tail.starts_with(['대', '댔', '냬'])
                        || (pos.is_action() && tail.starts_with(['래', '랬']))
                }
                _ => tail.starts_with(['대', '댔', '냬']),
            };
            if eligible {
                return (prefix, tail);
            }
        }
    }
    ("", following)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ContinuationState::{Eu, Future, Past, ReportEnding, StemEnding};
    use PredicatePos::{Adjective, Verb};

    #[test]
    fn formal_reporting_forms_preserve_allomorphs_and_prefinal_rules() {
        let rows: &[(ContinuationState, PredicatePos, &str, &str, &[&str])] = &[
            (ReportEnding, Verb, "산", "", &[]),
            (ReportEnding, Verb, "쉰", "", &[]),
            (StemEnding, Verb, "읽", "는", &[]),
            (StemEnding, Verb, "찾", "는", &[]),
            (StemEnding, Adjective, "춥", "", &[]),
            (Past, Verb, "갔", "", &[]),
            (Future, Verb, "가겠", "", &[]),
            (Eu, Verb, "읽으", "시", &["ending.honorific"]),
            (Eu, Verb, "가", "신", &["ending.honorific"]),
            (Eu, Verb, "읽으", "셨", &["ending.honorific", "ending.past"]),
            (
                Eu,
                Verb,
                "읽으",
                "시겠",
                &["ending.honorific", "ending.future"],
            ),
        ];
        for &(state, pos, anchor, prefix, prefinals) in rows {
            for (form, rule) in [
                ("답니다", "ending.formal-report-dap"),
                ("답니까", "ending.formal-report-dap"),
                ("답시고", DAPSIGO_RULE),
            ] {
                let suffix = format!("{prefix}{form}");
                let following = format!("{suffix}!");
                let verified = verify_simple_continuation(state, pos, anchor, &following)
                    .expect("a complete reporting suffix");
                assert_eq!(verified.consumed_bytes, suffix.len(), "{anchor}{following}");
                assert_eq!(verified.token_end, anchor.len() + suffix.len());
                assert!(
                    verified
                        .rule_path
                        .iter()
                        .map(RuleId::as_str)
                        .eq(prefinals.iter().copied().chain(std::iter::once(rule))),
                    "{anchor}{following}"
                );
            }
        }
    }

    #[test]
    fn reporting_connective_requires_attachment_and_a_token_boundary() {
        for (state, pos, anchor, following) in [
            (ReportEnding, Verb, "쉬", "답시고 불을 켰다."),
            (StemEnding, Verb, "살", "는답시고 집을 구했다."),
            (StemEnding, Verb, "있", "답시고 누웠다."),
            (Past, Verb, "갔", "답시고는 돌아왔다."),
            (Eu, Adjective, "춥", "신답시고 외투를 입었다."),
        ] {
            let matched = verify_simple_continuation(state, pos, anchor, following);
            assert!(
                matched.is_none_or(|matched| matched
                    .rule_path
                    .iter()
                    .all(|rule| { rule.as_str() != DAPSIGO_RULE })),
                "{anchor}{following}"
            );
        }
    }
}
