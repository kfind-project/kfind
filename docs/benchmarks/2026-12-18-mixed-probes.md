# 혼합 표기 재현 프로그램

A ebdaac7c04e8c34efe00f1c8d8e8952405f969f7 (v2.3.0), B 625c854f3fc5fecf570c79d0a0c6b46c673bad6d (시작 main), C c86c950d458006804111eb6ae45fcfe5a986d137 ([제품 PR](https://github.com/kfind-project/kfind/pull/1798)).

[판정과 명령](2026-12-18-mixed.md), [반복별 값](2026-12-18-mixed-series.md).
[공통 비교 프로그램](2026-12-17-preflight-probes.md)의 session_alloc.rs, sql_compare.rs,
sql_build.py와 입력 복원 절차를 사용한다. 이번 B 경로는 target/mix-b다.
아래 코드 블록의 경로는 C 기준이다. 계측용 diff는 별도 B 또는 C 체크아웃에만 적용한다.
diff에서 공백만 있는 문맥 행은 빈 줄로 표시했다. m2db.mjs는 tools/database/test-resume.mjs를
복사해 표시된 구간을 바꾼다. m2db.sh는 tools/database/cancel.sh의 호출 경로를
tools/database/test-resume.mjs에서 target/m2db.mjs로 바꾼 사본이다.


## target/lengths.rs

```rust
use kfind::{Engine, InputScope, ResourceBundle, SourceOptions};
use std::time::Instant;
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
    let opts = SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    };
    for n in [1,16,128,256,512,1024,2048,4096,8192,16384,32768,65536] {
        let line = format!("{} 걸었다.\n", "길을".repeat(n));
        for reuse in [false, true] {
            let mut session = m.session(opts, 1024 * 1024);
            let mut hits = 0;
            let mut emit = |_: u64, _: &str, _| {
                hits += 1;
                true
            };
            session.push(short, false, &mut emit).unwrap();
            let repeat = if n <= 16 {100} else if n <=8192 {5} else if n==65536 {1} else {2};assert_eq!(line.len(),n*12+12);
            let mut push=0;
            for _ in 0..repeat {
                let start=Instant::now();if reuse {
                    session.push(&line, false, &mut emit).unwrap();
                } else {
                    m.session(opts, 1024 * 1024)
                        .push(&line, true, &mut emit)
                        .unwrap();
                }
                push+=start.elapsed().as_nanos();
            }
            let flush=Instant::now(); session.push("", true, &mut emit).unwrap();
            let ns = push/repeat;let end=flush.elapsed().as_nanos();
            assert_eq!(hits, repeat + 1);
            println!("line {n} {reuse} {ns} {end}");
        }
    }
}
```

## target/m2cold.rs

```rust
use kfind::{Engine, InputScope, ResourceBundle, SourceOptions};
use std::time::Instant;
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
    let opts = SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    };
    for n in [8192] {
        let line = format!("{} 걸었다.\n", "길을".repeat(n));
        for reuse in [true] {
            let mut session = m.session(opts, 1024 * 1024);
            let mut hits = 0;
            let mut emit = |_: u64, _: &str, _| {
                hits += 1;
                true
            };
            session.push(short, false, &mut emit).unwrap();
            let repeat = 1;assert_eq!(line.len(),n*12+12);
            let mut push=0;
            for _ in 0..repeat {
                let start=Instant::now();if reuse {
                    session.push(&line, false, &mut emit).unwrap();
                } else {
                    m.session(opts, 1024 * 1024)
                        .push(&line, true, &mut emit)
                        .unwrap();
                }
                push+=start.elapsed().as_nanos();
            }
            let flush=Instant::now(); session.push("", true, &mut emit).unwrap();
            let ns = push/repeat;let end=flush.elapsed().as_nanos();
            assert_eq!(hits, repeat + 1);
            println!("line {n} {reuse} {ns} {end}");
        }
    }
}
```

## target/m2hot.rs

```rust
use kfind::{Engine, InputScope, ResourceBundle, SourceOptions};
use std::time::Instant;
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
    let opts = SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    };
    for n in [8192] {
        let line = format!("{} 걸었다.\n", "길을".repeat(n));
        for (i,reuse) in [true,false,true].into_iter().enumerate() {
            let mut session = m.session(opts, 1024 * 1024);
            let mut hits = 0;
            let mut emit = |_: u64, _: &str, _| {
                hits += 1;
                true
            };
            session.push(short, false, &mut emit).unwrap();
            let repeat = 1;assert_eq!(line.len(),n*12+12);
            let mut push=0;
            for _ in 0..repeat {
                let start=Instant::now();if reuse {
                    session.push(&line, false, &mut emit).unwrap();
                } else {
                    m.session(opts, 1024 * 1024)
                        .push(&line, true, &mut emit)
                        .unwrap();
                }
                push+=start.elapsed().as_nanos();
            }
            let flush=Instant::now(); session.push("", true, &mut emit).unwrap();
            let ns = push/repeat;let end=flush.elapsed().as_nanos();
            assert_eq!(hits, repeat + 1);
            if i==0 {continue};println!("line {n} {reuse} {ns} {end}");
        }
    }
}
```

## target/m2once.rs

```rust
use kfind::{Engine, InputScope, ResourceBundle, SourceOptions};
use std::time::Instant;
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
    let opts = SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    };
    for n in [8192] {
        let line = format!("{} 걸었다.\n", "길을".repeat(n));
        for reuse in [false, true] {
            let mut session = m.session(opts, 1024 * 1024);
            let mut hits = 0;
            let mut emit = |_: u64, _: &str, _| {
                hits += 1;
                true
            };
            session.push(short, false, &mut emit).unwrap();
            let repeat = 1;assert_eq!(line.len(),n*12+12);
            let mut push=0;
            for _ in 0..repeat {
                let start=Instant::now();if reuse {
                    session.push(&line, false, &mut emit).unwrap();
                } else {
                    m.session(opts, 1024 * 1024)
                        .push(&line, true, &mut emit)
                        .unwrap();
                }
                push+=start.elapsed().as_nanos();
            }
            let flush=Instant::now(); session.push("", true, &mut emit).unwrap();
            let ns = push/repeat;let end=flush.elapsed().as_nanos();
            assert_eq!(hits, repeat + 1);
            println!("line {n} {reuse} {ns} {end}");
        }
    }
}
```

## target/m2prior.rs

```rust
use kfind::{Engine, InputScope, ResourceBundle, SourceOptions};
use std::time::Instant;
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
    let opts = SourceOptions {
        scope: InputScope::Raw,
        ..Default::default()
    };
    for n in [1,8192] {
        let line = format!("{} 걸었다.\n", "길을".repeat(n));
        for reuse in [false, true] {
            let mut session = m.session(opts, 1024 * 1024);
            let mut hits = 0;
            let mut emit = |_: u64, _: &str, _| {
                hits += 1;
                true
            };
            session.push(short, false, &mut emit).unwrap();
            let repeat = 1;assert_eq!(line.len(),n*12+12);
            let mut push=0;
            for _ in 0..repeat {
                let start=Instant::now();if reuse {
                    session.push(&line, false, &mut emit).unwrap();
                } else {
                    m.session(opts, 1024 * 1024)
                        .push(&line, true, &mut emit)
                        .unwrap();
                }
                push+=start.elapsed().as_nanos();
            }
            let flush=Instant::now(); session.push("", true, &mut emit).unwrap();
            let ns = push/repeat;let end=flush.elapsed().as_nanos();
            assert_eq!(hits, repeat + 1);
            println!("line {n} {reuse} {ns} {end}");
        }
    }
}
```

## target/m2bench.py

```python
import importlib.util,subprocess,json,sys,pathlib,types,os,statistics
from pathlib import Path
s=importlib.util.spec_from_file_location("run","scripts/benchmark-release-search.py")
b=importlib.util.module_from_spec(s);s.loader.exec_module(b)
dirs={'A':Path('target/p0-a'),'B':Path('target/mix-b'),'C':Path('.')}
args=types.SimpleNamespace(data=Path('target/sdk/share/kfind'),**{k:d/'target/release/kfind' for k,d in dirs.items()})
for name in sys.argv[1:]:
 if name=='native':
  for i in range(22):
   for k in 'ABC' if i%2 else 'CBA':
    p=subprocess.run(['/usr/bin/time','-l',dirs[k]/'target/lengths'],capture_output=True,text=True,check=True)
    rss=next(int(l.split()[0]) for l in p.stderr.splitlines() if 'maximum resident' in l)
    for line in p.stdout.splitlines():
     q,n,r,t,f=line.split()
     print(json.dumps(dict(case=q,i=i,k=k,n=int(n),reuse=r=='true',ns=int(t),flush=int(f),rss=rss)),flush=True)
 elif name in ('mixed','nfc','nfd'):
  t={'mixed':'길을 걸었다.','nfc':'길을 걸었다.','nfd':b.unicodedata.normalize("NFD","길을 걸었다.")}[name]
  b.measure(args,name,((t+'\n')*1000).encode(),'v:걷다',['--raw','--count'],'ABC')
 else:
  data=''.join(r['text']+'\n' for r in sorted(map(json.loads,open("target/review-input.jsonl")),key=lambda r:r['index']) if r['group']=='dev').encode()
  if name=='natural':b.measure(args,name,data,'v:가다',['--raw','--json'],'ABC');continue
  with b.tempfile.TemporaryFile() as stream:
   n,tail=divmod(1<<30,len(data))
   for _ in range(n):stream.write(data)
   stream.write(b' '*(tail-1)+b'\n')
   with b.mmap.mmap(stream.fileno(),0,access=b.mmap.ACCESS_READ) as src:
    for scope,flags,query in [('raw',['--raw'],'XYZMISS'),('text',['--text'],'XYZMISS'),('auto',[],'대한민국')]:
     b.measure(args,scope,src,query,flags+['--literal'],'ABC',scope=='raw',21)
```

## target/m2wasm.mjs

```js
import assert from "node:assert/strict";
const engines = [];
for(const [label,path] of [["A","./p0-a"],["B","./mix-b"],["C",".."]]){
 const {createKfind}=await import(path+"/packages/kfind/node.js");
 const e=await createKfind({resourceProfile:"standard"});
 engines.push([label,e,await e.compile("v:걷다")]);
}
for(const n of [1,16,128,256,512,1024,2048,4096,8192,16384,32768,65536]){
 const t="길을".repeat(n)+" 걸었다.\n";
 assert.equal(Buffer.byteLength(t),n*12+12);let expected;
 for(let i=0;i<=21;i++){
  for(const [label,e,m] of i%2?engines:engines.toReversed()){
   const start=performance.now();
   const r=m.search(t,{scope:"raw"});
   const elapsed=performance.now()-start;
   assert.equal(r.matches.length,1);
   assert.equal(r.progress.verification,"complete");
   expected??=r;
   assert.deepEqual(r,expected);
   console.log(n,i,label,elapsed);
  }
 }
}
for(const [label,e,m] of engines){m.free();e.free()}
```

## target/m2short.mjs

```js
import {createHash} from "node:crypto";
import assert from "node:assert/strict";
const engines = [];
for(const [label,path] of [["A","./p0-a"],["B","./mix-b"],["C",".."]]){
 const {createKfind}=await import(path+"/packages/kfind/node.js");
 const e=await createKfind({resourceProfile:"standard"});
 engines.push([label,e,await e.compile("v:걷다")]);
}
for(const n of [1,16,128,256,512,1024,2048,4096,8192,16384,32768,65536]){
 const t="길을".repeat(n)+" 걸었다.\n";
 assert.equal(Buffer.byteLength(t),n*12+12);let expected;
 for(const [label,e,m] of engines){
  let r=m.search(t,{scope:"raw"});
  console.error(n,label,createHash('sha256').update(JSON.stringify(r)).digest('hex'));
  if(n<=16) for(let j=0;j<300;j++)m.search(t,{scope:"raw"});
 }
 if(n>16)continue;
 for(let i=0;i<=21;i++){
  for(const [label,e,m] of i%2?engines:engines.toReversed()){
   const start=performance.now();
   let r;for(let j=0;j<100;j++)r=m.search(t,{scope:"raw"});
   const elapsed=performance.now()-start;
   assert.equal(r.matches.length,1);
   assert.equal(r.progress.verification,"complete");
   expected??=r;
   assert.deepEqual(r,expected);
   console.log(n,i,label,elapsed/100);
  }
 }
}
for(const [label,e,m] of engines){m.free();e.free()}
```

## target/m2cases.rs

```rust
use kfind::{
    CompileOptions, Engine, InputScope, NormalizationMode, ResourceBundle, SearchMode,
    SearchQueryOptions, SourceOptions, expert::EngineExt,
};
fn main() {
    let read = |p: &str| std::fs::read(format!("target/sdk/share/kfind/{p}")).unwrap();
    let mut e = Engine::with_resources(ResourceBundle {
        full_pos: Some(&read("lexicon.bin")),
        component: Some(read("morphology-component-compact.kfc")),
        enriched_predicates: Some(std::str::from_utf8(&read("predicates.enriched.tsv")).unwrap()),
    })
    .unwrap();
    e.load_predicate_frames(&read("krdict.kfpf")).unwrap();
    let mut data = vec![
        String::new(),
        "🙂a\u{301}\u{302}거ㄹ ᆯ ᄀᅠ ᄫ\r\n".into(),
        "걸었다 ".repeat(100),
        "걸었다 ".repeat(100),
        "길을 ".repeat(200),
        "길을".repeat(8192),
    ];
    for n in [1, 12, 128, 1024] {
        let lemma = "사용자".repeat(n.min(12));
        data.push("사용자".repeat(n.min(12)));
        let prefix = "길을".repeat(n);
        for sep in ["", " ", "\r\n"] {
            for word in [
                "걸었다",
                "걸었다",
                "걸었다",
                "걸었다",
                "걸었다",
                "읽었다",
                "읽었다",
                &lemma,
            ] {
                data.push(format!("{prefix}{sep}{word}"));
                data.push(format!("{word}{sep}{prefix}{sep}{word} {prefix}"));
            }
        }
    }
    for n in [
        34, 35, 36, 37, 38, 126, 127, 128, 129, 130, 254, 255, 256, 257, 258,
    ] {
        data.push(format!("{}걸었다 {}걸었다", "x".repeat(n), "x".repeat(n)));
    }
    for q in [
        "v:걷다",
        "v:읽다",
        "(v:걷다|v:걸다)",
        "n:사용자",
        &format!("n:{}", "사용자".repeat(12)),
        "걸었다",
    ] {
        let lit = q == "걸었다";
        for precise in [false, true] {
            if lit && precise {
                continue;
            }
            let m = e
                .compile(
                    q,
                    SearchQueryOptions {
                        mode: if lit {
                            SearchMode::Literal
                        } else {
                            Default::default()
                        },
                        precise,
                        ..Default::default()
                    },
                )
                .unwrap();
            for t in &data {
                let opt = SourceOptions {
                    scope: InputScope::Raw,
                    details: true,
                    ..Default::default()
                };
                let out = m.search(t, opt);
                let first = m.search_first(t, opt);
                assert_eq!(first.matches.first(), out.matches.first());
                println!(
                    "{:?} {:?} {:?} {:?}",
                    out.progress, out.matches, first.progress, first.matches
                );
            }
        }
        if !lit {
            for normalization in [
                NormalizationMode::Canonical,
                NormalizationMode::None,
                NormalizationMode::Nfc,
            ] {
                let m = e
                    .compile_morphology(
                        q,
                        &CompileOptions {
                            normalization,
                            ..Default::default()
                        },
                    )
                    .unwrap();
                for t in &data {
                    println!("{:?}", m.find_all_with_routes(t.as_bytes()));
                }
            }
        }
    }
}
```

## target/fresh.rs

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

        let initial = LIVE.load(Relaxed);
        PEAK.store(initial, Relaxed);
        BIG.store(0, Relaxed);
        TOTAL.store(0, Relaxed);
        CALLS.store(0, Relaxed);
        session.push(&line, true, &mut emit).unwrap();
        let peak = PEAK.load(Relaxed) - initial;
        let big = BIG.load(Relaxed);
        let total = TOTAL.load(Relaxed);
        let calls = CALLS.load(Relaxed);
        let after = LIVE.load(Relaxed) - initial;
        let pending = session.pending_bytes();drop(session);let mut session=m.session(SourceOptions{scope: InputScope::Raw,..Default::default()},1024*1024);
        for _ in 0..100 {
            session.push(short, false, &mut emit).unwrap();
        }
        let retained = LIVE.load(Relaxed) - initial;
        let pending2 = session.pending_bytes();
        session.push("", true, &mut emit).unwrap();
        assert_eq!(count, 101);
        drop(session);
        println!(
            "{n} {calls} {total} {peak} {big} {pending} {after} {pending2} {retained} {} {count}",
            LIVE.load(Relaxed).cast_signed() - initial.cast_signed()
        );
    }
}
```

## target/block_probe.rs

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
        eprintln!("start {n}");session.push(&line, false, &mut emit).unwrap();
        eprintln!("end");let peak = PEAK.load(Relaxed) - initial;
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

## target/measurewasm.mjs

```js
let times=[],pages=[];
globalThis.measure_stage=(i,size)=>{times[i]=performance.now();pages[i]=size};
const k=await import("./wasm-cost/packages/kfind/node.js");
const e=await k.createKfind({resourceProfile:"standard"}),m=await e.compile("v:걷다");
for(const n of [1,16,1024,8192,65536,1]){
 const text="길을".repeat(n)+" 걸었다.\n";
 for(let i=0;i<22;i++){
  times[0]=performance.now();
  const r=m.search(text,{scope:"raw"});
  times[4]=performance.now();
  if (r.matches.length!==1)throw Error();
  console.log(n,i,...times.slice(1).map((x,j)=>Math.round((x-times[j])*1e6)),...pages.slice(1))
 }
}
m.free();e.free();
```

## target/m2sql.py

```python
import json,subprocess
programs=["target/p0-a","target/mix-b","."]
for i in range(22):
 for d in programs if i%2 else programs[::-1]:
  rows=subprocess.check_output([d+"/target/bundled","target/scales/stable-1.db","--scale"])
  for row in map(json.loads,rows.splitlines()):
   print(json.dumps(dict(i=i,side=d,**row),ensure_ascii=False))
  import sys
  sys.stdout.flush()
