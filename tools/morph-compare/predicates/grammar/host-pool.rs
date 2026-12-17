//! 파생 어기 표를 문자열 슬라이스와 바이트 풀로 각각 컴파일해 조회한다.
use std::hint::black_box;
use std::time::Instant;

#[cfg(packed)]
const fn byte_count(words: &[&str]) -> usize {
    let mut i = 0;
    let mut size = 0;
    while i < words.len() {
        size += words[i].len();
        i += 1;
    }
    size
}

#[cfg(packed)]
const fn pack<const B: usize, const N: usize>(words: &[&str]) -> ([u8; B], [u32; N]) {
    let mut data = [0; B];
    let mut offsets = [0; N];
    let mut i = 0;
    let mut at = 0;
    while i < words.len() {
        let bytes = words[i].as_bytes();
        let mut j = 0;
        while j < bytes.len() {
            data[at] = bytes[j];
            j += 1;
            at += 1;
        }
        assert!(at <= u32::MAX as usize);
        offsets[i + 1] = at as u32;
        i += 1;
    }
    (data, offsets)
}

macro_rules! table {
    ($name:ident, $file:literal) => {
        fn $name(key: &str) -> bool {
            const WORDS: &[&str] = include!(concat!("../../../../data/rules/", $file));
            #[cfg(not(packed))]
            {
                WORDS.binary_search(&key).is_ok()
            }
            #[cfg(packed)]
            {
                const N: usize = WORDS.len() + 1;
                static POOL: ([u8; byte_count(WORDS)], [u32; N]) = pack(WORDS);
                let get = |i: usize| &POOL.0[POOL.1[i] as usize..POOL.1[i + 1] as usize];
                let mut low = 0;
                let mut high = N - 1;
                while low < high {
                    let mid = low + (high - low) / 2;
                    match get(mid).cmp(key.as_bytes()) {
                        std::cmp::Ordering::Equal => return true,
                        std::cmp::Ordering::Less => low = mid + 1,
                        std::cmp::Ordering::Greater => high = mid,
                    }
                }
                false
            }
        }
    };
}

table!(doeda, "nikl-doeda-hosts.rs");
table!(ha, "stdict-ha-roots.rs");
table!(prefix, "nikl-prefix-ha-derivation-hosts.rs");

fn main() {
    let words: Vec<_> = std::io::stdin().lines().map(Result::unwrap).collect();
    let start = Instant::now();
    let mut hits = 0;
    for _ in 0..20 {
        for word in &words {
            let word = black_box(word);
            hits += usize::from(doeda(word)) + usize::from(ha(word)) + usize::from(prefix(word));
        }
    }
    let elapsed = start.elapsed();
    println!("{} {} {}", elapsed.as_nanos(), hits, words.len() * 60);
    for word in words {
        println!(
            "{}{}{}",
            u8::from(doeda(&word)),
            u8::from(ha(&word)),
            u8::from(prefix(&word))
        );
    }
}
