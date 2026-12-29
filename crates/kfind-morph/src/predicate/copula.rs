use super::{COPULA_PAST_ANCHORS, continuation, push_branch, rule, verify_predicate_continuation};
use crate::{
    ContinuationState, GenerateError, PredicateEntry, PredicatePos, RuleId, SurfaceBranchSpec,
};
use ContinuationState::*;

// 어미 목록을 공유하는 활용은 앞부분과 어미를 따로 참조한다.
// 검색은 원문에서 두 조각을 확인하고, 질의 컴파일만 붙인 문자열과 규칙 경로를 소유한다.
struct Branch {
    head: &'static str,
    tail: &'static str,
    state: ContinuationState,
    rules: &'static [&'static str],
    endings: &'static [&'static str],
}

impl Branch {
    const fn fixed(
        head: &'static str,
        state: ContinuationState,
        rules: &'static [&'static str],
    ) -> Self {
        Self {
            head,
            tail: "",
            state,
            rules,
            endings: &[],
        }
    }

    const fn with_ending(self, ending: &kfind_data::EndingSurface) -> Self {
        Self {
            tail: ending.surface,
            endings: ending.rules,
            ..self
        }
    }

    #[inline]
    fn matches(
        &self,
        surface: &str,
        token_end: usize,
        accepts: &dyn Fn(Option<&RuleId>) -> bool,
    ) -> bool {
        if surface.len() < self.head.len() + self.tail.len() {
            return false;
        }
        let (head, rest) = surface.as_bytes().split_at(self.head.len());
        if head != self.head.as_bytes() || !rest.starts_with(self.tail.as_bytes()) {
            return false;
        }
        let (anchor, following) = surface.split_at(self.head.len() + self.tail.len());
        self.verify(anchor, following, token_end, accepts)
    }

    fn verify(
        &self,
        anchor: &str,
        following: &str,
        token_end: usize,
        accepts: &dyn Fn(Option<&RuleId>) -> bool,
    ) -> bool {
        let Some(matched) =
            verify_predicate_continuation(self.state, PredicatePos::Copula, anchor, following)
        else {
            return false;
        };
        if matched.token_end != token_end
            || (self.state != Terminal
                && matched.rule_path.is_empty()
                && matched.consumed_bytes == 0)
        {
            return false;
        }
        if let Some(last) = matched.rule_path.last() {
            return accepts(Some(last));
        }
        let last = self
            .endings
            .last()
            .or_else(|| self.rules.last())
            .map(|id| rule(id));
        accepts(last.as_ref())
    }
}

const LEXICAL: &[&str] = &["lexical.copula"];
const HONORIFIC: &[&str] = &["lexical.copula", "ending.honorific"];

