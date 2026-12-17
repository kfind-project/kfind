# 출시 전 비교 프로그램

[검색 및 DB 결과](2026-12-17-preflight.md)와 [성능 표](2026-12-17-block-cost.md)에 사용한
독립 실행기다. 코드 블록을 표시된 경로에 두고 C 루트에서 실행한다.
target/p0-a와 target/p0-b는 각각 A와 B 체크아웃이며 .은 C다.
Full 사전 4개는 target/sdk/share/kfind에 둔다. 배포물에서 복원한 해시를 먼저 확인한다.
[기존 표본 복원 절차](../../tools/release/parity/README.md)의 입력은 target/review-input.jsonl,
[추가 표본](2026-12-17-additional-sample.md)의 자료는 target/sealed에 둔다.
회귀군 세 입력 frozen, water, rights는 순번을 붙이기 전 JSONL이다.

```sh
for root in target/p0-a target/p0-b .; do
  python3 tools/release/parity/build.py upgrade "$root"
  "$root/target/upgrade" target/sdk/share/kfind < target/review-input.jsonl
  for probe in session_alloc session_speed; do
    rustc -O --edition 2024 -L dependency="$root/target/release/deps" --extern kfind="$root/target/release/libkfind.rlib" "target/$probe.rs" -o "$root/target/$probe"
    "$root/target/$probe"
  done
done
python3 target/edges.py
node target/wasmtime.mjs
node target/alternate.mjs
python3 target/sql_build.py target/p0-a target/p0-b .
python3 target/sql_bundled.py
target/upgrade target/sdk/share/kfind < target/sealed/input.jsonl
PYTHONPATH=tools/release/parity python3 target/grade.py
python3 target/overlap.py
python3 target/windows.py
python3 target/controls.py
python3 target/rank.py
```

A·B 원시 출력은 각 target/regression.jsonl, C 출력은 target/p1-regression.jsonl,
추가군은 target/sealed-results.jsonl로 보관한다. compare.py 출력 디렉터리는 target/p1-check다.
새 세션은 session_alloc에서 첫 short를 생략하고 line에 EOF를 설정해 측정한 뒤 세션을
교체한다. 이때 총 기대 적중은 101개다. 세션 시간은 첫 1회를 빼고 21회 A·B·C와 C·B·A 순으로
교대한다. SQL 입력은 managed_measure 예제로 생성한 공통 DB를 target/scales/stable-1.db에 둔다.
SQL 해시는 expected.push 직전에 질의와 document를 출력해 비교한다.
precise_time.py에서 target/sql-trial은 C의 matcher에 아래 실험을 적용한 경로다.
실험 대신 세 기준을 대조할 때는 cases의 디렉터리 순서를 target/p0-a, target/p0-b, .으로,
모드를 smart와 precise로 둔다. 순위 입력의 밑줄은 공백이며 물음표는 동률 허용이다.

## 세션과 혼합 표기

`target/session_alloc.rs`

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

`target/session_speed.rs`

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
    for n in [1, 16, 1024, 8192] {
        let line = format!("{} 걸었다.\n", "길을".repeat(n));
        for reuse in [false, true] {
            let mut session = m.session(opts, 1024 * 1024);
            let mut hits = 0;
            let mut emit = |_: u64, _: &str, _| {
                hits += 1;
                true
            };
            session.push(short, false, &mut emit).unwrap();
            let repeat = if n <= 16 { 100 } else { 5 };
            let start = Instant::now();
            for _ in 0..repeat {
                if reuse {
                    session.push(&line, false, &mut emit).unwrap();
                } else {
                    m.session(opts, 1024 * 1024)
                        .push(&line, true, &mut emit)
                        .unwrap();
                }
            }
            session.push("", true, &mut emit).unwrap();
            let ns = start.elapsed().as_nanos() / repeat;
            assert_eq!(hits, repeat + 1);
            println!("line {n} {reuse} {ns}");
        }
    }
    for per_worker in [false, true] {
        for workers in [1, 2, 4, 8, 16] {
            let ready = std::sync::Barrier::new(workers + 1);
            let go = std::sync::Barrier::new(workers + 1);
            let n = if per_worker { 64 } else { 1024 / workers };
            let line = short.repeat(n);
            let elapsed = std::thread::scope(|s| {
                let tasks = (0..workers)
                    .map(|_| {
                        s.spawn(|| {
                            ready.wait();
                            go.wait();
                            let mut count = 0;
                            m.session(opts, 1024 * 1024)
                                .push(&line, true, |_, _, _| {
                                    count += 1;
                                    true
                                })
                                .unwrap();
                            assert_eq!(n, count);
                        })
                    })
                    .collect::<Vec<_>>();
                ready.wait();
                let start = Instant::now();
                go.wait();
                for t in tasks {
                    t.join().unwrap();
                }
                start.elapsed().as_nanos()
            });
            println!("threads {workers} {per_worker} {elapsed}");
        }
    }
}
```

`target/wasmtime.mjs`

```js
import { createKfind } from "../packages/kfind/node.js";
const e=await createKfind({resourceProfile:"standard"}),m=await e.compile("v:걷다");
for(const n of [1,16,1024,8192]){
const t="길을".repeat(n)+" 걸었다.\n";
for(let i=0;i<=21;i++){
const a=performance.now();const r=m.search(t,{scope:"raw",morphology:true});const b=performance.now();
if (r.matches.length!==1||r.progress.verification!=="complete")throw Error(n);
console.log(n,i,b-a,JSON.stringify(r));
}}
m.free();e.free();
```

`target/edges.py`

```python
import json,hashlib,subprocess,unicodedata as u
nfd=lambda s:u.normalize("NFD",s)
corpus=['abc'*9000,'길을 '*5000,nfd('길을 '*5000),'길을 '*5000,'é '*5000,'ᄀ'*12000,'길을 '+nfd('걸었')+'다. ','걸었다. '*256]
cases=[]
for prefix in corpus:
 for tail in ['', ' 걸었다.', ' '+nfd('걸었다.')+'\r\n']:
  for n in [0,127,128,129]:
   cases.append(dict(index=len(cases),query='v:걷다',text=' '*n+prefix+tail))
