use super::{Suffix, suffix};
use crate::{ContinuationState, PredicatePos, has_final, has_rieul_final};

pub(in crate::predicate) const RULE: &str = "ending.causal-nimankeum";

macro_rules! endings {
    ($prefix:literal $(, $prior:literal)*) => {
        &[
            suffix(concat!($prefix, "니만큼"), &[$($prior,)* RULE]),
            suffix(concat!($prefix, "니만치"), &[$($prior,)* RULE]),
        ]
    };
}

// The compiler uses the same forms after dropping a stem-final ㄹ.
pub(in crate::predicate) const BASE: &[Suffix] = endings!("");
pub(in crate::predicate) const ACTION: &[Suffix] = endings!("느");
const PREFINAL: &[Suffix] = endings!("으");
const HONORIFIC: &[Suffix] = endings!("시", "ending.honorific");
const HONORIFIC_ACTION: &[Suffix] = endings!("시느", "ending.honorific");

pub(super) fn candidates(
    state: ContinuationState,
    pos: PredicatePos,
    anchor: &str,
    following: &str,
) -> Option<&'static [Suffix]> {
    use ContinuationState::{Eu, Future, Past, StemEnding};
    match (state, following.chars().next()?) {
        (StemEnding, '니')
            if following.starts_with("니만")
                && (!pos.is_action() || anchor.ends_with('시'))
                && anchor
                    .chars()
                    .next_back()
                    .is_some_and(|last| !has_final(last)) =>
        {
            Some(BASE)
        }
        (Eu, '니')
            if following.starts_with("니만") && (anchor.ends_with('으') || !pos.is_action()) =>
        {
            Some(BASE)
        }
        (Eu, '시') if following.starts_with("시니만") => Some(HONORIFIC),
        (StemEnding, '느')
            if following.starts_with("느니만")
                && (pos.is_action() || anchor.ends_with(['있', '없']))
                && !anchor.chars().next_back().is_some_and(has_rieul_final) =>
        {
            Some(ACTION)
        }
        (Eu, '시') if pos.is_action() && following.starts_with("시느니만") => {
            Some(HONORIFIC_ACTION)
        }
        (Past | Future, '으') if following.starts_with("으니만") => Some(PREFINAL),
        _ => None,
    }
}
