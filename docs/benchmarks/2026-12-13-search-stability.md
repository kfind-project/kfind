# 통합 검색 비용과 검증 범위

시작 커밋은 `694585e7b0972bdb27457441140da18d6dc14097`이다.
[상세 출력](2026-12-13-output-stability.md), [복구 경쟁](2026-12-13-fuzzy-source.md),
[의문형](2026-12-13-questions.md), [주석 투영](2026-12-13-comment-projection.md)을 합친
crates 트리 `40848103e69af02c1ed9717af7777f4fcd830699`에서 외부 비교와
[새 문서 평가](2026-12-13-long-originals.md)를 실행했다.
macOS 26.6.2 arm64, M1 Max, Rust 1.97.0, Node 26.15.0을 사용했다.

## 1 GiB Auto 상세 JSON

[기존 Wikimedia 입력](2026-12-13-structured-large.md)에서 `걷다`를 단일 스레드로
조회했다. 별도 빌드와 측정을 분리하고 예열 1회 뒤 5회 교대했다.
도입 전 `79666902c6958fdd0d9d9a69c4ba310b8c4d5dc9`와 시작 커밋의 상세 해시,
종료 상태와 진단이 일치했다. 중앙값과 최소·최대는 다음과 같다.

| 지표 | 도입 전 | 시작 커밋 |
| --- | --- | --- |
| 전체 초 | 14.886 [14.830,15.000] | 12.686 [12.581,13.151] |
| 최초 출력 초 | 2.529 [2.506,2.568] | 2.270 [2.261,2.310] |
| 최대 RSS B | 98893824 [97845248,100712448] | 99106816 [97746944,101269504] |

전체 중앙값은 14.78% 감소했다. 기존 단발 20.72→35.36초는 재현되지 않았다.
실행 파일 SHA-256은 각각 `fa28636604e8318831a98a8b5328585038d0a184024160f4dc31d16bac20c7ea`,
`5cb084d949889ca212dd45dca210623584b36acc53de5c1f018f1ae6803d3066`이다.

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
export KFIND_BENCH_MODES=auto KFIND_BENCH_DETAILS_ONLY=1
for r in 0 1 2 3 4 5; do
  a=$OLD b=$START
  if ((r%2)); then a=$START b=$OLD; fi
  scripts/benchmark-run.sh run --name wiki-details -- node docs/benchmarks/assets/structured-throughput.mjs "$a" "$b" "$DATA" "$WIKI1G"