input_data=b''.join((json.dumps(r,ensure_ascii=False)+'\n').encode() for r in cases)
for d in ['target/p0-a','target/p0-b','.']:
 out=subprocess.check_output([d+'/target/upgrade','target/sdk/share/kfind'],input=input_data)
 rows=[json.loads(r)[:-1] for r in out.splitlines()]
 assert len(rows)==2*len(cases)
 for i,p,en,v,profile,lim,hits in rows:
  for (a,b),txt,frags,*_ in hits:assert cases[i]['text'].encode()[a:b].decode()==txt
 print(d,len(rows),sum(len(x[-1]) for x in rows),hashlib.sha256(json.dumps(rows).encode()).hexdigest())
 if d=='target/p0-b':expected=rows
 if d=='.':assert rows==expected
```

`target/alternate.mjs`

```js
import assert from "node:assert/strict";
const engines = [];
for(const [label,path] of [["A","./p0-a"],["B","./p0-b"],["C",".."]]){
 const {createKfind}=await import(path+"/packages/kfind/node.js");
 const e=await createKfind({resourceProfile:"standard"});
 engines.push([label,e,await e.compile("v:걷다")]);
}
for(const n of [1,16,1024,8192]){
 const t="길을".repeat(n)+" 걸었다.\n";
 let expected;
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

## SQLite

`target/sql_compare.rs`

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
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: managed_measure NEW_DB_PATH")?;
    let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let store = IndexedStore::open(&db)?;
    let engine = Engine::new()?;
    let options = CompileOptions {
        boundary: BoundaryPolicy::Any,
        normalization: NormalizationMode::Canonical,
        ..CompileOptions::default()
    };
    for query in [
        "j:이",
        "lit:걸었",
        "lit:검색인수검증",
        "v:걷다",
        "(n:길 | n:사과) v:걷다",
        "이다",
    ] {
        let t = Instant::now();
        let matcher = engine.compile_morphology(query, &options)?;
        let compile = t.elapsed().as_nanos();
        let mut expected = Vec::new();
        store.search(&matcher, SearchMode::Scan, |document| {
            expected.push(document);
            ControlFlow::Continue(())
        })?;
        println!(
            "{}",
            json!({"query":query,"compile":compile,"rows":expected.len(),"hits":expected.iter().map(|d|d.matches.len()).sum::<usize>()})
        );
        for iteration in 0..3 {
            for (mode, name) in [(SearchMode::Indexed, "indexed"), (SearchMode::Scan, "scan")] {
                let started = Instant::now();
                let mut found = Vec::new();
                let status = store.search(&matcher, mode, |document| {
                    found.push(document);
                    ControlFlow::Continue(())
                })?;
                let seconds = started.elapsed().as_secs_f64();
                assert!(status.exhausted);
                assert_eq!(found, expected, "{query}");
                println!(
                    "{}",
                    json!({ "query":query, "iteration":iteration, "mode":name, "seconds":seconds })
                );
            }
        }
    }
    if std::env::var_os("SINGLE").is_some() {
        return Ok(());
    }
    let counts: &[usize] = match args.next().as_deref() {
        Some("--scale") => &[1, 2, 4, 8],
        None => &[4],
        Some(_) => return Err("usage: managed_measure NEW_DB_PATH [--scale]".into()),
    };
    for &workers in counts {
        concurrent(&path, &engine, &options, workers)?;
    }
    Ok(())
}

