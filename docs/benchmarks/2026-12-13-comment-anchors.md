# 주석 안의 Markdown 투영 구간 선별

코드의 주석 본문을 구성하면 주석 구분자를 제외한 연속 범위를 얻는다.
이때 [일반 Markdown의 구간 선별](2026-12-13-structured-screening.md)과 같은
질의 앵커를 적용했다. 주석 구분과 작업 공간 검사, 주석 본문 구성은 그대로 수행한다.
숫자 문자 참조로 한글을 만든 구간은 파서로 확인한다.

## 검증 범위

JS, Rust, Python, Lisp, SQL, HTML, 일반 텍스트에 CRLF로 구분한 주석을 넣었다.
강조가 섞인 활용, 숫자 문자 참조로 표현한 음절과 자모, NFD, 일반 링크,
연속 주석의 복합 질의와 일반 원문을 포함했다. `v:걷다`, `n:사용자`, `n:빗자루`,
`n:사용자 v:검증하다`를 각각 Auto, Comments, Text에서 검색했다. 84건 모두
기준과 후보의 전체 JSON, 표준 오류와 종료 상태가 일치했다. SQL은 주석의 Markdown을
해석하지 않는 대조군이다.

## Native 비용

기준은 [코드 경계 수정](2026-12-13-structured-comments.md)의
`738f794d13c3d78c79071dc3a542ce3d2475bcdd`다. 후보는 여기에
`crates/kfind-matcher/src/structured.rs`와 `structured/{comments,scope}.rs`의
앵커 전달을 반영한 트리 `5176a6748bf0592e4be55b6826a3f14fbea3d483`다.
실행 파일 SHA-256은 각각 `c44ffc8d1b36353141bdd6b4b45f19ae7f691ccb0629dadfc26edd8d719b0c09`,
`c4cc6485155362e35d11f6f1e5849b1aa84c73a16b2dd705b11383a5f8ed3034`다.
[환경과 리소스](2026-12-13-structured-screening.md#실행-조건)는 같고
Auto 단일 스레드 count를 새 프로세스에서 예열 1회 후 교대로 5회 측정했다.
[입력 해시, 표본과 JSON 전체 해시](assets/2026-12-13-comment-anchors.jsonl)

| JS 입력과 질의     |      시간 중앙값 ms |    변화 | 최대 RSS 중앙값 MiB | 일치 줄 |
| ------------------ | ------------------: | ------: | ------------------: | ------: |
| 1 MiB `걷다`       |     248.03 → 248.92 |  +0.36% |       64.58 → 64.61 |  23,301 |
| 100 MiB `n:빗자루` | 3,320.02 → 1,484.43 | −55.29% |       62.80 → 62.78 |       0 |

모든 주석에 일치가 있는 입력은 중앙값이 0.89 ms 늘었고, 모든 주석이 선별 대상인
미적중 입력은 1,835.59 ms 줄었다. 별도 1회 JSON 측정에서 두 입력 모두 상세 해시가
같았고 첫 일치는 53.9 → 52.2 ms에 나왔다.

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
for mib in 1 100; do
  node docs/benchmarks/assets/make-structured-workload.mjs comments "$((mib*1048576))" "comments-$mib.js"
done
KFIND_BENCH_MODES=auto scripts/benchmark-run.sh run --name structured-comment-screen -- node docs/benchmarks/assets/structured-throughput.mjs "$BASE" "$CAND" "$DATA" comments-1.js
KFIND_BENCH_MODES=auto KFIND_BENCH_QUERY=n:빗자루 scripts/benchmark-run.sh run --name structured-comment-screen -- node docs/benchmarks/assets/structured-throughput.mjs "$BASE" "$CAND" "$DATA" comments-100.js
```