done
```

npm CLI에서 `scripts/test-npm-package.cjs`의 지연 참조 표본을 같은 순서로 연결해
`--text --json v:걷다 -`에 전달했다. 16 MiB 이상의 미확정 원문에서
정의가 있는 링크와 마지막 활용만 UTF-16 1..9와 16777284..16777287로 반환했다.
코드 펜스 안의 정의는 적용되지 않았다.

## KSL 원문 근거와 편집

[원문 경로 집계](2026-12-13-particle-proof.md#원문-경로별-누락)의 ID를
[정책 대조](2026-12-13-fuzzy-source.md)의 `ablate-source.json`과 연결했다.
원문 전체 어절의 바이트 범위와 같은 복구만 셌다. 체언은 조사 경로를 포함한다.

| 확인된 원문 경로 | 누락 | 원문 경쟁 해제로 회수 | 자모 치환 / 삽입 / 삭제 / 키 치환 |
| --- | ---: | ---: | --- |
| 체언 | 36 | 31 | 20/5/4/2 |
| 용언 | 9 | 4 | 2/1/0/1 |
| 지정사 | 3 | 0 | 0/0/0/0 |
| 체언·용언 | 21 | 20 | 17/3/0/0 |
| 세 경로 | 3 | 3 | 3/0/0/0 |
| 세 경로 미확인 | 18 | 1 | 0/0/0/1 |

세 경로 미확인의 한 건은 `요소리고`의 키 치환이며 교정문 자체의 반환 범위가
전체 어절과 달랐다. 표의 경로 여부만으로 문맥상 유효성이나 오류를 확정할 수 없다.

## 외부 검색기

제품 커밋 `0d607664e647bc72e3160adb653c31fd3d6cd42f`와 측정용 로컬 통합 커밋
`015756380b202aca7759c7a3f622a854bd79fc43`의 crates, data, packages가 같다.
Python 3.13.18, Java 24.0.2, Kiwi 0.25.1(model 0.25.0), MeCab-ko 1.0.3(dic 1.0.0),
Lucene Nori 10.6.1, 저장소에 고정된 Lindera 7.3.0(embedded ko-dic)을 사용했다.
[이전 비교](2026-12-12-external-search-engines.md)의 별도 Lindera 7.4.2와
버전이 다르다. Native search-workload와 Lindera SHA-256은
`97494d1f794becf19a20f796fd8f968bf8c587fe3bbb72bdb57581cc4a6339db`,
`33e491d6da5a3f647612652c2bd4a7f0c9b4a428213d30c7df1838509a948ef1`이다.

| 자료 | 문서 | 질의 | 문서와 질의 SHA-256 |
| --- | ---: | ---: | --- |
| canonical | 745 | 1000 | 2fd8ec82c420580cae554f7c003a8f39a63c66e48750af4be56b5769c1ea1959 |
| robust | 293 | 500 | e6ddeee83c6fac54c1a14abf2a69818c1d30fc93f35effff4f8f2370b399bc65 |
| query-matrix | 434 | 2604 | 174739cfbc03b9463386566f80c705086d6fbe81a863c3a2c93577764633faea |
| corpus-1048576-split | 28 | 5 | c48f623a35e637773909dc102b1f6aa3fb9cd0240a8f9ad84a95cdb9dbb4fd0c |
| corpus-1048576-joined | 1 | 5 | fae5e6f560493f32a549c447ad8e497c7010aae443f95142a6abe88018c9ac22 |

총 56개 조건에서 예열 포함 336회 실행했다. 실행 실패·반복 결과 차이·생략한 자료는
없었다. Native 두 경로는 Smart와 구문 정밀 판정이다. robust는 비표준 입력 자료이고
이 비교에서 Fuzzy를 켜지 않았다. Kiwi·MeCab-ko·Lindera는 분석한 표제어와 품사를,
Nori는 분석한 term의 합집합을 검색한다. 품사와 범위 계약이 다르다.

### 품질

TP/FP/TN/FN과 precision/recall/F1(%)이다. 검토가 없는 행은 두 값이 같다.

| 자료 | 구현 | raw | 계약 보정 | 검토 |
| --- | --- | --- | --- | ---: |
| canonical | kiwi-scan | 412/0/500/88 · 100.00/82.40/90.35 | 412/0/501/85 · 100.00/82.90/90.65 | 3 |
| canonical | kiwi-postings | 412/0/500/88 · 100.00/82.40/90.35 | 412/0/501/85 · 100.00/82.90/90.65 | 3 |
| canonical | kiwi-sqlite | 412/0/500/88 · 100.00/82.40/90.35 | 412/0/501/85 · 100.00/82.90/90.65 | 3 |
| canonical | mecab-ko-scan | 391/0/500/109 · 100.00/78.20/87.77 | 391/0/501/106 · 100.00/78.67/88.06 | 3 |
| canonical | lindera-scan | 390/0/500/110 · 100.00/78.00/87.64 | 390/0/501/107 · 100.00/78.47/87.94 | 3 |
| canonical | native-inflection-smart | 496/0/500/4 · 100.00/99.20/99.60 | 494/0/501/3 · 100.00/99.40/99.70 | 3 |
| canonical | native-syntax | 496/0/500/4 · 100.00/99.20/99.60 | 494/0/501/3 · 100.00/99.40/99.70 | 3 |
| canonical | nori-lucene | 377/2/498/123 · 99.47/75.40/85.78 | 375/2/499/122 · 99.47/75.45/85.81 | 3 |
| robust | kiwi-scan | 203/0/250/47 · 100.00/81.20/89.62 | 203/0/250/47 · 100.00/81.20/89.62 | 0 |
| robust | kiwi-postings | 203/0/250/47 · 100.00/81.20/89.62 | 203/0/250/47 · 100.00/81.20/89.62 | 0 |
| robust | kiwi-sqlite | 203/0/250/47 · 100.00/81.20/89.62 | 203/0/250/47 · 100.00/81.20/89.62 | 0 |
| robust | mecab-ko-scan | 206/0/250/44 · 100.00/82.40/90.35 | 206/0/250/44 · 100.00/82.40/90.35 | 0 |
| robust | lindera-scan | 207/0/250/43 · 100.00/82.80/90.59 | 207/0/250/43 · 100.00/82.80/90.59 | 0 |
| robust | native-inflection-smart | 199/0/250/51 · 100.00/79.60/88.64 | 199/0/250/51 · 100.00/79.60/88.64 | 0 |
| robust | native-syntax | 199/0/250/51 · 100.00/79.60/88.64 | 199/0/250/51 · 100.00/79.60/88.64 | 0 |
| robust | nori-lucene | 186/0/250/64 · 100.00/74.40/85.32 | 186/0/250/64 · 100.00/74.40/85.32 | 0 |
| query-matrix | kiwi-scan | 1107/0/1302/195 · 100.00/85.02/91.91 | 1106/0/1304/190 · 100.00/85.34/92.09 | 25 |
| query-matrix | kiwi-postings | 1107/0/1302/195 · 100.00/85.02/91.91 | 1106/0/1304/190 · 100.00/85.34/92.09 | 25 |
| query-matrix | kiwi-sqlite | 1107/0/1302/195 · 100.00/85.02/91.91 | 1106/0/1304/190 · 100.00/85.34/92.09 | 25 |
| query-matrix | mecab-ko-scan | 1041/0/1302/261 · 100.00/79.95/88.86 | 1040/0/1304/256 · 100.00/80.25/89.04 | 25 |
| query-matrix | lindera-scan | 1036/0/1302/266 · 100.00/79.57/88.62 | 1035/0/1304/261 · 100.00/79.86/88.80 | 25 |
| query-matrix | native-inflection-smart | 1290/3/1299/12 · 99.77/99.08/99.42 | 1288/2/1302/8 · 99.84/99.38/99.61 | 25 |
| query-matrix | native-syntax | 1290/3/1299/12 · 99.77/99.08/99.42 | 1288/2/1302/8 · 99.84/99.38/99.61 | 25 |
| query-matrix | nori-lucene | 988/15/1287/314 · 98.50/75.88/85.73 | 985/15/1289/311 · 98.50/76.00/85.80 | 25 |

### 비용

1 MiB 원문에서 같은 첫 질의 24회(same)와 다섯 질의를 순환하는 24회(mixed)를
분리했다. 5회 측정의 중앙값이다. 준비는 리소스 읽기·초기화·문서 분석과 좌표 변환,
색인은 생성·기록·열기 단계별 중앙값을 각각 더했다. 입력 역직렬화는 제외했다.
Lindera는 분석기 하위 프로세스와 전달 비용을 준비에 포함한다. Nori는 문서 분석이
색인에 포함된다. 첫 질의는 준비 후 한 번, 반복은 나머지 23회 중앙값이다.
혼합 반복에는 처음 등장한 질의도 있다. 시간 단위는 ms, 최대 RSS는 MiB다.

| 배치 | 순서 | 구현 | 준비 | 색인 | 첫 질의 | 반복 | RSS |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| split | same | kiwi-scan | 3663.628 | 0.000 | 8.651 | 7.158 | 926.7 |
| split | same | kiwi-postings | 3647.410 | 24.154 | 0.020 | 0.002 | 923.5 |
| split | same | kiwi-sqlite | 3636.587 | 233.176 | 0.125 | 0.021 | 922.4 |
| split | same | mecab-ko-scan | 550.939 | 0.000 | 10.572 | 9.968 | 255.3 |
| split | same | lindera-scan | 1474.381 | 0.000 | 15.598 | 15.570 | 542.4 |
| split | same | native-inflection-smart | 42.626 | 0.000 | 1.746 | 1.341 | 63.3 |
| split | same | native-syntax | 42.555 | 0.000 | 1.694 | 1.316 | 63.3 |
| split | same | nori-lucene | 94.440 | 825.598 | 12.791 | 0.176 | 212.6 |
| split | mixed | kiwi-scan | 3717.938 | 0.000 | 8.579 | 7.461 | 926.0 |
| split | mixed | kiwi-postings | 3636.055 | 23.705 | 0.020 | 0.008 | 919.8 |
| split | mixed | kiwi-sqlite | 3664.017 | 236.273 | 0.140 | 0.049 | 922.7 |
| split | mixed | mecab-ko-scan | 558.358 | 0.000 | 10.024 | 10.835 | 254.8 |
| split | mixed | lindera-scan | 1481.536 | 0.000 | 15.811 | 16.175 | 542.4 |
| split | mixed | native-inflection-smart | 42.124 | 0.000 | 1.787 | 10.245 | 66.5 |
| split | mixed | native-syntax | 42.459 | 0.000 | 1.725 | 11.048 | 66.4 |
| split | mixed | nori-lucene | 92.641 | 814.697 | 13.962 | 0.241 | 213.3 |
| joined | same | kiwi-scan | 5936.674 | 0.000 | 17.521 | 12.190 | 1313.6 |
| joined | same | kiwi-postings | 5930.393 | 36.432 | 0.018 | 0.003 | 1314.4 |
| joined | same | kiwi-sqlite | 5914.619 | 393.459 | 0.127 | 0.021 | 1314.2 |
| joined | same | mecab-ko-scan | 605.417 | 0.000 | 21.030 | 18.902 | 568.8 |
| joined | same | lindera-scan | 1489.462 | 0.000 | 28.438 | 24.819 | 564.4 |
| joined | same | native-inflection-smart | 42.380 | 0.000 | 2.105 | 1.671 | 63.6 |
| joined | same | native-syntax | 42.291 | 0.000 | 2.091 | 1.597 | 63.7 |
| joined | same | nori-lucene | 92.650 | 789.371 | 12.980 | 0.151 | 212.5 |
| joined | mixed | kiwi-scan | 5936.419 | 0.000 | 17.477 | 12.277 | 1314.5 |
| joined | mixed | kiwi-postings | 5932.050 | 35.470 | 0.019 | 0.011 | 1315.6 |
| joined | mixed | kiwi-sqlite | 5889.804 | 369.889 | 0.146 | 0.044 | 1312.9 |
| joined | mixed | mecab-ko-scan | 607.340 | 0.000 | 22.076 | 20.266 | 566.9 |
| joined | mixed | lindera-scan | 1478.313 | 0.000 | 27.561 | 28.640 | 563.4 |
| joined | mixed | native-inflection-smart | 42.716 | 0.000 | 2.120 | 10.056 | 67.6 |
| joined | mixed | native-syntax | 43.005 | 0.000 | 2.051 | 10.832 | 68.1 |
| joined | mixed | nori-lucene | 93.048 | 791.336 | 13.610 | 0.216 | 210.0 |

## SQLite

[기존 두 데이터베이스](2026-12-13-sqlite-external.md)의 Raw 상세 결과에서
문서 ID·범위·경로·근거와 검증 상태가 직접 검색, expert, 공개 계획에서 일치했다.
두 후보 계획의 후보 수도 같다. 3회 순환한 컴파일·후보 선별·SQL 준비·검색 합계의
중앙값이다. 복합 질의는 `(n:권한 | n:사용자) v:확인하다`이다. 밀집 `v:하다`는
두 규모에서 직접 검색이 빨랐다. scale SHA-256은
`1158dd28147b473ae896588a7f65e704e960847d947ab47af0eff9b7dbf95bdd`다.

| 행 | 계획 | 질의 | 후보 | 문서 | 일치 | 직접 ms | 공개 ms |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1000 | public | kfind-rare-probe | 2 | 2 | 2 | 12.881 | 0.077 |
| 1000 | public | API | 497 | 435 | 2242 | 13.679 | 10.772 |
| 1000 | public | 복합 | 357 | 23 | 27 | 53.151 | 40.671 |
| 1000 | public | v:하다 | 977 | 738 | 7123 | 239.987 | 242.240 |
| 1000 | public-precise | v:검증하다 | 89 | 58 | 125 | 27.465 | 7.919 |
| 1000 | public-precise | 복합 | 357 | 23 | 27 | 44.366 | 33.730 |
| 10000 | public | kfind-rare-probe | 11 | 11 | 11 | 10.390 | 0.081 |
| 10000 | public | API | 1429 | 1017 | 1577 | 11.726 | 4.010 |
| 10000 | public | 복합 | 259 | 20 | 20 | 34.947 | 5.135 |
| 10000 | public | v:하다 | 9553 | 3402 | 5219 | 173.065 | 177.566 |
| 10000 | public-precise | v:검증하다 | 138 | 76 | 86 | 20.093 | 1.849 |
| 10000 | public-precise | 복합 | 259 | 20 | 20 | 32.042 | 4.506 |

## 고정 문자열

[동일한 1 GiB 조건](2026-12-12-ripgrep-literal-1gib.md)의 입력 SHA-256은
`fbb57e78aec449eb75702a3bdc386d7aca49c7dedea6b870a249db2f4b61a2b7`이다.
예열 뒤 5회씩 한 묶음으로 5회 교대했다. 중앙값은 kfind 52ms, 19692 MiB/s,
13664256 B, ripgrep 16.0.0은 36ms, 28444 MiB/s, 5636096 B였다.
시간 비율 1.444배와 처리량 69.2%는 기존 목표(1.25배 이내, 80% 이상)에
미달했고 RSS는 16 MiB 이내였다.

## 외부 비교 재현

[환경과 fixture 준비](2026-12-12-external-search-engines.md) 후 아래 명령을 사용한다.
`WORK`는 빌드와 외부 도구 경로, `t`는 fixtures가 있는 상위 경로다.
`DATA`는 Full POS와 성분·보강 용언 자료 경로다.

```sh
export CARGO_TARGET_DIR="$WORK"
export KFIND_FULL_POS_LEXICON="$DATA/lexicon.bin"
export KFIND_COMPONENT_RESOURCE="$DATA/morphology-component-compact.kfc"
export KFIND_ENRICHED_PREDICATES="$DATA/predicates.enriched.tsv"
cargo build --locked --release -p kfind-cli --bin kfind --features robust,contextual-evidence
cargo build --locked --release --manifest-path tools/morph-compare/runner/Cargo.toml --bin search-workload
cargo build --locked --release -p kfind-sqlite --example scale --features bundled,kfind/robust,kfind/contextual-evidence
cargo build --locked --release -p kfind-testkit --bin generate-corpus
CARGO_TARGET_DIR="$WORK/lindera" cargo build --locked --release --manifest-path tools/morph-compare/external/lindera-runner/Cargo.toml
BIN="$WORK/release/kfind"
scripts/benchmark-run.sh run \
  --name combined-external \
  -- "$WORK/venv/bin/python" tools/morph-compare/workflows/run.py \
  --output "$WORK/engines" \
  --level standard \
  --runs 5 \
  --repeat 24 \
  --backend native-inflection-smart \
  --backend native-syntax \
  --backend 'kiwi-*' \
  --backend mecab-ko-scan \
  --backend lindera-scan \
  --backend nori-lucene \
  --native "$WORK/release/search-workload" \
  --nori "$WORK/nori" \
  --lindera "$WORK/lindera/release/lindera-benchmark-runner" \
  --fixture "canonical=$t/fixtures/canonical.jsonl" \
  --fixture "robust=$t/fixtures/robust.jsonl" \
  --fixture "query-matrix=$t/fixtures/query-matrix.jsonl" \
  --corpus-source "$PWD/target/structured/wiki.jsonl" \
  --size 1048576 \
  --query noun \
  --query predicate \
  --query dense-particle \
  --query dense-predicate \
  --query absent