```

## target/m2sql.rs

```rust
use std::error::Error;
use std::ops::ControlFlow;
use std::sync::Barrier;
use std::time::Instant;

use kfind::expert::EngineExt;
use kfind::{BoundaryPolicy, CompileOptions, Engine, NormalizationMode};
use kfind_sqlite::{IndexedStore, SearchMode};
use rusqlite::{Connection, OpenFlags};
use serde_json::json;

fn main() -> Result<(), Box<dyn Error>> {


    let mut db=Connection::open_in_memory()?;
    IndexedStore::create(&mut db)?;
    let store=IndexedStore::open(&db)?;
    for (i,t) in ["길을 걸었다","읽었다","걸었다","걸었다","걸었다","길을",""].iter().enumerate(){
        store.upsert(i as i64+1,t)?;
    }
    let engine = Engine::new()?;
    for q in ["v:걷다","v:읽다","n:길","lit:길"] {
        let m=engine.compile_morphology(q,&CompileOptions{normalization:NormalizationMode::Canonical,boundary:BoundaryPolicy::Any,..Default::default()})?;
        let mut gold=Vec::new();
        let mut real=Vec::new();
        for (mode,v) in [(SearchMode::Scan,&mut gold),(SearchMode::Indexed,&mut real)]{
            assert!(store.search(&m,mode,|doc|{v.push(doc);ControlFlow::Continue(())})?.exhausted);
        }
        assert_eq!(gold,real);assert!(!gold.is_empty());
        println!("{} {:?}",q,real.iter().map(|doc|doc.id).collect::<Vec<_>>());
    }
    Ok(())
}
```

## target/m2-cli.py

```python
from pathlib import Path
import subprocess,os,unicodedata,json,tempfile,shutil
root=Path.cwd()
with tempfile.TemporaryDirectory() as temp:
 d=Path(temp)
 env=dict(PATH=str(root/'target/runtime/node_modules/.bin')+':/usr/bin:/bin',HOME=temp)
 for file in ('target/m2-install/target/env/bin/kfind','target/m2user/node_modules/.bin/kfind'):
  exe=root/file
  def run(*args,data=b''):
   return subprocess.run([exe,*args],input=data,capture_output=True,cwd=d,env=env)
  args=['--raw','--json','v:걷다']
  data="걸었다\r\n".encode()
  for name in ['한 글.txt',unicodedata.normalize("NFD",'한 글.txt'),None]:
   if name:
    path=d/name;path.write_bytes(data);r=run(*args,path)
   else:r=run(*args,data=data)
   assert r.returncode==0 and not r.stderr,(r.stdout,r.stderr)
   row=json.loads(r.stdout.splitlines()[0])
   if 'spans' in row:assert row['spans'][0]['token']==dict(start=0,end=12)
   else:assert row['start']==0 and row['end']==4
  for label,opts,buf in [('no',args,b'x'),('empty',args,b''),('bad-query',['--raw',''],data),('bad-bytes',['--encoding','utf-8',*args],b'\xff\x80'),('missing',[*args,'absent.txt'],b'')]:
   r=run(*opts,data=buf)
   print(file,label,r.returncode,len(r.stdout),r.stderr[:100],flush=True)
  raw=d/'output.txt';raw.write_bytes(data*20000)
  p=subprocess.Popen([exe,*args,raw],stdout=subprocess.PIPE,stderr=subprocess.PIPE,cwd=d,env=env)
  assert p.stdout.readline();p.stdout.close()
  print(file,'pipe',p.wait(),p.stderr.read()[:130],flush=True)
  if 'env' in file:
   for test in ('missing','corrupt'):
    if test=='corrupt':
     for src in (root/'target/m2-install/target/sdk/share/kfind').glob('*'):
      if src.is_file():shutil.copyfile(src,d/src.name)
     # Incompatible binary header must be rejected.
     path=d/'lexicon.bin';body=path.read_bytes();path.write_bytes(b'BAD!'+body[4:])
    r=run('--data-dir',temp,'--resource-profile','full',*args,data=data)
    print(test,r.returncode,r.stderr[:180],flush=True)
    assert r.returncode==2 and r.stderr
