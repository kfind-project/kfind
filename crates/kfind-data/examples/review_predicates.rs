//! 배포 사전의 독립 본용언 원천 키를 검수 기준과 대조한다.
use kfind_data::{DataFinePos, decode_pos_lexicon, parse_predicates_tsv};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, env, fs};

type Keys = BTreeSet<(String, String, DataFinePos)>;

fn check(mut keys: Keys, reviews: &str, baseline: &str) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for line in reviews.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        let [action, source, lemma, tag, evidence] = fields.as_slice() else {
            return Err(format!("검수 열 오류 {line}"));
        };
        let pos = match *tag {
            "VV" => DataFinePos::Vv,
            "VA" => DataFinePos::Va,
            _ => return Err(format!("본용언 품사 오류 {line}")),
        };
        let key = (source.to_string(), lemma.to_string(), pos);
        if evidence.trim().is_empty() || !seen.insert(key.clone()) {
            return Err(format!("근거 누락 또는 중복 {line}"));
        }
        // 검수한 차이만 역으로 적용해 기존 출처별 집합을 복원한다.
        let changed = match *action {
            "+" => keys.remove(&key),
            "-" => keys.insert(key),
            _ => false,
        };
        if !changed {
            return Err(format!("원천과 불일치 {line}"));
        }
    }
    let mut hash = Sha256::new();
    for (source, lemma, pos) in keys {
        hash.update(format!("{source}\t{lemma}\t{}\n", pos.as_str()));
    }
    let actual = format!("{:x}", hash.finalize());
    if actual != baseline {
        return Err(format!(
            "미검수 본용언 변경 {actual} (data/rules/predicate-reviews.tsv 확인)"
        ));
    }
    Ok(())
}

#[test]
fn review_is_scoped_to_source_and_pos() {
    let keys = Keys::from([("full".into(), "읽다".into(), DataFinePos::Vv)]);
    let empty = format!("{:x}", Sha256::digest([]));
    check(keys.clone(), "+\tfull\t읽다\tVV\t동사 독립 용례", &empty).unwrap();
    // 신규 키에 검수가 없거나 출처·품사·근거가 틀린 경우를 각각 거절한다.
    for (row, reason) in [
        ("", "미검수"),
        ("+\tenriched\t읽다\tVV\t동사 독립 용례", "원천과 불일치"),
        ("+\tfull\t읽다\tVA\t동사 독립 용례", "원천과 불일치"),
        ("+\tfull\t읽다\tVV\t ", "근거 누락"),
        ("+\tfull\t읽다\tVX\t보조 용례", "본용언 품사 오류"),
    ] {
        assert!(
            check(keys.clone(), row, &empty)
                .unwrap_err()
                .contains(reason)
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let binary = fs::read(env::args_os().nth(1).ok_or("lexicon.bin 필요")?)?;
    let full = decode_pos_lexicon(&binary)?;
    let mut keys = Keys::new();
    let mut add = |source: &str, lemma: &str, pos| {
        if matches!(pos, DataFinePos::Vv | DataFinePos::Va) {
            keys.insert((source.to_owned(), lemma.to_owned(), pos));
        }
    };
    for entry in full.entries() {
        add("full", &entry.lemma, entry.pos);
    }
    for source in ["lexicon", "enriched"] {
        let path = format!("data/{source}/predicates.tsv");
        for entry in parse_predicates_tsv(&path, &fs::read_to_string(&path)?)?.0 {
            add(source, &entry.lemma, entry.pos);
        }
    }
    let homonyms: &[&str] = include!("../../../data/rules/mecab-adjective-verb-homonyms.rs");
    for lemma in homonyms {
        add("homonym", lemma, DataFinePos::Vv);
    }
    check(
        keys,
        &fs::read_to_string("data/rules/predicate-reviews.tsv")?,
        "648739f4e8c86834f1e47f12d3be907b44cb8d120e415aa0581146d9aa0d089a",
    )?;
    Ok(())
}
