//! 최소 프로필을 사용하는 독립 실행 파일에서만 할당 요청을 센다.
use kfind::{Engine, SourceOptions};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Count;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOC: Count = Count;

// SAFETY: 각 할당과 해제를 같은 레이아웃으로 System에 전달한다.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let query = args.next().unwrap_or_else(|| "v:걷다".to_owned());
    let matcher = Engine::new()
        .unwrap()
        .compile(&query, Default::default())
        .unwrap();
    let input = args.next();
    let text = input
        .as_deref()
        .unwrap_or("걸었다 걷고 있었다 걷지 않았다 걷어붙였다 걸으셨다");
    for mode in 0..4 {
        let matcher = if mode == 3 {
            matcher.with_morphology()
        } else {
            matcher.clone()
        };
        for i in 0..=21 {
            CALLS.store(0, Relaxed);
            BYTES.store(0, Relaxed);
            let start = std::time::Instant::now();
            let mut count = 0;
            for _ in 0..100 {
                let result = matcher.search(
                    text,
                    SourceOptions {
                        details: mode != 0,
                        ..Default::default()
                    },
                );
                count += result.matches.len();
                if mode >= 2 {
                    for hit in &result.matches {
                        for atom in &hit.routed.matched.atoms {
                            for origin in &atom.origins {
                                let analysis = matcher.analysis(0, origin.analysis_index).unwrap();
                                if mode == 3 {
                                    black_box(analysis.located_evidence(
                                        &origin.rule_path,
                                        &text[atom.token.clone()],
                                        false,
                                        &[],
                                        atom.token.start,
                                        false,
                                        |range| text[range].to_owned(),
                                    ));
                                    continue;
                                }
                                black_box(analysis.evidence(
                                    &origin.rule_path,
                                    &text[atom.token.clone()],
                                    false,
                                    &[],
                                ));
                            }
                        }
                    }
                }
                black_box(result);
            }
            let elapsed = start.elapsed().as_nanos();
            let calls = CALLS.load(Relaxed);
            let bytes = BYTES.load(Relaxed);
            if i > 0 {
                println!("{mode} {count} {calls} {bytes} {elapsed}");
            }
        }
    }
}