```

## target/browser/main.js

```js
import * as kfind from "@kfind/kfind";window.kfind=kfind;
```

## target/browser/index.html

```html
<!DOCTYPE html><meta charset="utf-8"><script type="module" src="/main.js"></script>
```

## target/browser/vite.config.mjs

```js
import wasm from "vite-plugin-wasm";export default {plugins:[wasm()],build:{target:"esnext"},worker:{plugins:()=>[wasm()]}};
```

## target/browser/m2-worker.mjs

```js
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { resolve, extname } from "node:path";
import { chromium, firefox, webkit } from "playwright";
import assert from "node:assert/strict";
let isolated = false;
const server = createServer(async (req, res) => {
  if (isolated) {
    res.setHeader("Cross-Origin-Opener-Policy", "same-origin");
    res.setHeader("Cross-Origin-Embedder-Policy", "require-corp");
  }
  const path = ["/isolated", "/plain"].includes(req.url)
    ? "/index.html"
    : req.url;
  if (!/^\/(index.html|assets\/[\w.-]+)$/.test(path)) {
    res.writeHead(404).end();
    return;
  }
  res.setHeader(
    "Content-Type",
    {
      ".js": "text/javascript",
      ".wasm": "application/wasm",
      ".html": "text/html",
    }[extname(path)] ?? "application/octet-stream",
  );
  res.end(await readFile(resolve("dist" + path)));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
try {
  for (const browser of [chromium, firefox, webkit]) {
    const b = await browser.launch();
    try {
      for (const path of ["plain", "isolated"]) {
        isolated = path === "isolated";
        const p = await b.newPage();
        p.on("pageerror", (e) => console.error(e.message));
        p.on("console", (e) =>
          console.log(browser.name(), e.text().slice(0, 240)),
        );
        p.on("requestfailed", (r) => console.warn(r.url(), r.failure()));
        await p.goto("http://127.0.0.1:" + server.address().port + "/" + path);
        await p.waitForFunction(() => !!window.kfind, null, { timeout: 6000 });
        const results = await p.evaluate(async () => {
          const { createAsyncKfind, createKfind, compileAsync } = window.kfind;
          const options = { mode: "literal" };
          const text = "🙂가 가 가";
          const sync = await createKfind();
          const expected = (await sync.search(text, "가", options)).matches.map(
            (h) => [h.start, h.end],
          );
          sync.free();
          let workers = 0;
          window.Worker = class extends Worker {
            constructor(...args) {
              super(...args);
              workers++;
            }
          };
          const pool = await createAsyncKfind({
            resourceProfile:"standard",
            workers: 1,
            maxPendingRequests: 2,
            maxPendingBytes: 1048576,
          });
          const long = "🙂"+"길을".repeat(65536)+" 걸었다.\n";
          const measured=[];
          try {
            await pool.withMatcher("v:걷다", {}, async m => {
              await m.visitMatchesAsync(long,h=>{measured.push([h.start,h.end]);},{scope:"raw"});
            });
            const pos=long.indexOf("거");
            if (JSON.stringify(measured)!==JSON.stringify([[pos,pos+4]])) throw Error(JSON.stringify(measured));
          }catch(error){await pool.free();throw error;}
          const t = performance.now();
          try {
            let first;
            const spans = [],
              batch = [];
            const stats = await pool.withMatcher("가", options, async (m) => {
              const single = await m.visitMatchesAsync(
                text,
                async (h) => {
                  first ??= performance.now() - t;
                  spans.push([h.start, h.end]);
                  await new Promise((resolve) => setTimeout(resolve, 2));
                },
                undefined,
                { batchSize: 1 },
              );
              await m.visitBatchAsync(
                [text, "가"],
                (i, h) => {
                  batch.push([i, h.start, h.end]);
                },
                undefined,
                { inputCount: 2, inputBytes: 100, batchSize: 2 },
              );
              return single;
            });
            const controller = new AbortController();
            const cancelled = await pool
              .withMatcher("가", options, (m) =>
                m.visitMatchesAsync(
                  "가 ".repeat(5000),
                  () => controller.abort(),
                  undefined,
                  { signal: controller.signal, batchSize: 1 },
                ),
              )
              .then(
                () => false,
                (e) => e.name === "AbortError",
              );
            const after = await pool.withMatcher("가", options, (m) =>
              m.visitMatchesAsync(text, () => true),
            );
            const nfd = await pool.withMatcher(
              "가".normalize("NFD"),
              options,
              (m) =>
                m.visitMatchesAsync("🙂가".normalize("NFD"), (h) => {
                  if (h.start !== 2 || h.end !== 4)
                    throw new Error("NFD offsets");
                }),
            );
            if (nfd.consumed !== 1) throw new Error("NFD");
            const standalone = await compileAsync("가", options);
            const stop = await standalone.visitMatchesAsync(text, () => false);
            standalone.free();
            standalone.free();
            const total = performance.now() - t;
            const reference = await createKfind();
            let comparisons = 0;
            try {
              for (const q of [
                "aa",
                "가",
                "가 가",
                "a_b",
                "🙂",
                "a",
                "aa aa",
                "가".normalize("NFD"),
              ]) {
                const m = await reference.compile(q, options);
                try {
                  await pool.withMatcher(q, options, async (worker) => {
                    for (const input of [
                      "",
                      "aaaaa",
                      "🙂" + q.repeat(3),
                      "// " + q + "\n" + q,
                      "[" + q + "](url) **" + q + "**",
                    ]) {
                      for (const scope of ["raw", "text", "auto", "comments"]) {
                        for (const limit of [undefined, 1, 2, 4]) {
                          const source = {
                            scope,
                            extension: scope === "comments" ? "rs" : "md",
                            limit,
                          };
                          const expected = [],
                            actual = [];
                          const progress = m.visitMatches(
                            input,
                            (h) => expected.push(h),
                            source,
                          );
                          const r = await worker.visitMatchesAsync(
                            input,
                            (h) => actual.push(h),
                            source,
                            { batchSize: 1 },
                          );
                          if (
                            JSON.stringify([expected, progress]) !==
                            JSON.stringify([actual, r.progress])
                          )
                            throw new Error(
                              "batch mismatch " +
                                JSON.stringify([q, input, source]),
                            );
                          comparisons++;
                        }
                      }
                    }
                  });
                } finally {
                  m.free();
                }
              }
              for (const [query, input, opts, scope = "raw"] of [
                ["aa", "🙂aaaaa", options],
                ["걷다", "걸었다. 걷고 있다.", {}],
                [
                  "걷다",
                  "🙂길을 걸었다. 매일 걷고 있다.\r\n".normalize("NFD"),
                  {},
                ],
                [
                  "걷다",
                  'let s = "걷고"; // 길을 걸었다.\r\n/* 매일 걷고 있다. */',
                  {},
                  "comments",
                ],
                [
                  "걷다",
                  "/* 길을 **걸었다**. 매일 걷고 있다. */",
                  {},
                  "comments",
                ],
                [
                  "걷다",
                  "[걸었다][id] 매일 **걷고** 있다.\n\n[id]: /url",
                  {},
                  "auto",
                ],
                ["(길 | 매일) 걷다", "길을 걸었다. 매일 걷고 있다.", {}],
              ]) {
                const source = {
                  details: true,
                  scope,
                  extension: scope === "comments" ? "rs" : "md",
                };
                const expected = await reference.search(input, query, {
                  ...opts,
                  ...source,
                });
                const hits = [];
                if (!expected.matches.length)
                  throw new Error("empty control " + query + input);
                const actual = await pool.withMatcher(query, opts, (m) =>
                  m.visitMatchesAsync(input, (hit) => hits.push(hit), source, {
                    batchSize: 1,
                  }),
                );
                if (
                  JSON.stringify({
                    matches: hits,
                    progress: actual.progress,
                  }) !== JSON.stringify(expected)
                )
                  throw new Error("visitor mismatch: " + query);
              }
              for (const form of ["NFC", "NFD"]) {
                const input = "😀영화 를 봤다. 영화 를 봤다.".normalize(form);
                const opts = { fuzzy: true };
                const source = { scope: "raw", maxPendingMatches: 2 };
                const sync = await reference.compile("n:영화", opts);
                const expected = [],
                  actual = [];
                try {
                  const progress = window.kfind.visitOccurrences(
                    sync,
                    input,
                    (h) => expected.push(h),
                    source,
                  );
                  const r = await pool.withMatcher("n:영화", opts, (m) =>
                    m.visitOccurrencesAsync(
                      input,
                      (h) => actual.push(h),
                      source,
                      { batchSize: 1 },
                    ),
                  );
                  if (
                    actual.length !== 2 ||
                    actual.some((h) => h.alternatives.length !== 1) ||
                    JSON.stringify([actual, r.progress]) !==
                      JSON.stringify([expected, progress])
                  )
                    throw new Error("occurrence mismatch");
                } finally {
                  sync.free();
                }
              }
            } finally {
              reference.free();
            }
            const times = [];
            await pool.withMatcher("가", options, async (m) => {
              const input = "x".repeat(1048576) + "가 ".repeat(1024);
              for (let i = 0; i < 6; i++) {
                const start = performance.now();
                const stat = await m.visitMatchesAsync(input, () => true);
                if (stat.consumed !== 1024) throw new Error("dense count");
                if (i) times.push(performance.now() - start);
              }
            });
            return {
              comparisons,
              isolated: crossOriginIsolated,
              transport: pool.transport,
              expected,
              spans,
              batch,
              cancelled,
              after: after.consumed,
              stopped: stop.stopped,
              first,
              total,
              stats,
              times,
              workers,
            };
          } finally {
            await pool.free();
          }
        });
        console.log(browser.name(), path, JSON.stringify(results));
        assert.equal(results.isolated, path === "isolated");
        assert.equal(results.comparisons, 640);
        assert.equal(results.transport, isolated ? "shared" : "message");
        assert.deepEqual(results.expected, [
          [2, 3],
          [4, 5],
          [6, 7],
        ]);
        assert.deepEqual(results.spans, results.expected);
        assert.equal(results.batch.length, 4);
        assert.equal(results.after, 3);
        assert(results.cancelled && results.stopped);
        assert.equal(results.stats.maxBatchSize, 1);
        await p.close();
      }
    } finally {
      await b.close();
    }
  }
} finally {
  server.close();
}
```

## target/verify_counts.py

```python
import kfind,collections,json,hashlib
from pathlib import Path
with kfind.Engine(resource_profile="full") as e:
 for name in ['water','rights','frozen','law']:
  data=list(map(json.loads,open(f'target/{name}.jsonl')))
  rows=collections.defaultdict(list)
  for i,p,v,hits in map(json.loads,open(f'target/{"ud" if name=="frozen" else name}-results.jsonl')):
   rows[p,data[i]['query']].append((i,v,hits))
  stats=collections.Counter()
  for (p,q),cases in rows.items():
   with e.compile(q,precise=p) as m:
    for i,v,hits in cases:
     t=data[i]['text']
     r=m.count(t,scope="raw")
     first=m.is_match(t,scope="raw")
     assert r.count==len(hits) and r.matched==bool(hits) and r.verification==v and r.enumeration=="complete",(i,p,q,v,r)
     assert first.count==min(len(hits),1) and first.matched==bool(hits),(i,p,q,v,first)
     stats[first.enumeration,first.verification]+=1
  print(name,sum(stats.values()),stats,flush=True)
```

## target/m2report.py

```python
import json,hashlib,collections,statistics as s,sys
from pathlib import Path
D=collections.defaultdict(list)
H=set()
def sha(t):return hashlib.sha256(t).hexdigest()
for file in ['m2final','m2-repeatw','m2big21','m2-confirm','m2-initial','m2-tail','m2-window','m2w-final','m2n-first','m2big','m2short','m2short2','m2short3','m2short4','m2shortopt','m2rotate','m2warm']:
 for l in open('target/'+file+'.log'):
  if l.startswith('{'):
   r=json.loads(l)
   if 'sha' in r:
    H.add((r['case'],r['size'],r['sha']));continue
   name=r['case']
   if 'out' in r:H.add((name+'-stdout-'+r['k'],r['bytes'],r['out']))
   if 'n' in r:
    name=('reuse' if r['reuse'] else 'fresh')+str(r['n'])
    if name=='fresh1':D[file,'rss',r['k']].append(r['rss'])
    D[file,'flush-'+name,r['k']].append(r['flush'])
   elif 'rss' in r:D[file,'rss-'+name,r['k']].append(r['rss'])
   D[file,name,r['k']].append(r['ns'])
  else:
   n,i,k,t=l.split()
   D[file,'wasm'+n,k].append(round(float(t)*1e6))
for file in ['m2cold','m2hot','m2prior','m2once']:
 for r in map(json.loads,open('target/'+file+'.log')):
  if r['n']==8192:
   name='reuse' if r['reuse'] else 'fresh'
   D[file,name,r['k']].append(r['ns'])
   D[file,'flush-'+name,r['k']].append(r['flush'])
for r in map(json.loads,open('target/m2sql.log')):
 k=['target/p0-a','target/mix-b','.'].index(r['side'])
 def push(name,t):D['sql',name,'ABC'[k]].append(t)
 if 'query' in r:
  q=r['query']
  if 'compile' in r:push(q+'/compile',r['compile']);H.add((q,r['rows'],r['hits']))
  else:push(q+'/'+r['mode']+'/'+str(r['iteration']),round(r['seconds']*1e9))
 else:
  name=str(r['workers'])+'/'+r['mode']
  push(name+'/wall',round(r['wallSeconds']*1e9))
  D['sql',name+'/each','ABC'[k]].extend(r['times'])
for i,line in enumerate(open('target/m2wasmstage.log')):
 n,j,*t=map(int,line.split())
 for tag,val in zip(['js','engine','convert','return','pages1','pages2','pages3'],t):D['stage',str(i//22)+'-'+str(n)+'/'+tag,'C'].append(val)
if 'raw' in sys.argv:
 for key,t in sorted(D.items()):print(*key,*t)
 sys.exit()
def stat(a):return '/'.join(f'{x:.3f}' for x in [sorted(a)[round((len(a)-1)*p)] for p in [.25,.5,.75,.95]])
def row(f,n,b=0):
 a=[]
 for k in 'ABC':
  t=D[f,n,k]
  if not t:continue
  t=t[32 if n.endswith('/each') else 1:]
  unit=1 if 'rss' in n or 'pages' in n else 1000
  a.append([v/unit for v in t])
 m=[s.median(t) for t in a]
 print(n,*map(stat,a),end=' ')
 if len(m)==3:print(*(f'{m[2]-v:+.3f}({(m[2]/v-1)*100:+.2f}%)' for v in m[:2]),end=' ')
 if b:
  print('/'.join(f'{v*1000/b:.3f}' for v in m),end=' ')
  if b>=3084:print('/'.join(f'{v/s.median(D[f,n.rstrip("0123456789")+str((b-12)//24),k][1:])*1000:.2f}' for k,v in zip('ABC',m)),end=' ')
 print()
for f in ['m2final','m2-confirm','m2big21','sql','stage']:
 for name in dict.fromkeys(n for file,n,k in D if file==f and not n.startswith(('fresh','reuse','flush'))):row(f,name)
for tag in ['fresh','reuse','wasm']:
 for n in [1,16,128,256,512,1024,2048,4096,8192,16384,32768,65536]:
  row('m2-repeatw' if tag=='wasm' else 'm2final',tag+str(n),12*n+12)
  if tag=='fresh':
   t=('길을'*n+' 걸었다.\n').encode();H.add((tag,len(t),sha(t)))
for t in ['fresh','reuse']:row('m2final','flush-'+t+'8192')
for f in ['m2short','m2short2','m2short3','m2short4','m2shortopt','m2rotate','m2warm']:
 for n in [1,16]:
  print(f,end=' ');row(f,'wasm'+str(n))
for f in ['m2cold','m2hot','m2prior','m2once']:
 for n in dict.fromkeys(n for file,n,k in D if file==f):
  print(f,end=' ');row(f,n)
for h in sorted(H):print(*h)
```

## target/m2db.mjs

```diff
@@ -2,5 +2,5 @@
 import { spawnSync } from "node:child_process";
-import { connect, stream } from "../postgres/client.mjs";
-import { MongoClient, ObjectId, createPool } from "./client.mjs";
-import * as k from "../../packages/kfind/node.js";
+import { connect, stream } from "../tools/postgres/client.mjs";
+import { MongoClient, ObjectId, createPool } from "../tools/database/client.mjs";
+import * as k from "./m2user/node_modules/@kfind/kfind/node.js";

@@ -11,9 +11,9 @@
   tenant: 1,
-  title: i === 1 ? null : "API",
-  body: i === 1 ? "" : "API ".repeat(count - 1),
+  title: i === 1 ? null : "걸었다",
+  body: i === 1 ? "" : "걸었다 ".repeat(count - 1),
 }));
-docs.push({ id: 5, tenant: 2, title: "API", body: "API" });
+docs.push({ id: 5, tenant: 2, title: "걸었다", body: "걸었다" });
 const name = "resume_" + new ObjectId().toHexString();
 const source = { scope: "raw" };
-const input = { mode: "literal" };
+const input = {};
 const expectedCount = 255 + 256 + 257;
@@ -28,4 +28,4 @@
   transport === "sync"
-    ? engine.compile("API", input)
-    : k.compileAsync("API", input, undefined, transport);
+    ? engine.compile("v:걷다", input)
+    : k.compileAsync("v:걷다", input, undefined, transport);
 const hit = (r, f, h) => [r.id, f, h.start, h.end];
```

## B 탐색 계측

```diff
diff --git a/crates/kfind-matcher/src/morph/mixed.rs b/crates/kfind-matcher/src/morph/mixed.rs
index d2d4d1bc8..8f7aee237 100644
--- a/crates/kfind-matcher/src/morph/mixed.rs
+++ b/crates/kfind-matcher/src/morph/mixed.rs
@@ -6,6 +6,7 @@ use std::iter::Peekable;
 use unicode_normalization::char::compose;

 pub(super) fn compose_tail(text: &str) -> std::borrow::Cow<'_, str> {
+    eprintln!("tail {}",text.len());
     let mut result = String::new();
     let mut last = 0;
     let mut start = 0;
@@ -60,6 +61,7 @@ impl MorphMatcher {

 impl<'m, 't> CanonicalHits<'m, 't> {
     pub(super) fn new(matcher: &'m MorphMatcher, bytes: &'t [u8], at: usize) -> Self {
+        eprintln!("new {} {}",bytes.len(),at);
         Self {
             raw: matcher.anchor_engine.hits(bytes, at).peekable(),
             matcher,
@@ -110,9 +112,12 @@ impl<'m, 't> CanonicalHits<'m, 't> {
             &mut overflow[..]
         };
         let mut count = 0;
+        let mut decoded=0;
+        let clock=std::time::Instant::now();
         let mut written = 0;
         let mut unchanged = base;
         while pos < limit {
+            decoded+=1;
             let Some((next, ch, last)) = syllable(self.bytes, pos) else {
                 pos += 1;
                 continue;
@@ -131,6 +136,8 @@ impl<'m, 't> CanonicalHits<'m, 't> {
             return;
         }
         let size = written + pos - unchanged;
+        let compose=clock.elapsed().as_nanos();
+        let search=std::time::Instant::now();
         text[written..size].copy_from_slice(&self.bytes[unchanged..pos]);
         let changes = &changes[..count];
         let mut hits = Vec::new();
@@ -155,7 +162,9 @@ impl<'m, 't> CanonicalHits<'m, 't> {
                 hits.push(hit);
             }
         }
+        eprintln!("block {} {} {} {} {} {} {}",limit-base,pos-base,size,decoded,count,compose,search.elapsed().as_nanos());
         self.pending = hits.into_iter();
+        eprintln!("pending {}",self.pending.len());
     }
 }

@@ -163,12 +172,15 @@ impl Iterator for CanonicalHits<'_, '_> {
     type Item = AnchorHit;

     fn next(&mut self) -> Option<AnchorHit> {
+        let clock=std::time::Instant::now();
         let limit = self.raw.peek().map_or(self.bytes.len(), |h| h.span.end);
+        eprintln!("raw {} {}",limit,clock.elapsed().as_nanos());
         while self.pending.len() == 0 && self.cursor < limit {
             let Some(i) = memchr(0xe1, &self.bytes[self.cursor..limit]) else {
                 self.cursor = limit;
                 break;
             };
+            if std::env::var_os("RAW_ONLY").is_some(){self.cursor=limit;break}
             self.scan(self.cursor + i);
         }
         if self
```

## C 탐색 및 WASM 계측

```diff
diff --git a/crates/kfind-matcher/src/morph/mixed.rs b/crates/kfind-matcher/src/morph/mixed.rs
index 1385d5cea..2f479afb3 100644
--- a/crates/kfind-matcher/src/morph/mixed.rs
+++ b/crates/kfind-matcher/src/morph/mixed.rs
@@ -6,6 +6,7 @@ use std::iter::Peekable;
 use unicode_normalization::char::compose;

 pub(super) fn compose_tail(text: &str) -> std::borrow::Cow<'_, str> {
+    eprintln!("tail {}",text.len());
     let mut result = String::new();
     let mut last = 0;
     let mut chars = text.char_indices().peekable();
@@ -120,6 +121,7 @@ impl MorphMatcher {

 impl<'m, 't> CanonicalHits<'m, 't> {
     pub(super) fn new(matcher: &'m MorphMatcher, bytes: &'t [u8], at: usize) -> Self {
+        eprintln!("new {} {}",bytes.len(),at);
         let at = match (&matcher.mixed_start, bytes.get(at..)) {
             (Some(start), Some(rest))
                 if matcher.canonical() && rest.len() > matcher.max_anchor_end_from_token_start =>
@@ -129,7 +131,7 @@ impl<'m, 't> CanonicalHits<'m, 't> {
             _ => at,
         };
         Self {
-            raw: matcher.anchor_engine.hits(bytes, at).peekable(),
+            raw: {eprintln!("begin {}",at);matcher.anchor_engine.hits(bytes, at).peekable()},
             matcher,
             bytes,
             at,
@@ -223,6 +225,7 @@ impl<'m, 't> CanonicalHits<'m, 't> {
                 hits.push(hit);
             }
         }
+        eprintln!("block {} {} {} {} {}",limit-base,pos-base,size,count,hits.len());
         self.pending = hits.into_iter();
     }
 }
@@ -232,6 +235,7 @@ impl Iterator for CanonicalHits<'_, '_> {

     fn next(&mut self) -> Option<AnchorHit> {
         let limit = self.raw.peek().map_or(self.bytes.len(), |h| h.span.end);
+        eprintln!("raw {} {}",limit,self.cursor);
         while self.pending.len() == 0 && self.cursor < limit {
             let Some(i) = memchr(0xe1, &self.bytes[self.cursor..limit]) else {
                 self.cursor = limit;
diff --git a/crates/kfind-wasm/src/lib.rs b/crates/kfind-wasm/src/lib.rs
index 13bb0978a..540226802 100644
--- a/crates/kfind-wasm/src/lib.rs
+++ b/crates/kfind-wasm/src/lib.rs
@@ -21,6 +21,10 @@ use kfind::{
     Engine, InputFormat, SearchDiagnostics, SearchMatcher as RustSearchMatcher, SearchQueryOptions,
 };
 use wasm_bindgen::prelude::*;
+#[wasm_bindgen]
+extern "C" {
+    fn measure_stage(stage: u32, pages: usize);
+}

 use crate::options::{JsSearchOptions, JsSourceOptions, parse_compile_options};
 use crate::output::{
@@ -594,6 +598,7 @@ impl SearchMatcher {

     #[wasm_bindgen(skip_typescript)]
     pub fn search(&self, text: &str, options: JsValue) -> Result<JsValue, JsValue> {
+        measure_stage(1,core::arch::wasm32::memory_size(0));
         self.search_source(text, &JsSourceOptions::parse(options)?)
     }

@@ -709,13 +714,16 @@ impl SearchMatcher {
             .as_ref()
             .unwrap_or(&self.inner)
             .search(text, options.source_options());
-        serialize_scoped_result(
+        measure_stage(2,core::arch::wasm32::memory_size(0));
+        let answer=serialize_scoped_result(
             text,
             &result,
             self.inner.plan(),
             options.morphology.then_some(&self.inner),
         )
-        .map_err(Into::into)
+        .map_err(Into::into);
+        measure_stage(3,core::arch::wasm32::memory_size(0));
+        answer
     }
 }
```