fn concurrent(
    path: &str,
    engine: &Engine,
    options: &CompileOptions,
    workers: usize,
) -> Result<(), Box<dyn Error>> {
    let repeats = 32 / workers;
    let matcher = engine.compile_morphology("v:걷다", options)?;
    let mut expected_hits = None;
    for (mode, name) in [(SearchMode::Scan, "scan"), (SearchMode::Indexed, "indexed")] {
        let ready = Barrier::new(workers + 1);
        let go = Barrier::new(workers + 1);
        let sessions = (0..workers)
            .map(|_| Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let (elapsed, hits, times) = std::thread::scope(|scope| {
            let workers = sessions
                .into_iter()
                .map(|reader| {
                    let ready = &ready;
                    let go = &go;
                    let matcher = &matcher;
                    scope.spawn(move || {
                        let store = IndexedStore::open(&reader);
                        ready.wait();
                        go.wait();
                        let store = store?;
                        let mut hits = 0;
                        let mut times = Vec::new();
                        for _ in 0..repeats {
                            let now = Instant::now();
                            let status = store.search(matcher, mode, |document| {
                                hits += document.matches.len();
                                ControlFlow::Continue(())
                            })?;
                            times.push(now.elapsed().as_nanos());
                            assert!(status.exhausted);
                        }
                        Ok::<_, rusqlite::Error>((hits, times))
                    })
                })
                .collect::<Vec<_>>();
            ready.wait();
            let started = Instant::now();
            go.wait();
            let mut hits = 0;
            let mut times = Vec::new();
            for worker in workers {
                let (h, t) = worker.join().expect("benchmark worker panicked")?;
                hits += h;
                times.extend(t);
            }
            Ok::<_, rusqlite::Error>((started.elapsed(), hits, times))
        })?;
        assert_eq!(hits, *expected_hits.get_or_insert(hits));
        println!(
            "{}",
            json!({
                "mode": name, "workers": workers, "queries": workers * repeats,
                "wallSeconds": elapsed.as_secs_f64(), "matches": hits,"times":times,
            })
        );
    }
    Ok(())
}
```

`target/sql_build.py`

```python
from pathlib import Path
import json,subprocess,sys
for d in sys.argv[1:]:
 root=Path(d).resolve()
 log=subprocess.check_output(["cargo","build","--release","--locked","--message-format=json","-p","kfind","-p","kfind-sqlite","--features","kfind-sqlite/bundled,kfind/contextual-evidence,kfind/robust"],cwd=root)
 args=[]
 for entry in map(json.loads,log.splitlines()):
  if entry["reason"]=="compiler-artifact" and (name:=entry["target"]["name"]) in ("kfind","kfind_sqlite","rusqlite","serde_json"):
   lib,=[p for p in entry["filenames"] if p.endswith(".rlib")]
   args.extend(["--extern",f"{name}={lib}"])
 subprocess.run(["rustc","--edition","2024","-O","target/sql_compare.rs","-L","dependency="+str(root/"target/release/deps"),*args,"-o",root/"target/bundled"],check=True)
```

`target/sql_bundled.py`

```python
import json,subprocess
programs=["target/p0-a","target/p0-b","."]
for i in range(22):
 for d in programs if i%2 else programs[::-1]:
  rows=subprocess.check_output([d+"/target/bundled","target/scales/stable-1.db","--scale"])
  for row in map(json.loads,rows.splitlines()):
   print(json.dumps(dict(i=i,side=d,**row),ensure_ascii=False))
  import sys
  sys.stdout.flush()
```

## 판정과 순위

`target/precise_time.py`

```python
import json,subprocess,statistics,hashlib,sys
rows=[r for name in ['frozen','water','rights'] for r in map(json.loads,open('target/'+name+'.jsonl'))]
src=b''.join((json.dumps(dict(index=i,**r),ensure_ascii=False)+'\n').encode() for i,r in sorted(enumerate(rows),key=lambda x:x[1]['query']))
cases=[(d,m) for d in ['target/p0-b','.','target/sql-trial'] for m in ['precise']]
def measure(d,m):
 p=subprocess.run(['/usr/bin/time','-l',d+'/target/upgrade','target/sdk/share/kfind',m],input=src,capture_output=True,check=True)
 rss=next(int(l.split()[0]) for l in p.stderr.splitlines() if b'maximum resident set size' in l)
 results=list(map(json.loads,p.stdout.splitlines()))
 assert len(results)==17000
 h=hashlib.sha256()
 for line in results:h.update(json.dumps(line[:-1]).encode())
 t=sorted(line[-1] for line in results)
 return sum(t),t[8500],t[16149],rss,h.hexdigest()
for i in range(22):
 for d,m in (cases if i%2 else cases[::-1]):
  print(i,d,m,*measure(d,m),flush=True)
```

`target/controls.py`

```python
import kfind
with kfind.Engine(resource_profile="full") as e:
 for q,t in [
 ('v:웃다','매혹적인 웃음을'),('v:웃다','웃고는'),('v:울다','울음을 터뜨렸다.'),('v:울다','울고는 떠났다.'),
 ('v:살다','고단한 삶을 살았다.'),('v:좋다','겅강에 좋을 거에요'),('v:좋다','건강에 좋을 거예요'),('adj:좋다','건강에 좋을 거예요'),
 ('v:가다','대가리'),('v:대다','대가리'),('v:날다','하늘을 나는 새'),('n:나','나는 학생이다.'),('v:날다','나는 학생이다.'),
 ('v:보다','책을 읽어 보았다.'),('v:보다','뒤를 돌아보았다.'),('v:돌아보다','뒤를 돌아보았다.'),
 ('이다','학생이다.'),('j:이','학생이 왔다.'),('이다','학생이 왔다.'),('v:먹다','먹었다.'),('v:먹다','밥을 먹었다.'),
 ('v:하다','아니한다'),('v:되다','아니된다'),('v:받다','부여받았으며'),('v:알다','아다시피'),('v:알다','알다시피'),
 ('v:하다','공부를 했다'),('v:하다','공부했다'),('v:되다','의사가 됐다'),('v:되다','승인됐다')]:
  spans=[]
  for mode in (False,True):
   with e.compile(q,precise=mode) as m:
    r=m.search(t,scope="raw",details=True,morphology=True)
    spans.append([(x.start_byte,x.end_byte) for x in r.matches])
    assert all(t.encode()[a:b].decode()==x.text for (a,b),x in zip(spans[-1],r.matches))
  print('|',q,'|',t,'|',*spans[:1],'|',spans[1],'|')
```

`target/preferences.txt`

```text
걷다 걸다 길을_걸었다. 걷다
걷다 걸다 돈을_걸었다. 걸다
걸다 걷다 전화를_걸었다. 걸다
걸다 걷다 산책로를_걸었다. 걷다
듣다 들다 소리를_들었다. 듣다
듣다 들다 가방을_들었다. 들다
들다 듣다 노래를_들었다. 듣다
들다 듣다 손을_들었다. 들다
살다 사다 책을_사는_사람. 사다
살다 사다 서울에_사는_사람. 살다
사다 살다 섬에서_사는_새. 살다
사다 살다 옷을_사는_사람. 사다
신다 n:신고 신발을_신고_나왔다. 신다
신다 n:신고 신고_접수. n:신고
n:나 날다 하늘을_나는_새. 날다
날다 n:나 나는_학생이다. n:나
걸다 걷다 걸었다. ?
듣다 들다 들었다. ?
살다 사다 사는_사람. ?
날다 n:나 나는 ?
```

`target/rank.py`

```python
import kfind,json,statistics,time
e=kfind.Engine(resource_profile="full")
rows=[]
for i,line in enumerate(open('target/preferences.txt')):
 a,b,t,g=line.split();t=t.replace('_',' ');q='('+' | '.join(s if ':' in s else 'v:'+s for s in (a,b))+')'
 with e.compile(q) as m:
  r=m.search(t,scope="raw",details=True,morphology=True)
  for hit in r.matches:
   if hit.text not in ('걸었다','들었다','사는','신고','나는'):continue
   d=hit.details
   routes=[d['primary'],*d['alternatives']]
   opts=[]
   for route in routes:
    o=route['atoms'][0]['origins'][0]
    key=o['lemma']
    if key not in [x[0] for x in opts]:
     opts.append((key,int(bool((o.get('morphology') or {}).get('ending'))),o['pos']))
   if len(opts)>1:
    rows.append((i,t,g.split(':')[-1],opts,len(json.dumps(d,ensure_ascii=False).encode())))
print(rows)
def rank(row,k):
 i,t,g,opts,size=row
 def score(o):
  if k==0:return 0
  if k==1:return o[1]
  left=t.split()[0] if len(t.split())>1 else ''
  if left.endswith(('을','를')):return int(o[2]=='verb')
  if left.endswith(('에','에서')):return int(o[2]=='verb')
  return o[1]
 order=sorted(opts,key=score,reverse=True)
 return [x[0] for x in order],score(order[0])==score(order[1])
for k in range(3):
 vals=[]
 for j in range(22):
  a=time.perf_counter_ns()
  for _ in range(100):out=[rank(row,k) for row in rows]
  if j:vals.append((time.perf_counter_ns()-a)/100/len(rows))
 judged=[(x.index(g)+1,tie,opts[0][0]==g) for (_,_,g,opts,_),(x,tie) in zip(rows,out) if g in x]
 print(k,len(judged),sum(r==1 for r,t,h in judged),statistics.mean(1/r for r,t,h in judged),sum(t for r,t,h in judged),sum(h and r>1 for r,t,h in judged),statistics.median(vals),sum(x[-1] for x in rows))
```

`target/windows.py`

```python
import json,kfind,re,collections,unicodedata
def rows(path):return list(map(json.loads,open('target/'+path+'.jsonl')))
with kfind.Engine(resource_profile="full") as e:
 for name,src in [('p1-regression','review-input'),('sealed-results','sealed/input')]:
  inputs={x['index']:x for x in rows(src)}
  totals=collections.Counter()
  for i,p,en,v,profile,lim,hits,ns in rows(name):
   t=inputs[i]['text'];q=inputs[i]['query']
   if name.startswith('sealed'):
    with e.compile(q,precise=p) as m:
     r=m.count(t,scope='raw');first=m.is_match(t,scope='raw')
     assert r.count==len(hits) and r.verification==v and r.enumeration==en and first.matched==bool(hits) and first.count==min(1,len(hits))
     totals['states',v,first.verification]+=1
   if v=='complete':continue
   totals['limited']+=1
   with e.compile(q,precise=True) as m:
    for (a,b),*rest in hits:
     text=t.encode()
     left=text[:a].decode();right=text[b:].decode()
     chunk=re.split(r'[.!?。！？\n]',left)[-1]+text[a:b].decode()+re.split(r'[.!?。！？\n]',right)[0]
     status=m.count(chunk,scope="raw")
     totals['punctuation',status.verification]+=1
     totals['length',len(chunk.encode())>256,len(unicodedata.normalize("NFC",chunk))>64]+=1
  print(name,totals)
```

## 범위와 문서별 집계

`target/grade.py`

```python
import json,random,statistics as s,collections as c,hashlib
from pathlib import Path
from compare import read
def records(p):return {r['index']:r for r in map(json.loads,open('target/'+p+'.jsonl'))}
def summary(rows):
 a,b,d,e,f,g,h,i=map(sum,zip(*rows))
 def pct(x,y):return round(100*x/y,2) if y else '–'
 def pr(x,y,z):return [pct(x,x+y),pct(x,x+z),pct(2*x,2*x+y+z)]
 return [a,b,d,e,*pr(a,b,d),pct(b,b+e),f,g,h,*pr(f,g,h),i]
for title,items,path in [('UD',records('sealed/input'),'sealed-results'),('기존',records('review-input'),'p1-regression')]:
 if title=='UD':
  for j,k in records('sealed/key').items():
   assert items[j]['token']==k['token'] and hashlib.sha256(items[j]['text'].encode()).hexdigest()==k['sha256']
   items[j].update(k)
 res=read(Path('target/'+path+'.jsonl'),items)
 for mode in (False,True):
  by=c.defaultdict(list);queries=c.defaultdict(list);docs=c.defaultdict(list)
  for j,k in items.items():
   out=res[j,mode];exp=set(map(tuple,k['spans']));act={tuple(h[0]) for h in out['hits']}
   a,b=bool(exp),bool(act)
   vals=(a and b,b and not a,a and not b,not a and not b,len(exp&act),len(act-exp),len(exp-act),out['verification']!='complete')
   by[k['group']].append(vals);by['전체'].append(vals);queries[k['query']].append(vals);docs[k['sha256']].append(vals)
   if title=='UD' and not mode and j<21:print('blind',j,exp,act)
   if title=='UD' and mode and act!={tuple(h[0]) for h in res[j,False]['hits']}:print('change',j,k['query'],k['text'],exp,act,res[j,False]['hits'][0][:2])
  for group,r in sorted(by.items()): print('|',title,'P' if mode else 'S',group,'|',len(r),'|',' | '.join(map(str,summary(r))),'|')
  macro=list(zip(*(summary(r) for r in queries.values())))
  print('macro',len(queries),[(len(a),round(s.mean(a),2)) for n in (4,5,6,11,12,13) if (a:=[v for v in macro[n] if v!='–'])])
  rng=random.Random(20261218)
  units=[tuple(map(sum,zip(*v))) for v in docs.values()]
  ci=list(zip(*(summary(rng.choices(units,k=len(units))) for _ in range(1000))))
  print('ci',len(units),[(sorted(ci[n])[24],sorted(ci[n])[974]) for n in (4,5,6,11,12,13)])
```

`target/overlap.py`

```python
import json,collections
inputs={x['index']:x for x in map(json.loads,open('target/review-input.jsonl'))}
rows=list(map(json.loads,open('target/p1-check/ledger.jsonl')))
c=collections.defaultdict(list)
for x in rows:
 if x['group']!='dev' or x['precise']: continue
 t=inputs[x['index']]['text'].encode()
 for a,b in x['extra']:
  for u,v in x['lost']:
   if max(a,u)<min(b,v):
    mask='head' if a==u and b<v else 'tail' if b==v and a>u else 'long' if a<=u and b>=v else 'other'
    c[mask].append((x['index'],x['query'],t[a:b].decode(),t[u:v].decode()))
for k,v in c.items():
 print(k,len(v),len({r[0] for r in v}))
 for r in v[:10]:print(*r)
```

## 별도 계측 위치

시간 측정용 빌드와 분리한 변경이다. 첫 블록은 B의 할당, 둘째는 C의 SQLite,
셋째는 B의 구조 검증, 마지막은 채택하지 않은 중복 판정 생략 실험이다.
각 diff는 소스 위치와 측정 구간을 나타낸다.

```diff
diff --git a/crates/kfind-matcher/src/morph.rs b/crates/kfind-matcher/src/morph.rs
index 82d1ec7b4..d027753af 100644
--- a/crates/kfind-matcher/src/morph.rs
+++ b/crates/kfind-matcher/src/morph.rs
@@ -180,0 +181 @@ impl MorphMatcher {
+        eprintln!("anchors {max_anchor_end_from_token_start} {:?}",anchors.iter().map(|a|String::from_utf8_lossy(a)).collect::<Vec<_>>());
diff --git a/crates/kfind-matcher/src/morph/context.rs b/crates/kfind-matcher/src/morph/context.rs
index 7226a75f5..db1333dbe 100644
--- a/crates/kfind-matcher/src/morph/context.rs
+++ b/crates/kfind-matcher/src/morph/context.rs
@@ -771,0 +772 @@ pub(super) fn normalize_token(token: &str) -> Cow<'_, str> {
+    eprintln!("norm {}",token.len());
diff --git a/crates/kfind-matcher/src/morph/mixed.rs b/crates/kfind-matcher/src/morph/mixed.rs
index a5bfc83db..dab865ef5 100644
--- a/crates/kfind-matcher/src/morph/mixed.rs
+++ b/crates/kfind-matcher/src/morph/mixed.rs
@@ -90,0 +91 @@ impl<'m, 't> CanonicalHits<'m, 't> {
+        eprintln!("block {}",limit-base);
@@ -99,0 +101 @@ impl<'m, 't> CanonicalHits<'m, 't> {
+                let cap=changes.capacity();
@@ -100,0 +103 @@ impl<'m, 't> CanonicalHits<'m, 't> {
+                if cap!=changes.capacity(){eprintln!("map {}",changes.capacity()*24);}
@@ -105,0 +109 @@ impl<'m, 't> CanonicalHits<'m, 't> {
+        eprintln!("written {} {}",text.len(),changes.len());
```

```diff
diff --git a/crates/kfind-sqlite/src/index.rs b/crates/kfind-sqlite/src/index.rs
index aca85c2f7..7c68e4b90 100644
--- a/crates/kfind-sqlite/src/index.rs
+++ b/crates/kfind-sqlite/src/index.rs
@@ -153,14 +153,19 @@ impl<'connection> IndexedStore<'connection> {
         visit: impl FnMut(VerifiedDocument) -> ControlFlow<()>,
     ) -> Result<SearchStatus> {
         let options = options.into();
+        let t=std::time::Instant::now();
         let plan = match options.mode {
             SearchMode::Indexed => {
                 SearchSql::indexed(self.db, &matcher.candidate_plan(), options.after_id)?.0
             }
             SearchMode::Scan => SearchSql::scan(options.after_id),
         };
+        let cond=t.elapsed().as_nanos();
+        let t=std::time::Instant::now();
+        if std::env::var_os("NOCACHE").is_some(){self.db.flush_prepared_statement_cache();}
         let mut stmt = self.db.prepare_cached(&plan.statement)?;
         let mut rows = stmt.query(params_from_iter(&plan.parameters))?;
+        eprint!("{} {} ",cond,t.elapsed().as_nanos());
         verify_selected(
             &mut rows,
             matcher,
@@ -195,22 +200,31 @@ fn verify_selected(
 ) -> Result<SearchStatus> {
     let diagnostics = SearchDiagnostics::default();
     let mut exhausted = true;
+    let(mut n,mut bytes,mut fetch,mut text,mut verify,mut emit)=(0,0,0,0,0,0);
+    let mut last=None;
     loop {
         if budget.as_deref_mut().is_some_and(CandidateBudget::expired) {
             exhausted = false;
             break;
         }
+        let start=std::time::Instant::now();
         let row = rows.next()?;
+        fetch+=start.elapsed().as_nanos();
         if budget.as_deref_mut().is_some_and(CandidateBudget::expired) {
             exhausted = false;
             break;
         }
         let Some(row) = row else { break };
+        let id=row.get::<_,i64>(0)?;
+        assert!(last.is_none_or(|v|v<id));last=Some(id);
+        let start=std::time::Instant::now();
         let body = row.get_ref(1)?;
         if nullable && body == ValueRef::Null {
             continue;
         }
         let body = body.as_str().map_err(user_error)?;
+        n+=1;bytes+=body.len();text+=start.elapsed().as_nanos();
+        let start=std::time::Instant::now();
         if let Some(state) = budget.as_deref_mut()
             && !state.admit(body.len())
         {
@@ -237,6 +251,8 @@ fn verify_selected(
                 diagnostics.structural_verification_incomplete(),
             );
         }
+        verify+=start.elapsed().as_nanos();
+        let start=std::time::Instant::now();
         if !matches.is_empty()
             && visit(VerifiedDocument {
                 id: row.get(0)?,
@@ -250,7 +266,9 @@ fn verify_selected(
             }
             break;
         }
+        emit+=start.elapsed().as_nanos();
     }
+    eprintln!("{n} {bytes} {fetch} {text} {verify} {emit}");
     Ok(SearchStatus {
         exhausted,
         structural_verification_incomplete: diagnostics.structural_verification_incomplete(),
```

```diff
diff --git a/crates/kfind-matcher/src/morph/contextual_evidence.rs b/crates/kfind-matcher/src/morph/contextual_evidence.rs
index baba330ae..fc9c1be8a 100644
--- a/crates/kfind-matcher/src/morph/contextual_evidence.rs
+++ b/crates/kfind-matcher/src/morph/contextual_evidence.rs
@@ -1,4 +1,6 @@
 use std::borrow::Borrow;
+struct Clock(&'static str,std::time::Instant);
+impl Drop for Clock{fn drop(&mut self){eprintln!("{} {}",self.0,self.1.elapsed().as_nanos());}}
 use std::cell::OnceCell;
 use std::collections::HashMap;
 use std::ops::Range;
@@ -625,7 +627,9 @@ impl MorphMatcher {
             |matched, _| {
                 let atom = &matched.atoms[0];
                 let full_token = matched.span == atom.token;
+let _verify=Clock("verify",std::time::Instant::now());
                 let decision = verify(atom, full_token);
+drop(_verify);
                 if observe_status(atom) {
                     status = status.max(observation_status(&decision));
                 }
@@ -634,7 +638,9 @@ impl MorphMatcher {
                         .is_ok_and(|observation| observation.1 != ContextualDisposition::Retain)
                 {
                     let evidence = observe.as_mut().map(|observe| {
+let _observe=Clock("observe",std::time::Instant::now());
                         let observation = observe(atom, full_token);
+drop(_observe);
                         let status = observation_status(&observation);
                         crate::robust::PrecisionObservation::project(
                             unpack_observation(observation).alternatives,
@@ -697,6 +703,7 @@ impl MorphMatcher {
             |analysis: &Analysis| matches!(analysis.fine_pos, FinePos::Verb | FinePos::Adjective);
         let check_predicate_origin = matches_only && !query_analyses.iter().all(is_predicate);
         Ok(move |matched: &VerifiedSpan, full_token| {
+            let _before=matches_only.then(||Clock("before",std::time::Instant::now()));
             let origins = &matched.origins;
             let demand = LocalPrecisionDemand {
                 nominalization: !origins.is_empty()
@@ -737,6 +744,8 @@ impl MorphMatcher {
             {
                 return Ok((Vec::new(), ContextualDisposition::Retain, None, None));
             }
+            drop(_before);
+            let _entered=matches_only.then(||Clock("entered",std::time::Instant::now()));
             let can_extend_frame_window = || {
                 demand.object_frame
                     && !demand.nominalization
@@ -899,6 +908,7 @@ impl MorphMatcher {
                                         },
                                         window.normalized().len(),
                                     );
+let _syntax=Clock("syntax",std::time::Instant::now());
                                     let syntax = if matches_only {
                                         let core = window.normalized_span(target).ok_or(
                                             ContextualUnavailable::Window(
@@ -943,6 +953,7 @@ impl MorphMatcher {
                                             )
                                             .map_err(ContextualUnavailable::LocalStructure)
                                     };
+drop(_syntax);
                                     if let Some(error) = clause_error {
                                         let syntax = syntax.as_ref().map_err(|error| *error)?;
                                         if !window
@@ -1218,6 +1229,7 @@ fn collect_alternatives(
     ContextualDisposition,
     Option<ContextualConstructionEvidence>,
 ) {
+let _evidence=Clock("evidence",std::time::Instant::now());
     let ContextualSentence {
         window,
         syntax,
@@ -1226,7 +1238,9 @@ fn collect_alternatives(
     } = sentence;
     let full_observation = output.includes_construction();
     let full_evidence = output == ContextualOutput::Evidence;
+let _preference=Clock("preference",std::time::Instant::now());
     let structural = selection::structural_preference(sentence, matched, normalized, demand);
+drop(_preference);
     let construction = if full_observation {
         structural.as_ref().and_then(|proof| {
             Some(ContextualConstructionEvidence {
@@ -1572,6 +1586,7 @@ fn frame_support(
     subject: bool,
     object: bool,
 ) -> FrameSupport {
+let _frame=Clock("frame",std::time::Instant::now());
     let Some(frames) = frames else {
         return FrameSupport::ResourceUnavailable;
     };
diff --git a/crates/kfind-matcher/src/window.rs b/crates/kfind-matcher/src/window.rs
index e86026ec3..48114ea11 100644
--- a/crates/kfind-matcher/src/window.rs
+++ b/crates/kfind-matcher/src/window.rs
@@ -1,4 +1,6 @@
 use std::borrow::Cow;
+struct Clock(&'static str,std::time::Instant);
+impl Drop for Clock{fn drop(&mut self){eprintln!("{} {}",self.0,self.1.elapsed().as_nanos());}}
 use std::error::Error;
 use std::fmt::{self, Display, Formatter};
 use std::ops::Range;
@@ -168,6 +170,7 @@ impl<'a> AnalysisWindowRef<'a> {

     #[cfg(any(feature = "contextual-evidence", feature = "robust"))]
     pub(crate) fn original_span(&self, normalized: Range<usize>) -> Option<Range<usize>> {
+let _original=Clock("original",std::time::Instant::now());
         original_span(
             &self.raw_span,
             &self.normalized,
@@ -184,6 +187,7 @@ impl<'a> AnalysisWindowRef<'a> {
     }

     pub(crate) fn normalized_span(&self, original: Range<usize>) -> Option<Range<usize>> {
+let _normalized=Clock("normalized",std::time::Instant::now());
         normalized_span(
             &self.raw_span,
             &self.normalized,
```

```diff
diff --git a/crates/kfind-matcher/src/morph/contextual_evidence.rs b/crates/kfind-matcher/src/morph/contextual_evidence.rs
index baba330ae..ba76837f9 100644
--- a/crates/kfind-matcher/src/morph/contextual_evidence.rs
+++ b/crates/kfind-matcher/src/morph/contextual_evidence.rs
@@ -215,6 +215,8 @@ enum ContextualOutput {
     Auxiliaries,
     #[cfg(feature = "robust")]
     Projection,
+    #[cfg(feature = "robust")]
+    Alternatives,
     Summary,
     Matches,
 }
@@ -260,7 +262,7 @@ impl ContextualOutput {
         match self {
             Self::Evidence | Self::Auxiliaries => true,
             #[cfg(feature = "robust")]
-            Self::Projection => true,
+            Self::Projection | Self::Alternatives => true,
             Self::Summary | Self::Matches => false,
         }
     }
@@ -406,7 +408,7 @@ impl MorphMatcher {
         ContextualQueryError,
     > {
         let mut observe =
-            self.contextual_verifier(text, resolver, frames, ContextualOutput::Projection)?;
+            self.contextual_verifier(text, resolver, frames, ContextualOutput::Alternatives)?;
         Ok(move |candidate: &VerifiedSpan| {
             let observation = observe(candidate, true);
             let status = observation_status(&observation);
@@ -582,7 +584,7 @@ impl MorphMatcher {
                 text,
                 resolver,
                 frames,
-                ContextualOutput::Projection,
+                ContextualOutput::Alternatives,
                 || &matches,
                 |matched: &PhraseMatch, observation| {
                     let observed = observation_status(&observation);
@@ -614,7 +616,7 @@ impl MorphMatcher {
         let mut verify =
             self.contextual_verifier(text, resolver, frames, ContextualOutput::Matches)?;
         let mut observe = details
-            .then(|| self.contextual_verifier(text, resolver, frames, ContextualOutput::Projection))
+            .then(|| self.contextual_verifier(text, resolver, frames, ContextualOutput::Alternatives))
             .transpose()?;
         let mut complete = true;
         let mut status = crate::SearchStatus::Complete;
@@ -1226,7 +1228,11 @@ fn collect_alternatives(
     } = sentence;
     let full_observation = output.includes_construction();
     let full_evidence = output == ContextualOutput::Evidence;
-    let structural = selection::structural_preference(sentence, matched, normalized, demand);
+    #[cfg(feature = "robust")]
+    let alternatives_only = output == ContextualOutput::Alternatives;
+    #[cfg(not(feature = "robust"))]
+    let alternatives_only = false;
+    let structural = if alternatives_only { None } else { selection::structural_preference(sentence, matched, normalized, demand) };
     let construction = if full_observation {
         structural.as_ref().and_then(|proof| {
             Some(ContextualConstructionEvidence {
@@ -1465,6 +1471,9 @@ fn collect_alternatives(
             alternatives.insert(first, alternative);
         }
     }
+    if alternatives_only {
+        return (alternatives, ContextualDisposition::Retain, None);
+    }
     let frame_decision = if structural.is_some() || sentence.partial {
         None
     } else if let Some(object) =
```
