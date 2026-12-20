//! 배포 사전의 독립 본용언 원천 키를 검수 기준과 대조한다.
use kfind_data::{DataFinePos, decode_pos_lexicon, parse_predicates_tsv};
use kfind_data::{corrected_mecab_predicate_pos, is_mecab_inflected_predicate_alias};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, env, fs};

type Keys = BTreeSet<(String, String, DataFinePos)>;

fn check_auto(keys: &Keys, reviews: &str, verbs: &str, adjectives: &str) -> Result<(), String> {
    let verbs: Vec<_> = verbs.lines().collect();
    let adjectives: Vec<_> = adjectives.lines().collect();
    let mut previous = None;
    for row in reviews.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        let [
            tag,
            number,
            lemma,
            reference,
            boundary,
            rival,
            joint,
            contrast,
        ] = fields.as_slice()
        else {
            return Err(format!("검수 열 오류 {row}"));
        };
        let (pos, csv) = match *tag {
            "VV" => (DataFinePos::Vv, &verbs),
            "VA" => (DataFinePos::Va, &adjectives),
            _ => return Err(format!("원천 품사 오류 {row}")),
        };
        if [reference, boundary, rival, joint, contrast]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(format!("근거 누락 {row}"));
        }
        if previous
            .replace((*tag, *lemma))
            .is_some_and(|key| key >= (*tag, *lemma))
        {
            return Err(format!("중복 또는 정렬 오류 {row}"));
        }
        let Some(stem) = lemma.strip_suffix('다') else {
            return Err(format!("원형 오류 {row}"));
        };
        if is_mecab_inflected_predicate_alias(stem, pos)
            || corrected_mecab_predicate_pos(stem, tag) != Some(*tag)
        {
            return Err(format!("교정 충돌 {row}"));
        }
        let source = number
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| csv.get(n));
        if !source
            .is_some_and(|s| s.split(',').next() == Some(stem) && s.split(',').nth(4) == Some(*tag))
            || !keys.contains(&("full".into(), lemma.to_string(), pos))
        {
            return Err(format!("원천 불일치 {row}"));
        }
        // A VA entry can also supply a restored VV before POS selection.
        if keys.contains(&("homonym".into(), lemma.to_string(), DataFinePos::Vv))
            || ["lexicon", "enriched"]
                .iter()
                .any(|origin| keys.contains(&((*origin).into(), lemma.to_string(), pos)))
        {
            return Err(format!("독립 근거 충돌 {row}"));
        }
    }
    Ok(())
}

fn reviewed_digest(reviews: &str) -> Result<(), String> {
    if format!("{:x}", Sha256::digest(reviews))
        != "91c2193a0dedfae74777689f7b69b2a02b9598ee2ab1c7086b0efe917487ecce"
    {
        return Err("미검수 자동 승인 변경".into());
    }
    Ok(())
}

#[test]
fn unreviewed_addition_and_removal_fail() {
    let rows = include_str!("../../../data/rules/auto-predicate-reviews.tsv");
    reviewed_digest(rows).unwrap();
    let first = rows.lines().nth(1).unwrap();
    for changed in [rows.replace(first, ""), format!("{rows}{first}\n")] {
        assert_eq!(
            reviewed_digest(&changed).unwrap_err(),
            "미검수 자동 승인 변경"
        );
    }
}

#[test]
fn auto_reviews_require_exact_sources() {
    let mut keys = Keys::from([("full".into(), "있었다".into(), DataFinePos::Vv)]);
    let csv = "있었,0,0,0,VV";
    let row = "#\nVV\t1\t있었다\tEP30\t있+었\t있다\t있었지만\t있는";
    check_auto(&keys, row, csv, "").unwrap();
    for (bad, reason) in [
        (row.replace("VV", "VX"), "품사"),
        (row.replace("VV", "VA"), "원천 불일치"),
        (row.replace("1", "2"), "원천 불일치"),
        (row.replace("있었다", "없었다"), "원천 불일치"),
        (
            row.replace("있었다", "그러다").replace("VV", "VA"),
            "교정 충돌",
        ),
        (row.replace("EP30", " "), "근거 누락"),
        (format!("{row}{}", &row[1..]), "중복"),
    ] {
        assert!(
            check_auto(&keys, &bad, csv, "")
                .unwrap_err()
                .contains(reason)
        );
    }
    let adjective = "#\nVA\t1\t아파다\tI28481\t아프+아\t아프다\t아파서\t아팠다";
    keys.insert(("full".into(), "아파다".into(), DataFinePos::Va));
    keys.insert(("homonym".into(), "아파다".into(), DataFinePos::Vv));
    assert!(
        check_auto(&keys, adjective, "", "아파,0,0,0,VA")
            .unwrap_err()
            .contains("독립 근거")
    );
    keys.insert(("enriched".into(), "있었다".into(), DataFinePos::Vv));
    assert!(
        check_auto(&keys, row, csv, "")
            .unwrap_err()
            .contains("독립 근거")
    );
}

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
    let dir = std::path::PathBuf::from(env::args_os().nth(2).ok_or("MeCab CSV 디렉터리 필요")?);
    let reviews = fs::read_to_string("data/rules/auto-predicate-reviews.tsv")?;
    check_auto(
        &keys,
        &reviews,
        &fs::read_to_string(dir.join("VV.csv"))?,
        &fs::read_to_string(dir.join("VA.csv"))?,
    )?;
    reviewed_digest(&reviews)?;
    check(
        keys,
        &fs::read_to_string("data/rules/predicate-reviews.tsv")?,
        "648739f4e8c86834f1e47f12d3be907b44cb8d120e415aa0581146d9aa0d089a",
    )?;
    Ok(())
}
