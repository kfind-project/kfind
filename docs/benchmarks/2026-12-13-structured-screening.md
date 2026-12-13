# Auto 주석 분리와 Markdown 검색 구간 선별

## 선별 근거

형식 힌트가 없는 Auto는 물리적 줄에서 공백과 탭 뒤의 `//` 또는 `/*`를
주석 후보로 본다. 이 조건을 만족하는 위치가 있으면 기존 렉서가 따옴표,
코드 펜스, HTML과 주석의 경계를 판정한다. 주석 자체의 유무와 별개로
열린 구분자를 확인해야 하는 재시작 검사도 렉서를 사용한다.

표시 텍스트 검색용 파서는 독립 구간마다 생성된다. 표준 형태 질의가 요구하는
첫 문자를 원문이나 표시 텍스트의 변환으로 만들 수 없는 구간은 그 단계에서
끝낸다. 문서 참조 수집, 경계 확인과 작업 공간 검사는 구간 선별에 앞서 실행된다.
숫자 문자 참조는 한글 음절과 자모도 만들 수 있다.
[HTML 이름 문자 참조](https://html.spec.whatwg.org/multipage/named-characters.html)의
[전체 표](https://html.spec.whatwg.org/entities.json) 2,231개를 대조했을 때
U+AC00–U+D7A3 또는 U+1100–U+11FF를 생성하는 항목은 0개였다.
표의 SHA-256은 `d741d877ac77c4194c4ad526b5b4a19aef8dfe411ab840a466891cdbb9f362e6`이다.
앵커에 다른 첫 문자가 섞이면 이름 문자 참조와 NUL 대체 문자도 고려한다.

## 실행 조건

기준은 `79666902c6958fdd0d9d9a69c4ba310b8c4d5dc9`이다. 후보는 해당 기준에서
`crates/kfind-matcher/src/structured/`의 `comments.rs`, `scope.rs`, `markdown.rs`
변경만 반영한 Git 트리 `e3e163fe4c130dced4ec858f54df974f106f3da1`이다.
macOS 26.6.2 arm64, 메모리 32 GiB, Rust 1.97.0, Node 26.15.0,
wasm-pack 0.15.0에서 빌드마다 별도 Cargo 출력 경로를 썼다.
[Wikimedia 원문과 체크섬](2026-12-11-auto-wikimedia-boundaries.md),
[입력 생성과 실행 방법](2026-12-11-structured-throughput.md#재현-명령)을 따른다.
Full POS와 Compact component는 각각 저장소의
[`full-pos.sha256`](../../data/generated/full-pos.sha256),
[`morphology-component-compact.sha256`](../../data/generated/morphology-component-compact.sha256)
값을 대조했다. 보강 용언과 문형 SHA-256은 각각
`c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03`,
`3416d1f17761dc0d8a5c8215dc0890257553b73abcefbd5af3959173f13b4e83`이다.

| SHA-256     | 기준                                                               | 후보                                                               |
| ----------- | ------------------------------------------------------------------ | ------------------------------------------------------------------ |
| Native      | `fa28636604e8318831a98a8b5328585038d0a184024160f4dc31d16bac20c7ea` | `5a2b20baa3cebcdaa667491cf595cd239afd5306338de74c660697ea67210790` |
| Native 계측 | `f467b6c590b5ed7de013e4c8f802884030a5849affa30676ad0f7584fc049d0a` | `d66ed14e40fd0a3488cea3884fbd6bf437a13a6826795a6b4d4518deb73d28fb` |
| Core WASM   | `707d173956d9a391b092ce9b4cc4a54daf6f4e81cc1752e1a3b1e408a4b9f85b` | `b0334cdc695bfe4e4318ed9b67677f00a2e53fb14054f461d23722f98cd7a04b` |

## 구간 선별 실험

모든 `&`를 문자 생성 후보로 유지한 첫 후보 `c294772fc8f9660f09092a95d259c4b6d0e10779`는
100 MiB Wikimedia Auto에서 주석 렉서 입력이 207,850,266 → 105,328,168바이트로 줄었다.
표시용 Markdown 파서 입력은 104,843,722 → 102,610,533바이트로 2.13% 줄었다.
일치 577줄과 형태 검증 5,105회는 같았다. 같은 원문에서 Embedded `v:걷다`의
단일 스레드 count를 예열 1회 후 5회 교대했다. 중앙값은 Raw 335 → 384 ms,
Auto 6,177 → 6,054 ms, Text 4,193 → 4,455 ms였다. 동시 빌드가 실행 중이었고
후보 Auto가 5,293–11,413 ms에 걸쳐 분산됐다.

## Native 전체 검색

단일 스레드 `걷다`를 파일에서 검색했다. count는 fresh process 예열 1회 후 5회
교대했으며 표는 프로세스 실행 시간 중앙값(ms)이다. 각 조건의 상세 JSON을
별도로 읽어 경로 필드를 제외한 전체 반환의 SHA-256과 줄 수, core 수, 종료 코드,
진단을 대조했다. [개별 관측](assets/2026-12-13-structured-screening.jsonl)

| 입력                 |             Raw |                Auto |            Text |
| -------------------- | --------------: | ------------------: | --------------: |
| Wikimedia 100 MiB    | 295.95 → 298.42 | 1,388.79 → 1,181.31 | 994.40 → 834.17 |
| 긴 평문 문단 100 MiB | 253.12 → 249.45 |     417.31 → 415.28 | 413.49 → 425.93 |
| 밀집 Markdown 1 MiB  | 115.45 → 115.71 |     521.36 → 522.56 | 444.68 → 438.12 |
| JS 주석 1 MiB        |   54.64 → 54.59 |     260.10 → 249.95 | 228.42 → 224.22 |
| 참조 문서 1 MiB      |   54.58 → 54.47 |       76.14 → 71.01 |   73.63 → 69.38 |
| 긴 평문 문단 1 MiB   |   55.53 → 54.03 |       56.93 → 56.04 |   56.92 → 56.32 |

Wikimedia 100 MiB에서 Auto/Raw는 4.69 → 3.96배, Text/Raw는 3.36 → 2.80배였다.
Auto는 14.94%, Text는 16.11% 빨라졌고 Raw는 0.83% 느려졌다.
최대 RSS 중앙값은 Raw 65.08 → 64.61 MiB, Auto 94.44 → 95.27 MiB,
Text 95.41 → 94.97 MiB였다. 별도 1회 관측의 첫 JSON은 Auto 197.1 → 218.1 ms,
Text 204.7 → 199.1 ms였다. 물리적 줄 단위로 확정하는 긴 평문 문단은
100 MiB Text에서 3.01% 느려졌고, 모든 문단이 후보인 밀집 Markdown의
1 MiB Auto는 0.23% 느려졌다.

Wikimedia 100 MiB는 Raw·Auto 577줄과 645개 core, Text 570줄과 635개 core를
반환했다. 밀집 Markdown 1 MiB의 Auto·Text는 23,831줄과 47,662개 core,
JS 주석 1 MiB의 Auto·Text는 23,301줄과 23,301개 core를 반환했다.

밀집 Markdown 100 MiB에서 일치가 없는 `n:빗자루`의 Raw는 87.55 → 89.05 ms,
Auto는 1,700.23 → 1,147.07 ms, Text는 1,210.40 → 663.77 ms였다.
같은 질의에서 JS 주석 100 MiB Auto는 두 빌드 모두 입력 시작부터 16,711,680바이트
안에 독립 경계를 찾지 못해 종료 코드 2를 냈다.

## Auto 처리량 계측

별도 계측 빌드의 Wikimedia 100 MiB `걷다` count 결과다. 바이트는 각 단계의
입력 범위 합계로, 앵커 탐색은 내부 중단 전 요청한 범위다.

| 단계           |   기준 호출 수 → 후보 |        기준 바이트 → 후보 |
| -------------- | --------------------: | ------------------------: |
| 주석 렉서      |         3,299 → 1,702 | 207,850,266 → 105,328,168 |
| 경계 검사 파서 |             423 → 423 |   30,712,849 → 30,712,849 |
| 표시용 파서    |         1,735 → 1,394 |  104,843,722 → 88,842,504 |
| 투영 원문      | 3,116,356 → 2,103,098 |   37,964,082 → 21,688,781 |
| 좌표 매핑      |     636,838 → 347,315 |    17,774,458 → 8,859,747 |
| 앵커 탐색      |     267,335 → 203,586 | 164,963,965 → 148,645,594 |
| 후보 검증      |         5,105 → 5,105 |           24,654 → 24,654 |
| Auto 병합      |         1,682 → 1,682 | 104,846,190 → 104,846,190 |
| 원문 재생      |         1,346 → 1,346 |   88,141,586 → 88,141,586 |

표시 이벤트 수는 7,621,219 → 6,207,217개였다. 경계 파서와 참조 수집은
독립 범위를 정하므로 입력에 대한 순회가 남는다. Raw 앵커 탐색과 표현 검색은
서로 다른 문자열의 일치를 찾는다. 이 계측에서 문맥 검증 시간은 분리하지 않았다.

## 메모리 내 WASM

Core WASM에서 준비한 Full POS `걷다` 질의로 각 구간을 예열 후 5회 교대했다.
Wikimedia 첫 1 MiB에서 Raw 6.34 → 6.37 ms, Auto 15.59 → 15.00 ms,
Text 11.12 → 11.35 ms였다. 참조 문서 1 MiB에서 Raw 2.61 → 2.57 ms,
Auto 22.97 → 14.60 ms, Text 19.62 → 12.14 ms였다.
전체 상세 결과와 진행 상태의 해시가 6개 조건에서 일치했다.
[개별 관측](assets/2026-12-13-structured-screening-wasm.jsonl)

## 재현 명령

빌드별로 `CARGO_TARGET_DIR`과 `WASM_DIR`을 구분한다. `BASE`와 `CAND`는
Native 실행 파일, `DATA`는 위 네 리소스가 있는 디렉터리다.

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence,structured-profile --target-dir "$PROFILE_DIR"
"$PROFILE_DIR/release/kfind" --data-dir "$DATA" --threads 1 --count 걷다 "$WIKI100"
scripts/build-wasm-profiles.sh core "$WASM_DIR"
for kind in dense comments references long-paragraph; do
  ext=md
  if [ "$kind" = comments ]; then ext=js; fi
  for mib in 1 100; do
    node docs/benchmarks/assets/make-structured-workload.mjs "$kind" "$((mib*1048576))" "$kind-$mib.$ext"
  done
done
scripts/benchmark-run.sh run --name structured-screening -- node docs/benchmarks/assets/structured-throughput.mjs "$BASE" "$CAND" "$DATA" "$WIKI100" dense-1.md comments-1.js references-1.md long-paragraph-1.md long-paragraph-100.md
KFIND_BENCH_QUERY=n:빗자루 scripts/benchmark-run.sh run --name structured-miss -- node docs/benchmarks/assets/structured-throughput.mjs "$BASE" "$CAND" "$DATA" dense-100.md
head -c 1048576 "$WIKI100" | scripts/benchmark-run.sh run --name structured-screening-wasm -- node docs/benchmarks/assets/structured-wasm-comparison.mjs "$WASM_BASE" "$WASM_CAND" "$DATA" 걷다 /dev/stdin references-1.md
```