fn visit_branches(mut visit: impl FnMut(&Branch) -> bool) -> bool {
    let mut questions =
        std::iter::once(continuation::NYA).chain(continuation::honorific_questions());
    const STEM: &[Branch] = &[
        Branch::fixed("일", RieulFinal, LEXICAL),
        Branch::fixed("이", Prospective, LEXICAL),
        Branch::fixed("이", StemEnding, LEXICAL),
        Branch::fixed("이시", StemEnding, HONORIFIC),
        Branch::fixed("이겠", Future, &["lexical.copula", "ending.future"]),
        Branch::fixed("인", NieunEnding, LEXICAL),
        Branch::fixed("이신", NieunEnding, HONORIFIC),
        Branch::fixed("이시는", NieunEnding, HONORIFIC),
        Branch::fixed(
            "이신",
            Terminal,
            &[
                "lexical.copula",
                "ending.honorific",
                "ending.past-adnominal",
            ],
        ),
    ];
    const ARCHAIC: &[Branch] = &[
        Branch::fixed(
            "이뇨",
            Terminal,
            &["lexical.copula", "ending.archaic-interrogative-nyo"],
        ),
        Branch::fixed(
            "이시뇨",
            Terminal,
            &[
                "lexical.copula",
                "ending.honorific",
                "ending.archaic-interrogative-nyo",
            ],
        ),
        Branch::fixed(
            "이시느뇨",
            Terminal,
            &[
                "lexical.copula",
                "ending.honorific",
                "ending.archaic-interrogative-nyo",
            ],
        ),
    ];
    const ENDINGS: &[Branch] = &[
        Branch::fixed("다", Terminal, &["lexical.copula", "ending.final-da"]),
        Branch::fixed(
            "이고",
            Terminal,
            &["lexical.copula", "ending.connective-go"],
        ),
        Branch::fixed("이어", AOrEo, &["lexical.copula", "ending.aoeo"]),
        Branch::fixed("여서", Terminal, &["lexical.copula", "ending.aoeo-seo"]),
        Branch::fixed("여서야", Terminal, &["lexical.copula", "ending.aoeo-seoya"]),
        Branch::fixed("인", Terminal, &["lexical.copula", "ending.past-adnominal"]),
        Branch::fixed(
            "일",
            Terminal,
            &["lexical.copula", "ending.future-adnominal"],
        ),
        Branch::fixed(
            "이지",
            Terminal,
            &["lexical.copula", "ending.connective-ji"],
        ),
        Branch::fixed(
            "이며",
            Terminal,
            &["lexical.copula", "ending.coordinate-myeo"],
        ),
        Branch::fixed(
            "이려면",
            Terminal,
            &["lexical.copula", "ending.intentive-ryeomyeon"],
        ),
        Branch::fixed("이라", CopulaRa, LEXICAL),
        Branch::fixed("이시라", CopulaRa, HONORIFIC),
        Branch::fixed("입", BieupFinal, LEXICAL),
    ];
    STEM.iter().any(&mut visit)
        || questions
            .any(|ending| visit(&Branch::fixed("이", Interrogative, LEXICAL).with_ending(ending)))
        || ARCHAIC.iter().any(&mut visit)
        || continuation::COPULA_NECESSITY_ENDINGS.iter().any(|ending| {
            visit(
                &Branch::fixed("여", Terminal, &["lexical.copula", "ending.aoeo"])
                    .with_ending(ending),
            )
        })
        || continuation::GEODEUN_ENDINGS
            .iter()
            .any(|ending| visit(&Branch::fixed("이", Terminal, LEXICAL).with_ending(ending)))
        || ENDINGS.iter().any(&mut visit)
        || COPULA_PAST_ANCHORS.iter().any(|anchor| {
            visit(&Branch::fixed(
                anchor,
                Past,
                &["lexical.copula", "ending.past"],
            ))
        })
}

pub(super) fn compile_copula(
    entry: &PredicateEntry,
    stem: &str,
    output: &mut Vec<SurfaceBranchSpec>,
) -> Result<(), GenerateError> {
    if stem != "이" {
        return Err(GenerateError::AlternationMismatch {
            lemma: entry.lemma.clone(),
            alternation: entry.alternation,
        });
    }
    visit_branches(|branch| {
        let mut anchor = String::with_capacity(branch.head.len() + branch.tail.len());
        anchor.push_str(branch.head);
        anchor.push_str(branch.tail);
        let rules = branch
            .rules
            .iter()
            .chain(branch.endings)
            .map(|id| rule(id))
            .collect();
        push_branch(output, entry, anchor, stem.len(), branch.state, rules);
        false
    });
    Ok(())
}

pub(super) fn verify_complete_copula_surface_matching(
    surface: &str,
    token_end: usize,
    accepts: impl Fn(Option<&RuleId>) -> bool,
) -> bool {
    // compile_stem이 모든 일반 용언에 붙이는 기본형과 명사형을 먼저 확인한다.
    const COMMON: &[Branch] = &[
        Branch::fixed("이다", Terminal, &["ending.final-da"]),
        Branch::fixed("이", Terminal, &[]).with_ending(&continuation::NOMINALIZER_GI),
        Branch::fixed("임에랴", Terminal, &["ending.final-merya"]),
        Branch::fixed("임", Terminal, &["ending.nominalizer"]),
    ];
    COMMON
        .iter()
        .any(|branch| branch.matches(surface, token_end, &accepts))
        || visit_branches(|branch| branch.matches(surface, token_end, &accepts))
}
