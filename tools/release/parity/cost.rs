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
