# P2 통합 검색 평가

감사 기준은 `ca047e9f4cc6f0bfdda1e98a526fde96fd3de7ba`입니다. Native와 고급 WebAssembly는
`5aed3e23c35752da44d46f59e51967fd8bd7ab7a`에서 빌드했습니다. 환경은 Apple M1 Max,
macOS 26.6.2, Rust 1.97.0, wasm-pack 0.15.0 및 Node 26.11.1입니다. Native SHA-256은
`6e2e80cf990f2937ace8ec272d23a05a367f1f37e1b6395ae92a6900e4ac0660`, 고급 WASM은
`c3f01a074d7197fa13183f463434badf3db84802ccbdef01a7b75b3a20b0cbc2`입니다.

## 고정 품질과 외부 비교

동일한 Full POS, compact component, 보강 용언 및 한국어기초사전 문형을 사용했습니다.
Canonical 1,000, Query Matrix 2,604, Robust 500 및 User Intent 32개에 Smart,
Frame Precise와 Fuzzy+Precise를 적용해 고정 12,408회 검색을 확인했습니다.
Human untagged 1,000건도 같은 실행기와 고정 정답으로 검사했습니다. 비교용 Native
14개 정책 및 Literal scan은 각 행에서 예열 1회 이후 독립 프로세스 5회가 완료됐습니다.
동일 입력과 계약 검토 해시의 외부 분석기 7개는 기존 원시 관측을 사용했습니다.

| 입력·정책 | Raw TP/FP/TN/FN | Raw P/R/F1 % | 계약 TP/FP/TN/FN | 계약 P/R/F1 % |
| --- | ---: | ---: | ---: | ---: |
| Canonical Smart | 496/0/500/4 | 100.00/99.20/99.60 | 494/0/501/3 | 100.00/99.40/99.70 |
| Canonical Smart untagged | 495/1/499/5 | 99.80/99.00/99.40 | 494/2/499/3 | 99.60/99.40/99.50 |
| Human Smart untagged | 495/2/498/5 | 99.60/99.00/99.30 | 495/2/498/5 | 99.60/99.00/99.30 |
| Robust Smart | 199/0/250/51 | 100.00/79.60/88.64 | 199/0/250/51 | 100.00/79.60/88.64 |
| Robust Smart untagged | 206/1/249/44 | 99.52/82.40/90.15 | 206/1/249/44 | 99.52/82.40/90.15 |
| Robust Fuzzy+Precise | 212/1/249/38 | 99.53/84.80/91.58 | 212/1/249/38 | 99.53/84.80/91.58 |

Raw와 계약 지표는 Canonical의 승인 3건과 Query Matrix의 승인 25건을 반영한 경우에
구분합니다. Human·Robust의 계약 검토는 0건입니다. 감사 기준과 무품사 질의를 직접
대조한 비교에서 Robust의 조사 과잉 반환 한 건이 사라졌고 유효 반환은 유지됐습니다.
[검색 계약 변경과 비교](2026-12-11-untagged-lexical-pos.md)

[96개 품질 행과 실행 단계별 관측](assets/2026-12-11-p2-integration/quality.json) ·
[외부 분석 원시 관측과 환경](2026-12-05-p2-m1-external.md)

## 독립 자연 오류

UD Korean KSL r2.18 시험 원문에서 서로 다른 필자 20명의 `Typo=Yes` 문장 20개를
선정했습니다. 기존 고정 fixture 및 복구 TSV의 필자와 정규화 문장 중복을 점검하고,
실행 전에 원문, 교정 철자와 정답 어절, 표제어 및 대조 질의를 고정했습니다. 원문과
교정문은 의도 어절 전체의 UTF-8 범위로 채점했습니다. 음성 20건에서 관련 없는 질의의
반환을 확인했습니다. 계약 검토 0건으로 두 지표가 같습니다.

| 정책 | 원문 Raw·계약 TP/FP/TN/FN | 원문 P/R/F1 % | 교정문 Raw·계약 TP/FP/TN/FN | 교정문 P/R/F1 % |
| --- | ---: | ---: | ---: | ---: |
| Smart·Precise | 0/0/20/20 | 0/0/0 | 20/0/20/0 | 100/100/100 |
| Broad | 0/0/20/20 | 0/0/0 | 20/0/20/0 | 100/100/100 |
| Fuzzy·Fuzzy+Precise | 15/0/20/5 | 100/75.00/85.71 | 20/0/20/0 | 100/100/100 |