for n in 1000 10000; do for mode in public public-precise; do scripts/benchmark-run.sh run --name sqlite-stability -- "$WORK/release/examples/scale" "$mode" "$PWD/target/evaluation/sqlite/$n.db" 3 |tee "$WORK/$mode-$n.jsonl"|wc -l; done; done;
env -u RIPGREP_CONFIG_PATH KFIND_BENCH_REVISION=$(git rev-parse HEAD) KFIND_BENCH_SKIP_BUILD=1 KFIND_BENCH_KFIND_BIN="$BIN" KFIND_BENCH_GENERATOR_BIN="$WORK/release/generate-corpus" KFIND_BENCH_RUNS=5 KFIND_BENCH_SCAN_REPETITIONS=5 KFIND_BENCH_REPORT="$WORK/rg.md" scripts/benchmark-1gib.sh
```

## 실행 계약 대조

제품 변경을 합친 main `0d607664e647bc72e3160adb653c31fd3d6cd42f`를 별도 디렉터리에서
빌드했다. `4b51760b4301227d5c71ef05f0558d98815f9d67`에서 검증 자료만 갱신했다.

| 산출물 | SHA-256 |
| --- | --- |
| CLI contextual-evidence | `4ec9564bf79af91ae15253a3337d67aa2ef1d4e9b975020b79f1d4ea44211af6` |
| Native 비교 실행기 | `27efe0c78f14fe27c77ea5e471b1acd0afe381a684f3828e829a494fc35120a8` |
| npm 설치용 압축 파일 | `875c0e7144edfaa1ed798e8c8152644521bbaf18dd2acf3f35cc2a4b84e387d7` |
| Core WASM, 압축 파일 내부와 동일 | `1ef3c6d7415f4c5fe274bc068fb671547572fb036e60232ee9285921fd3c70a7` |

- Raw 1097개 질의의 22048개 분할에서 일치 범위 차이 0건이다.
- [실행 조건](assets/session-parity.mjs)은 질의와 정책 14개, 인코딩 4개,
  Raw·Auto·Text, 파일·stdin의 336개다. Native와 npm의 좌표 및
  WASM 메모리와 세션 결과가 일치했다.
- [청크 비교](assets/session-recovery.mjs)는 9개 질의에 정밀 판정 유무, 범위 3개,
  고정 시드의 분할 8개를 적용했다. 432개에서 WASM의 일치와 진행 상태가 같았다.
  Native와는 범위, 복구 ID·비용·교정 입력·편집 좌표를 대조했다.
- Rust 워크스페이스 1001개, SQLite 12개, kfind와 kfind-search 전체 기능 207개,
  Python 98개가 통과했다. 구성 간 중복이 있다. npm 독립 설치와 Vite 소비자에서
  성분 파일 37321433 B를 제공했다.

```sh
export CARGO_TARGET_DIR="$PWD/target/$(git rev-parse HEAD)"
out="$CARGO_TARGET_DIR/release"
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
cargo build --release --locked -p kfind --features robust,contextual-evidence
rustc --edition 2024 -O -L dependency="$out/deps" --extern kfind="$out/libkfind.rlib" docs/benchmarks/assets/session-sdk.rs -o "$out/session-sdk"
CARGO_TARGET_DIR="$CARGO_TARGET_DIR/npm" scripts/check-npm-package.sh
npm pack --silent --ignore-scripts --pack-destination "$CARGO_TARGET_DIR/npm" "$PWD/packages/kfind"
node docs/benchmarks/assets/npm-raw-line-parity.mjs packages/kfind/node.js session
node docs/benchmarks/assets/session-parity.mjs "$out/kfind" "$DATA" packages/kfind
node docs/benchmarks/assets/session-recovery.mjs "$out/session-sdk" "$DATA" packages/kfind/node.js
export CARGO_TARGET_DIR="$PWD/target/final-tests"
cargo test --release --locked --workspace
cargo test --release --locked -p kfind-sqlite --features bundled,kfind/robust,kfind/contextual-evidence
cargo test --release --locked -p kfind -p kfind-search --all-features
(cd tools/morph-compare && python3 -m unittest discover --start-directory python --pattern 'test_*.py')
```
