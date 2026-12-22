use kfind::{Engine, InputScope, ResourceBundle, SearchQueryOptions, SourceOptions};
use serde_json::Value;
#[cfg(allocations)]
mod measure {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static BYTES: AtomicUsize = AtomicUsize::new(0);
    struct Counter;
    // SAFETY: forward every pointer and layout unchanged to the system allocator.
    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }
    #[global_allocator]
    static ALLOCATOR: Counter = Counter;
    pub fn take() -> (usize, usize) {
        (CALLS.swap(0, Relaxed), BYTES.swap(0, Relaxed))
    }
}
use std::{
    fs,
    hint::black_box,
    io::{self, BufRead},
    path::PathBuf,
    time::Instant,
};
fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let read = |p: &str| fs::read(dir.join(p)).unwrap();
    if std::env::args().nth(2).as_deref() == Some("phases") {
        phases(&dir);
        return;
    }
    let mut e = Engine::with_resources(ResourceBundle {
        full_pos: Some(&read("lexicon.bin")),
        component: Some(read("morphology-component-compact.kfc")),
        enriched_predicates: Some(std::str::from_utf8(&read("predicates.enriched.tsv")).unwrap()),
    })
    .unwrap();
    e.load_predicate_frames(&read("krdict.kfpf")).unwrap();
    let rows: Vec<Value> = io::stdin()
        .lock()
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();
    if std::env::args_os()
        .nth(2)
        .is_some_and(|arg| arg == "reject")
    {
        // 자동 문자열만 남은 질의가 Precise에서 거절되는 비용을 따로 잰다.
        let start = Instant::now();
        for row in &rows {
            let query = row["query"].as_str().unwrap();
            assert!(matches!(
                e.compile(
                    query,
                    SearchQueryOptions {
                        precise: true,
                        ..Default::default()
                    }
                ),
                Err(kfind::SearchCompileError::Policy(
                    kfind::SearchPolicyError::RequiresMorphology
                ))
            ));
        }
        println!("{} {}", rows.len(), start.elapsed().as_nanos());
        return;
    }
    for precise in [false, true] {
        for mode in ["details", "matches", "first", "count", "new"] {
            let mut previous = None;
            let mut times = Vec::with_capacity(rows.len());
            let mut total = 0;
            #[cfg(allocations)]
            let mut allocation = (0, 0);
            for row in &rows {
                let q = row["query"].as_str().unwrap();
                let x = row["text"].as_str().unwrap();
                let options = SourceOptions {
                    scope: InputScope::Raw,
                    details: mode == "details",
                    ..Default::default()
                };
                let before = Instant::now();
                #[cfg(allocations)]
                measure::take();
                if mode == "new"
                    || previous
                        .as_ref()
                        .is_none_or(|(name, _): &(&str, _)| *name != q)
                {
                    previous = Some((
                        q,
                        e.compile(
                            q,
                            SearchQueryOptions {
                                precise,
                                ..Default::default()
                            },
                        )
                        .unwrap(),
                    ));
                }
                let m = &previous.as_ref().unwrap().1;
                #[cfg(allocations)]
                if mode != "new" {
                    measure::take();
                }
                let start = if mode == "new" {
                    before
                } else {
                    Instant::now()
                };
                total += match mode {
                    "first" => black_box(m.search_first(x, options)).matches.len(),
                    "count" => {
                        let mut n = 0;
                        let _ = black_box(m.visit_matches(x, options, |_| {
                            n += 1;
                            true
                        }));
                        n
                    }
                    _ => black_box(m.search(x, options)).matches.len(),
                };
                times.push(start.elapsed().as_nanos());
                #[cfg(allocations)]
                {
                    let (calls, bytes) = measure::take();
                    allocation.0 += calls;
                    allocation.1 += bytes;
                }
            }
            times.sort_unstable();
            let n = times.len();
            assert!(n > 0, "입력 행이 필요합니다");
            #[cfg(allocations)]
            eprintln!("{precise} {mode} {} {}", allocation.0, allocation.1);
            println!(
                "{precise} {mode} {total} {} {} {}",
                times.iter().sum::<u128>(),
                times[n / 2],
                times[(n * 95).div_ceil(100) - 1]
            );
        }
    }
}

fn measure<T>(name: &str, count: usize, mut run: impl FnMut() -> T) -> T {
    #[cfg(allocations)]
    measure::take();
    let start = Instant::now();
    for _ in 1..count {
        black_box(run());
    }
    let value = black_box(run());
    let ns = start.elapsed().as_nanos();
    #[cfg(allocations)]
    let (calls, bytes) = measure::take();
    #[cfg(not(allocations))]
    let (calls, bytes) = (0, 0);
    println!("{name} {count} {ns} {calls} {bytes}");
    value
}

fn phases(dir: &std::path::Path) {
    let read = |p: &str| fs::read(dir.join(p)).unwrap();
    let full = read("lexicon.bin");
    let mut component = Some(read("morphology-component-compact.kfc"));
    let enriched = fs::read_to_string(dir.join("predicates.enriched.tsv")).unwrap();
    let frames = read("krdict.kfpf");
    measure("parse", 1, || {
        kfind_data::parse_predicates_tsv("enriched", &enriched).unwrap()
    });
    let engine = measure("init", 1, || {
        let mut e = Engine::with_resources(ResourceBundle {
            full_pos: Some(&full),
            component: component.take(),
            enriched_predicates: Some(&enriched),
        })
        .unwrap();
        e.load_predicate_frames(&frames).unwrap();
        e
    });
    let miss = "바람이 분다. ".repeat(4096);
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let q = row["query"].as_str().unwrap();
        let text = row["text"].as_str().unwrap();
        let compile = || {
            engine
                .compile(
                    q,
                    SearchQueryOptions {
                        derived: true,
                        ..Default::default()
                    },
                )
                .unwrap()
        };
        let options = SourceOptions {
            scope: InputScope::Raw,
            details: true,
            ..Default::default()
        };
        let matcher = measure(&format!("{q}/cold"), 1, compile);
        let first = measure(&format!("{q}/first"), 1, || matcher.search(text, options));
        let next = measure(&format!("{q}/reuse"), 100, || matcher.search(text, options));
        assert_eq!(format!("{first:?}"), format!("{next:?}"));
        measure(&format!("{q}/repeat"), 100, compile);
        measure(&format!("{q}/miss"), 5, || matcher.search(&miss, options));
    }
}
