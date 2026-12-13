# 의문형 어미 생성과 검증

기준 `812d307830ab508f292bd18e38b1bbd0d96aba91`의 검색 코드와 같은
`694585e7b0972bdb27457441140da18d6dc14097`에서 빌드한 실행기와
`f35b618d826c0a2c031d4e95edd68cb70c07348e`를 비교했다.

`-냐/-느냐`와 높임·과거·미래 결합 8개에 기본형과 인용·조사 확장을 연결한다.
어간 상태에서는 `-냐`만, 과거·미래 뒤에서는 두 계열을 허용한다.
동사·형용사·높임·지정사 생성 네 곳에서 표면형과 규칙 ID를 다시 쓰던 부분이
검증 표의 기본형을 참조한다. 같은 선어말어미 조합의 두 의문형은 표 한 행에서
함께 정의한다. 상태 허용 여부와 어간 교체는 계속 별도로 판정한다.

[이전 분석 도구](2026-12-13-morph-complexity.md)를 동일하게 적용했다.
104개 파일, 함수 2077→2079, 전체 복잡도 11336→11331,
`verify_simple_continuation` 953→939, 표면 검사 2056→2050이다.
`accepts_structural` 255와 반복 probe 46은 그대로다. 매크로 전개 전의 수치다.

## 검증

[비교 스크립트](assets/question-family.mjs)에서 질의 5개, 조합 120개,
NFC/NFD, 기본·Broad·Exact의 3600행을 30개 묶음으로 비교했다. 전체 JSON과
종료 상태가 같았다. 부적합한 어간 결합과 미적중도 포함한 동등성 검사다.

macOS 26.6.2 arm64, Rust 1.97.0 release, Node 26.15.0,
[동일 리소스](2026-12-13-irregular-bieup.md)에서 새 프로세스로 예열 1회 후
5회 교대했다. count 중앙값은 의문형 380→381ms(+0.26%, RSS 67256320→66895872 B),
일반 활용 545→542ms(−0.55%, RSS 67420160→67010560 B)다.
입력 SHA-256은 순서대로 `15c0c44ad7ec3fe7b8cfc0d34f3c621b15e09748ff5a0cca60aaf715b8064c4c`,
`af6a2060947aaec666dd1e7aba3708c0a7429d0693e866b551ce0c3d94e819f4`다.

KSL 원문·교정문 404행의 중앙값/최소/최대는 다음과 같다.

| 항목 | 기준 | 후보 |
| --- | --- | --- |
| 초기화 ms | 61.93/61.47/64.58 | 62.05/61.50/63.17 |
| 건/s | 7619/7158/7640 | 7655/6940/7720 |
| p95 ms | .496/.478/.558 | .479/.471/.588 |
| 최대 RSS B | 69386240/69369856/69779456 | 69517312/69337088/69566464 |

CLI와 runner의 후보 SHA-256은
`b64908d49b953769d5105c505ed1bdc6e64527a63005ff5ba8ca9791a09d4af0`,
`252684c4c8ed3a5aa88c17c4a729465e2a425ea7627704ac2afb4a2f76b7e662`다.

```sh
cargo build --release --locked -p kfind-cli --features robust,contextual-evidence --bin kfind
cargo build --release --locked --manifest-path tools/morph-compare/runner/Cargo.toml --bin morph-benchmark-runner
scripts/benchmark-run.sh run --name questions -- node docs/benchmarks/assets/question-family.mjs "$BASE" "$BIN" "$DATA"
scripts/benchmark-run.sh run --name questions-ksl -- node docs/benchmarks/assets/recovery-throughput.mjs "$BASE_RUNNER" "$RUNNER" "$OUT/trace/targets.jsonl" "$DATA"
```