Fuzzy는 Smart의 원문 누락 20건 중 15건을 복구했습니다. Broad는 정확 범위 밖의
반환 2개를 추가했습니다. Fuzzy의 잔여 5건 가운데 `맣이`, `양향으로`, `케이트를`은
각각 현재 자료의 명사와 조사 분석과 경쟁하며 `대는`은 검색 계획의 복구 앵커를
만들지 못했습니다. `배힝기로`는 두 개의 모음 키가 달라집니다. `맣`의 명사 분석에는
중세 국어의 어휘 근거가 있고 `케이트`는 고유명사로 분석됩니다. 실제 원문에서 관찰한
이 경쟁을 보존했습니다. 모든 정책에서 원문, 교정문 및 음성 실행은 완료됐습니다.
[KSL r2.18 원자료와 CC BY-SA 4.0](https://github.com/UniversalDependencies/UD_Korean-KSL/tree/r2.18) ·
[옛말 `맣`의 출처](https://korean.go.kr/front/onlineQna/onlineQnaView.do?mn_id=&pageIndex=1&qna_seq=327819) ·
[고정 표적](assets/natural-ksl-p2-holdout.tsv)

독립 두벌식 2,622건의 전체 좌표와 지표는 기존 관측 SHA-256
`b0d9b2520528520a1af7ac5be84147d66057f0a0a1749fd13b53bc3639bf34e5`와 일치합니다.
Fuzzy+Precise는 Raw·계약 TP/FP/TN/FN 2,187/488/0/423, P/R/F1
81.76/83.79/82.76%였습니다. 자연 Git 교정의 줄 검색도 참조 처리 직후 빌드와
전체 반환 및 진단 해시가 같았습니다. [기존 교정·두벌식 채점 설정](2026-12-05-p2-m1-integration.md)

## 대용량 원문

1 GiB Wikimedia 원문의 Raw 파일, Auto 파일, Auto stdin 상세 JSON은 경로를 제외한
전체 해시 `94b076f92b11b96adbe3c002ea359c7afdd69881cd1667dbad48189e52b48147`로
일치합니다. 각각 5,991줄, 고유 core 6,603개 및 종료 0을 기록했습니다. 통합 단일
관측의 최대 RSS는 각각 66.53, 95.97, 95.25 MiB였습니다. 동일 정책의 반복 측정
결과는 별도 보고서에 있습니다. 복합 Markdown 46,001개와 지역 표현 비교 5,040개의
UTF-8 범위와 조각은 이전 해시와 일치했습니다.
[Auto 참조와 반복 측정](2026-12-11-auto-reference-catalog.md)

Text의 최상위 블록 경계를 확정한 후속 통합 실행에서 같은 1 GiB 원문의 파일과 stdin은
각각 5,861줄, 고유 core 6,446개와 같은 상세 JSON 해시를 반환했습니다. Auto의 전체
반환 해시도 보존했습니다. [Text와 Auto의 최종 대조](2026-12-11-text-root-transitions.md)

한 물리적 줄에서 Raw·Auto 일반·상세 및 JSON Lines가 1,000,001개의 전체 반환을
보존했습니다. 8 MiB 밀집 Raw Precise 상세 JSON은 교대 5회에서 116,508개 구와
233,016개 atom 및 기존 검증 한도 진단을 보존했습니다. 전체 출력 SHA-256은
`c43d711b001f020db74a58e8dcfd504ca696dabcdab9928f8310e5d81b52e2d2`입니다.
목적격 창 변경의 해당 실행 시간 중앙값은 12.11→12.59초, 최대 RSS는 84.00→84.25 MiB였습니다.
[문형 판정 범위와 비용](2026-12-11-adaptive-frame-precision.md)

## WASM 반복 실행

Node.js에서 고급 WebAssembly를 초기화하고 Full POS, compact component 및 문형을
한 번 적재했습니다. 같은 준비된 질의로 10,000회 검색하고, Smart·Fuzzy·Precise 및
결합 정책의 새 질의를 10,000회 컴파일·검색·해제했습니다. 최대 원문은 약 3.36 MB이며
한 번에 70,000개를 반환하는 검색이 네 번 포함됐습니다. 연속 호출의 p50·p95·p99는 준비된
검색 0.029·1.75·17.06 ms, 컴파일 0.61·0.71·0.75 ms, 새 질의 검색 0.057·4.98·5.11 ms였습니다.

선형 메모리는 검색 1,000회까지 68.63 MiB였습니다. 첫 대량 반환에서 146.75 MiB로
늘었고 검색 10,000회와 매처 해제 이후에도 같은 용량을 유지했습니다. 명시적 GC 후
JS heap은 2,500회 7.95 MiB, 10,000회 8.15 MiB였습니다. Node Worker는 23 B·23,000 B
원문으로 10,000회를 완료했고 100·1,000·10,000회에 선형 메모리 62.69 MiB를 기록했습니다.
Worker의 23 B 검색 왕복 시간은 p50·p95·p99 각각 0.042·0.064·0.206 ms였습니다.
Rust 객체별 생존량은 별도 계측 항목입니다. 격리된 Chrome 세션에서도 같은 WASM으로
100·1,000·10,000회 관측과 Worker를 검증했습니다. [Chrome 장시간 성능](2026-12-11-wasm-browser-session.md)

[전체 범위 해시와 반복 실행 관측](assets/2026-12-11-p2-integration/observations.json)

## 재현 명령

```sh
cargo build -p kfind-cli --release --locked --features contextual-evidence
cargo build --manifest-path tools/morph-compare/runner/Cargo.toml \
  --bin search-workload --release --locked
tools/morph-compare/workflows/setup.sh fixtures FIXTURE_ROOT
node docs/benchmarks/assets/combine-p2-quality.mjs NATIVE_REPORT EXTERNAL_REPORT
node docs/benchmarks/assets/natural-ksl-p2-holdout.mjs KFIND DATA_DIR KSL_TEST FIXTURES
node --expose-gc docs/benchmarks/assets/wasm-lifetime.mjs WASM_DIR DATA_DIR
node --expose-gc docs/benchmarks/assets/wasm-worker-lifetime.mjs WASM_DIR DATA_DIR
node site/scripts/export-integration-benchmarks.mjs --check
```

Native 평가 명령은 `tools/morph-compare/workflows/run.py --backend 'native-*' --backend literal-scan --runs 5`에
Canonical·Query Matrix·Robust·Human fixture 및 `real_corpus/intent-tasks.tsv`를 전달합니다.
`DATA_DIR`은 같은 Full POS `lexicon.bin`, `morphology-component-compact.kfc`, `krdict.kfpf`를
포함합니다. `WASM_DIR`은 사이트가 사용하는 `web` 타깃 고급 WASM과 JavaScript 바인딩입니다.
