# Markdown 세션의 참조 재생

macOS 26.6.2 arm64, rustc 1.97.0에서 86f29a6f299ed9a49a581b4e6c6d77065e564174와
72292256f557b2a650686e50690e409a57c60b80을 비교했다. 각 조합을 새 프로세스에서
1회 예열 후 5회 실행했다. 시간은 첫 push부터 참조 수집과 재생 완료까지의 중앙값이다.
RSS는 입력과 저장한 접두부를 포함한 프로세스 최대 바이트의 중앙값이다.
각 셀은 기준 → 변경 순서다. 두 구현 모두 883,012건을 반환했다.

| 정의 | 청크 KiB | CatalogParser 횟수 | 파싱 바이트 | CatalogLookup 횟수 | 시간 ms | RSS 바이트 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
|64|4|4096 → 1|2842624 → 694|882979|945.49 → 888.84|50528256 → 51642368|
|64|64|256 → 1|177664 → 694|882994|943.93 → 922.21|52428800 → 52461568|
|64|1024|16 → 1|11104 → 694|883010|945.67 → 925.29|53575680 → 53559296|
|2048|4|4097 → 1|104530858 → 25514|883012|2600.28 → 887.31|52051968 → 50692096|
|2048|64|256 → 1|6531584 → 25514|882994|1048.01 → 928.53|53559296 → 52854784|
|2048|1024|16 → 1|408224 → 25514|883010|946.05 → 934.91|55230464 → 54099968|

64개 정의와 4 KiB 청크에서는 RSS가 2.2% 늘었다. 조회 수는 청크에 따라
마지막 배치 안에서 직접 해석하는 링크 수가 달라져 차이가 생긴다.
입력 SHA-256은 정의 64개에서 `69658195bc4fffd6c3dca2f8c8e00bd6dcd38818a7e6bc3e2d6fdcb9a75cb090`,
2048개에서 `dd5e7c37964b91b996db1392fc102f4c68bac72abd883cfaa3d948c91ccb40e8`이다.

아래 코드를 두 리비전의 `crates/kfind/examples/session_profile.rs`에 두고 실행한다.

```sh
cargo build --release -p kfind --features kfind-matcher/structured-profile --example session_profile
for n in 64 2048; do
  for c in 4096 65536 1048576; do
    for i in 0 1 2 3 4 5; do
      /usr/bin/time -l target/release/examples/session_profile "$c" "$n"
    done
  done
done
```

```rust
use kfind::{Engine, InputScope, SourceOptions};
fn main() {
    let mut args = std::env::args()
        .skip(1)
        .map(|a| a.parse::<usize>().unwrap());
    let chunk = args.next().unwrap();
    let n = args.next().unwrap();
    let matcher = Engine::new()
        .unwrap()
        .compile("v:걷다", Default::default())
        .unwrap();
    let options = SourceOptions {
        scope: InputScope::Text,
        ..Default::default()
    };
    let mut s = matcher.session(options, 256 << 20);
    let mut text = "[걸었다][ref0]\n\n".repeat((16 << 20) / "[걸었다][ref0]\n\n".len() + 1);
    for i in 0..n {
        text.push_str(&format!("[ref{i}]: /d\n"));
    }
    let now = std::time::Instant::now();
    s.push(
        &text[..text.find("[ref0]:").unwrap()],
        false,
        |_, _, _| panic!(),
    )
    .unwrap();
    let prefix = s.take_replay_prefix().unwrap();
    assert!(text.starts_with(&prefix));
    for scan in [true, false] {
        let mut at = 0;
        let mut count = 0;
        while at < text.len() {
            let end = text.floor_char_boundary((at + chunk).min(text.len()));
            if scan {
                s.scan_references(&text[at..end], end == text.len())
                    .unwrap()
            } else {
                s.push(&text[at..end], end == text.len(), |_, _, _| {
                    count += 1;
                    true
                })
                .unwrap();
            }
            at = end;
        }
        if !scan {
            println!("{chunk} {n} {count} {:?}", now.elapsed());
        }
    }
    kfind_matcher::structured_profile::report();
}
```
