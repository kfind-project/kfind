use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::PathBuf,
};

fn main() {
    nominal_boundaries();
    println!("cargo:rerun-if-changed=../../data/lexicon/predicates.tsv");
    println!("cargo:rerun-if-changed=../../data/enriched/predicates.tsv");
    let dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let mut adjectives = BTreeSet::new();
    let mut stems = BTreeSet::new();
    let mut lines = include_str!("../../data/enriched/predicates.tsv").lines();
    let mut lexical = format!("{}\n", lines.next().expect("predicate header"));
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let [lemma, pos, tag, _, surface, target] = fields.as_slice() else {
            panic!("invalid generated predicate row: {line}");
        };
        // 사전 표면형은 모음 어미의 생산적 활용을 만들지 않는다.
        if *tag != "S" {
            lexical.push_str(line);
            lexical.push('\n');
            continue;
        }
        let base = lemma.strip_suffix('다').expect("predicate lemma");
        if *pos == "VA"
            && surface
                .strip_prefix("c=")
                .and_then(|s| s.strip_suffix('는'))
                == Some(base)
        {
            adjectives.insert(*lemma);
        }
        if *pos == "VV"
            && base.chars().count() == 1
            && let Some(stem) = target.strip_prefix("v=").and_then(|s| s.strip_suffix('다'))
            && stem.starts_with(base)
        {
            stems.insert(stem);
        }
    }
    // 모음이나 ㄹ로 끝나는 표면 뒤에 -은/-을을 따로 붙이는 불규칙 활용.
    let irregular = include_str!("../../data/lexicon/predicates.tsv")
        .lines()
        .chain(include_str!("../../data/enriched/predicates.tsv").lines())
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let lemma = fields.next()?;
            match fields.nth(1)? {
                "DToL" | "DropS" => lemma.strip_suffix('다'),
                _ => None,
            }
        })
        .collect();
    for (file, items) in [
        ("adnominals.rs", adjectives),
        ("voice.rs", stems),
        ("irregular_adnominals.rs", irregular),
    ] {
        let values: Vec<_> = items.into_iter().collect();
        fs::write(dir.join(file), format!("&{values:?}")).expect("predicate forms");
    }
    fs::write(dir.join("lexical.tsv"), lexical).expect("productive predicates");

    println!("cargo:rerun-if-changed=../../data/rules/stdict-short-nominal-derivations.tsv");
    let mut derivations = BTreeSet::new();
    for line in include_str!("../../data/rules/stdict-short-nominal-derivations.tsv")
        .lines()
        .skip(1)
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [root, suffix, _, _, _, _, particle_prefix] = fields.as_slice() else {
            panic!("invalid nominal derivation: {line}");
        };
        derivations.insert((*root, *suffix, *particle_prefix));
    }
    let entries: Vec<_> = derivations.into_iter().collect();
    fs::write(dir.join("nominal_derivations.rs"), format!("&{entries:?}"))
        .expect("nominal derivations");
}

