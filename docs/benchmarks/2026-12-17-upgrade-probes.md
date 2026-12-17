# 검색 판정과 세션 할당 계측

[검색 비교](2026-12-17-upgrade-review.md)의 판정 계측과 할당 계측은 시간 측정과
각각 별도 프로세스에서 수행했다.

## Precise 판정

B의 별도 체크아웃에서 아래 위치에 출력을 추가하고 비교용 실행기를 빌드한다.
원래 Smart 행과 같은 순번의 Precise 행 사이에서 enter, decision, support를
순서대로 읽는다. 제거 때는 support가 없다. enter 두 열은 명사화와 관형 수요다.
support 두 열은 관측 대안 수와 질의 출처를 지지하지 않는 경로의 존재 여부다.

```sh
python3 tools/release/parity/build.py upgrade "$TRACE"
"$TRACE/target/upgrade" "$DB" < target/input.jsonl 2>&1 | tee target/trace.log | wc -l
```

```diff
diff --git a/crates/kfind-matcher/src/morph/contextual_evidence.rs b/crates/kfind-matcher/src/morph/contextual_evidence.rs
index baba330ae..01f1b70c5 100644
--- a/crates/kfind-matcher/src/morph/contextual_evidence.rs
+++ b/crates/kfind-matcher/src/morph/contextual_evidence.rs
@@ -627,4 +627,5 @@ impl MorphMatcher {
                 let full_token = matched.span == atom.token;
                 let decision = verify(atom, full_token);
+                eprintln!("decision {:?} {:?}", matched.span,decision.as_ref().map(|x|x.1));
                 if observe_status(atom) {
                     status = status.max(observation_status(&decision));
@@ -636,4 +637,5 @@ impl MorphMatcher {
                     let evidence = observe.as_mut().map(|observe| {
                         let observation = observe(atom, full_token);
+                        eprintln!("support {:?}",observation.as_ref().map(|x| (x.0.len(),x.0.iter().any(|a|a.supports_query_origin==Some(false)))));
                         let status = observation_status(&observation);
                         crate::robust::PrecisionObservation::project(
@@ -738,4 +740,5 @@ impl MorphMatcher {
                 return Ok((Vec::new(), ContextualDisposition::Retain, None, None));
             }
+            if matches_only {eprintln!("enter {} {}",demand.nominalization,demand.adnominal_head.is_some());}
             let can_extend_frame_window = || {
                 demand.object_frame
```

## 세션 메모리

아래 코드를 target/session_alloc.rs로 저장하고 [비교 빌드](../../tools/release/parity/README.md)
뒤 실행한다. System에 전달한 포인터와 Layout은 그대로 되돌려 주고 성공한 할당만 센다.
PEAK는 요청 바이트 순증의 최댓값이며 운영체제의 RSS는 별도 측정이다.

```sh
for d in "$A" "$B"; do
  rustc -O --edition 2024 -L dependency="$d/target/release/deps" \
    --extern kfind="$d/target/release/libkfind.rlib" target/session_alloc.rs -o "$d/target/session_alloc"
  "$d/target/session_alloc"
done
```

```rust
use kfind::{Engine, InputScope, ResourceBundle, SourceOptions};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
struct Probe;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static BIG: AtomicUsize = AtomicUsize::new(0);
static TOTAL: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
fn grow(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    TOTAL.fetch_add(size, Relaxed);
    BIG.fetch_max(size, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
}
unsafe impl GlobalAlloc for Probe {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            grow(l.size())
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let out = unsafe { System.realloc(p, l, n) };
        if !out.is_null() {
            LIVE.fetch_sub(l.size(), Relaxed);
            grow(n)
        }
        out
    }
}
#[global_allocator]
static A: Probe = Probe;
fn main() {
    let read = |file: &str| std::fs::read(format!("target/sdk/share/kfind/{file}")).unwrap();
    let engine = Engine::with_resources(ResourceBundle {
        full_pos: Some(&read("lexicon.bin")),
        component: Some(read("morphology-component-compact.kfc")),
        enriched_predicates: Some(std::str::from_utf8(&read("predicates.enriched.tsv")).unwrap()),
    })
    .unwrap();
    let m = engine.compile("v:걷다", Default::default()).unwrap();
    let short = "길을 걸었다.\n";
    for n in [1, 16, 1024, 8192, 1] {
        let line = format!("{} 걸었다.\n", "길을".repeat(n));
        let mut session = m.session(
            SourceOptions {
                scope: InputScope::Raw,
                ..Default::default()
            },
            1024 * 1024,
        );
        let mut count = 0;
        let mut emit = |_: u64, _: &str, _| {
            count += 1;
            true
        };
        session.push(short, false, &mut emit).unwrap();
        let initial = LIVE.load(Relaxed);
        PEAK.store(initial, Relaxed);
        BIG.store(0, Relaxed);
        TOTAL.store(0, Relaxed);
        CALLS.store(0, Relaxed);
        session.push(&line, false, &mut emit).unwrap();
        let peak = PEAK.load(Relaxed) - initial;
        let big = BIG.load(Relaxed);
        let total = TOTAL.load(Relaxed);
        let calls = CALLS.load(Relaxed);
        let after = LIVE.load(Relaxed) - initial;
        let pending = session.pending_bytes();
        for _ in 0..100 {
            session.push(short, false, &mut emit).unwrap();
        }
        let retained = LIVE.load(Relaxed) - initial;
        let pending2 = session.pending_bytes();
        session.push("", true, &mut emit).unwrap();
        assert_eq!(count, 102);
        drop(session);
        println!(
            "{n} {calls} {total} {peak} {big} {pending} {after} {pending2} {retained} {} {count}",
            LIVE.load(Relaxed).cast_signed() - initial.cast_signed()
        );
    }
}
```

반복 수, 요청 수, 누적 바이트, 순증 최고, 단일 최대, 긴 행 직후 대기와 순증,
짧은 100행 뒤 대기와 순증, 종료 후 순증, 적중 수 순이다. 최초 짧은 행의
100회 후 값에는 프로세스 최초 초기화 비용도 포함된다.

```text
A
1 96 19688 9081 3200 24 24 24 394800 394752 102
16 133 24688 9064 3072 204 204 24 204 -24 102
1024 128 36343 21032 12324 12300 12300 24 12300 -24 102
8192 128 122359 107048 98340 98316 98316 24 98316 -24 102
1 94 13288 5881 3072 24 24 24 24 -24 102
B
1 93 26290 9761 3200 24 24 24 394800 394752 102
16 145 27730 9064 3072 204 204 24 204 -24 102
1024 1058 339950 21032 12324 12300 12300 24 12300 -24 102
8192 7572 2563153 107048 98340 98316 98316 24 98316 -24 102
1 89 13490 5913 3072 24 24 24 24 -24 102
```