fn nominal_boundaries() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../data/rules/nikl-nominal-boundaries.tsv");
    println!("cargo:rerun-if-changed=../../data/rules/attested-unsegmented-nominal-heads.rs");
    let inherited: &[&str] = include!("../../data/rules/attested-unsegmented-nominal-heads.rs");
    let mut numeral_prefixes = Vec::new();
    let mut letter_names = Vec::new();
    let mut entries = BTreeMap::new();
    for &word in inherited {
        assert!(
            entries
                .insert(word, "Evidence::Atomic".to_owned())
                .is_none()
        );
    }
    for line in include_str!("../../data/rules/nikl-nominal-boundaries.tsv").lines() {
        let mut fields = line.split('\t');
        let word = fields.next().unwrap();
        assert!(!word.is_empty() && word.chars().all(|c| ('가'..='힣').contains(&c)));
        let variant = match fields.next().unwrap() {
            "letter" => {
                let letter = fields.next().unwrap();
                assert!(letter.len() == 1 && letter.as_bytes()[0].is_ascii_uppercase());
                assert_eq!(fields.next(), Some("-"));
                assert!(fields.next().unwrap().parse::<u32>().is_ok());
                assert_eq!(fields.next(), Some("-"));
                assert!(fields.next().is_none());
                letter_names.push(word);
                continue;
            }
            "numeral-prefix" => {
                assert_eq!(fields.next(), Some("-"));
                assert_eq!(fields.clone().count(), 3);
                assert!(fields.all(|id| id.parse::<u32>().is_ok()));
                numeral_prefixes.push(word);
                continue;
            }
            "phrase" => "Phrase",
            "loan" => "Loan",
            "particle-loan" => "ParticleLoan",
            other => panic!("unknown boundary type: {other}"),
        };
        let cuts = fields
            .next()
            .unwrap()
            .split(',')
            .map(|n| {
                let offset = n.parse::<usize>().unwrap().checked_mul(3).unwrap();
                assert!(offset > 0 && offset < word.len());
                offset
            })
            .collect::<Vec<_>>();
        assert!(cuts.windows(2).all(|w| w[0] < w[1]));
        let fact = if variant == "Phrase" {
            let prefixes: Vec<_> = fields
                .skip(3)
                .map(|field| {
                    let (length, _) = field.split_once(':').unwrap();
                    let end = length.parse::<usize>().unwrap().checked_mul(3).unwrap();
                    assert!(end > 0 && end < word.len());
                    end
                })
                .collect();
            format!("Evidence::Phrase(&{cuts:?}, &{prefixes:?})")
        } else {
            format!("Evidence::{variant}(&{cuts:?})")
        };
        assert!(entries.insert(word, fact).is_none(), "{word}");
    }
    // 한글 음절 64개마다 존재 비트와 첫 묶음 번호를 저장한다.
    const SYLLABLES: usize = '힣' as usize - '가' as usize + 1;
    let mut masks = [0u64; SYLLABLES.div_ceil(64)];
    let mut groups = Vec::new();
    let mut offsets = Vec::new();
    let mut suffixes = String::new();
    let mut facts = Vec::new();
    let mut ids = Vec::new();
    for (word, fact) in entries {
        let first = word.chars().next().unwrap();
        assert!(
            word.len() > first.len_utf8(),
            "내부 경계가 없는 단음절 {word}"
        );
        let code = usize::try_from(u32::from(first) - u32::from('가')).unwrap();
        let bit = 1u64 << (code % 64);
        if masks[code / 64] & bit == 0 {
            masks[code / 64] |= bit;
            groups.push(ids.len());
        }
        offsets.push(suffixes.len());
        suffixes.push_str(&word[first.len_utf8()..]);
        let id = facts.iter().position(|v| v == &fact).unwrap_or_else(|| {
            facts.push(fact);
            facts.len() - 1
        });
        ids.push(id);
    }
    groups.push(ids.len());
    offsets.push(suffixes.len());
    let mut ranks = Vec::new();
    let mut rank = 0;
    for mask in masks {
        ranks.push(rank);
        rank += mask.count_ones();
    }
    let mut data = String::new();
    assert!(letter_names.windows(2).all(|pair| pair[0] < pair[1]));
    writeln!(
        &mut data,
        "const LETTER_NAMES: &[&str] = &{letter_names:?};"
    )
    .unwrap();
    let max = letter_names.iter().map(|word| word.len()).max().unwrap();
    writeln!(&mut data, "const MAX_LETTER_BYTES: usize = {max};").unwrap();
    assert!(numeral_prefixes.windows(2).all(|pair| pair[0] < pair[1]));
    writeln!(
        &mut data,
        "pub(in crate::structure) const NUMERAL_PREFIXES: &[&str] = &{numeral_prefixes:?};"
    )
    .unwrap();
    writeln!(&mut data, "const MASKS: &[u64] = &{masks:?};").unwrap();
    writeln!(&mut data, "const RANKS: &[u16] = &{ranks:?};").unwrap();
    writeln!(&mut data, "const GROUPS: &[u32] = &{groups:?};").unwrap();
    writeln!(&mut data, "const OFFSETS: &[u32] = &{offsets:?};").unwrap();
    writeln!(&mut data, "const SUFFIXES: &str = {suffixes:?};").unwrap();
    writeln!(&mut data, "const IDS: &[u16] = &{ids:?};").unwrap();
    writeln!(
        &mut data,
        "const FACTS: &[Evidence] = &[{}];",
        facts.join(",")
    )
    .unwrap();
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("boundaries.rs"),
        data,
    )
    .unwrap();
}
