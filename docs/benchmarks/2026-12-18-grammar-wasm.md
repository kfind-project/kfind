# 문법 검색 대조와 WASM 배포 비용

2026-12-18 macOS arm64에서 안정판 v2.4.0 `4d0b32c707f6160e85faac97b8325d8e092b3291`과
시작점 `1eca8c427112f8c18341844c6705080d33d5cd84`을 별도 작업 트리에서 빌드했다.
두 버전의 Rust 소스와 공개 사전은 같다. 검색 규칙과 정답은 유지했다.

## 품질 기준선

행렬 순서는 TP/FP/FN/TN, 비율은 정밀도/재현율/F1(%)이다. 분모가 없는 비율은 —로 표시했다.
명시 품사 Smart는 UD 2.18의 Kaist 고정 fixture와 hard-negatives.jsonl을 사용했다.
dev에서 원래 검토 9건 중 4건을 재분류하고 5건을 제외한다. test는 1건 재분류,
2건 제외다. 음성은 5건 재분류다. 보정 후에도 남은 FP 7건은 기준선에 포함한다.

| 평가 | 원행렬 | 원지표 | 계약 행렬 | 계약 지표 |
|---|---|---|---|---|
| dev | 493/1/7/499 | 99.80/98.60/99.20 | 489/3/2/501 | 99.39/99.59/99.49 |
| test | 496/0/4/500 | 100/99.20/99.60 | 494/0/3/501 | 100/99.40/99.70 |
| hard-negative | 0/12/0/33 | 0/—/0 | 5/7/0/33 | 41.67/100/58.82 |
| KSL 원문 Recall | 129/0/73/202 | 100/63.86/77.95 | 129/0/73/202 | 100/63.86/77.95 |
| KoLLA 원문 Recall | 33/0/14/47 | 100/70.21/82.50 | 33/0/14/47 | 100/70.21/82.50 |
| KAIST Smart 범위 | 7126/3538/3554/— | 66.82/66.72/66.77 | 7126/3538/3554/— | 66.82/66.72/66.77 |
| 추가 자동 표본 Smart·Precise 각각 | 3523/0/2/2170 | 100/99.94/99.97 | 3523/0/2/2170 | 100/99.94/99.97 |

마지막 네 행은 계약 검토 0건이다. Recall과 추가 표본은 문서·질의 적중을 센다.
dev FN 44는 `45baef885`의 full-POS Smart 456/500, 15는 `753c67103`에서 기록한
485/500이다. [7월 측정](2026-07-18-attached-nominal-suffix.md)도 485/500이다.
다른 시점의 차이를 이번 변경의 효과로 계산하지 않는다.

### 원문과 범위

- [6,000행](2026-12-17-smart-6000.md)의 원문 해시와 UTF-8 위치를 복원했다.
  기존 보호 3,177개와 재판정 311개는 모두 원래 범위를 유지했다. 기존 제거 409개,
  확장 8개는 원래 범위를 반환하지 않았다. 유보 2,057개 중 2,056개, 잔여 38개 중
  37개가 원래 범위와 같았다. ‘주셨’과 ‘했’은 각각 ‘주셨잖아요’와 ‘했잖아요’로
  끝이 확장됐다. 두 집합의 문법 재판정은 미완료다.
- [17,000쌍](../../tools/release/parity/README.md)의 Smart와 Precise에서
  안정판·시작점·후보의 원문 범위, 순서, 출처·규칙 경로 및 상태를 대조했다.
  Smart 11,378개와 Precise 11,376개가 각 버전에서 일치했다. Precise 한도는
  26쌍이다. [진입 계측](2026-12-17-upgrade-review.md)의 원시 로그에서 시간을
  제외한 34,000행이 재실행과 일치했다. 같은 판정 소스(`baba330ae`)의 로그를
  다시 집계하면 경쟁 2,830개 중 즉시 유지 1,199개, 판정 진입 1,631개다.
  전체 진입 3,188개 중 한도 보존은 29개(정규화 27, 바이트 2), 제거는 2개다.
- KAIST 10,000쌍에서 중복 반환은 0개다. 정확 일치 후 최대 대응한 3,334쌍은
  시작만 같은 2,132쌍, 끝만 같은 1,148쌍, 양끝이 다른 54쌍이다.
  대응되지 않은 반환 204개와 정답 220개를 포함해 원행렬을 보존했다.
  겹침만으로 조사·어미 경계 오류나 독립 결함으로 확정하지 않는다.
- [자연 원문](../../tools/morph-compare/natural/sources.json)의 뉴스 2,000쌍,
  영화평 2,000쌍, 숙박 후기 677쌍, 행정 549쌍, 기술 469쌍을 추가했다.
  기존 gold·diversity 문서 ID, 6,000행과 17,000쌍의 원문까지 대조해
  정규화 중복 2,911건과 5그램 Jaccard 0.8 이상 3건을 걸렀다.
  원본 순서로 noun_cases를 적용한 자동 정답이다. 새 질의 문자열 97쌍,
  작성자·어휘 계열 독립성 미확인, 독립 검수 0건이다. 영화평과 숙박 후기를
  상품평으로 합산하지 않는다. 문학·상품평·비표준·추출 오류의 새 봉인군은 없다.
  2,171문서의 전체 범위 일치율 평균 99.97%, 문서 복원 추출 1,000회(seed 220)
  95% 구간 99.91–100%, 질의 평균 99.88%다. 두 버전의 차이는 0이다.
  누락은 같은 제목의 ‘음악가’를 ‘음악’과 ‘음악 | 영화’로 찾는 두 경우다.
  받침 뒤 주격 조사로 ‘가’를 붙인 자동 분절은 검토가 필요하다. 원정답을 보존했다.

### 경계와 복구

[고정 검사](../../scripts/check-smart-boundaries.mjs)는 ‘나는 학생이다’에서 나다·날다,
‘대가리 하나’에서 대다·가다를 각각 확인한다. ‘고단한 삶을 살았다’의 Smart는
10–16과 17–26을 반환하고 Precise는 17–26을 반환한다. ‘주세요’ 안의 세다,
‘내세우는’ 안의 명사 세, ‘자기를’ 안의 명사 기는 Smart에서 반환되지 않았다.

[복구 추적](2026-12-14-recall-residuals.md)의 KSL 누락은 앵커 없음 7, 앵커만 8,
원문 경쟁만 50, 편집 근거 6, 질의 불일치 2다. KoLLA 누락은 14건이다.
별도 exploratory 진단에서 원문 경쟁 검사를 끄면 KSL 양성 126→181, 음성 적중
0→1, KoLLA 양성 32→46, 음성 적중 0→3이다. 국소 검사만 끌 때 적중 수는 같았다.
추가 반환의 유효성은 개별 미판정이다. ‘먹어봣는데’는 먹다의 교정으로 잡히지만
‘봣을때’의 보다와 ‘할수잇다’의 하다는 미반환이다. ‘먹을수잇어요’의 먹을,
‘낫게하려면’의 낫게는 부분 일치다. 복합 오류의 완전 복구로 세지 않았다.
명사 코덱봇은 이·으로·처럼을 포함해 반환했다. n:API42는 Smart에서 API42를,
API42는, xAPI42를 모두 미반환하고 Fuzzy에서는 unsupported였다.

[장문 280개](2026-12-17-grammar-boundaries.md)에 대한 시작점의 미완료는
118질의, 반환은 582개다. 보관된 진단 빌드와 당시 사전의 기본·2배·4배·인접 적응형은
각각 118/33/0/115질의 미완료, 624/778/790/646개 반환이다. 기존 기본 975개는
중복을 제거한 실패 위치다. 4배의 추가 166개는 기존 정상/오류/유보 97/47/22,
하다·되다 제외 48/46/18이다. 재판정 없이 한도를 확대하지 않았다.
시작점의 파일·stdin·1바이트·17바이트 쓰기는 10개 입력의 상태와 좌표가 일치했다.
63/64자와 255/256바이트는 완료, 65자·257바이트와 6,210바이트는 partial이었다.

## 실행 비용

Full 사전으로 질의순 17,000쌍을 한 프로세스에서 차례로 실행했다.
Rust의 search, search_first, visit_matches를 각각 호출했다. 신규 행만 매회
compile을 포함하고 나머지는 직전 질의와 같으면 매처를 재사용한다.
초기 1회 후 새 프로세스 5회의 중앙값이다. 프로세스 최대 RSS 중앙값은
109,707,264바이트다. 공유 프로세스의 RSS를 모드별 비용으로 나누지 않았다.

| 출력 | Smart 합계 ms | Precise 합계 ms | 배수 | Smart p50/p95 µs | Precise p50/p95 µs |
|---|---:|---:|---:|---|---|
| 상세 | 201.45 | 816.29 | 4.05 | 9.92/27.25 | 48.42/126.25 |
| 목록 | 193.53 | 267.88 | 1.38 | 9.54/26.25 | 10.58/57.08 |
| 첫 일치 | 185.00 | 258.96 | 1.40 | 9.54/23.17 | 10.33/55.00 |
| 집계 | 194.31 | 259.84 | 1.34 | 9.75/26.29 | 10.33/55.54 |
| 신규 목록 | 952.71 | 1000.31 | 1.05 | 50.88/137.79 | 51.74/157.13 |

상세 출력에서만 2배 목표를 넘었다. 문장 단위 캐시와 반복 판정 캐시는
이미 contextual_verifier에서 사용한다. 추가 캐시의 할당과 수명은 미검증이다.

## WASM 빌드

후보 `95f625cda43f3e15616ab0ad44596a61719306d7`은 wasm32-unknown-unknown
release에서 최적화 수준 3을 유지하고 코드 생성 단위를 1로 설정했다.
안정판과 시작점의 바이너리는 각각 같은 SHA-256이다. bundler와 nodejs는
같은 바이너리를 한 번만 설치한다. 단위는 바이트다.

| 모듈 | 안정판·시작점 | 후보 | 증감 | 비율 |
|---|---:|---:|---:|---:|
| Core | 4,479,416 | 3,981,549 | −497,867 | −11.11% |
| Core gzip | 1,534,584 | 1,424,390 | −110,194 | −7.18% |
| Core Brotli | 1,271,899 | 1,204,316 | −67,583 | −5.31% |
| Contextual | 4,520,754 | 4,020,711 | −500,043 | −11.06% |
| Contextual gzip | 1,550,146 | 1,441,467 | −108,679 | −7.01% |
| Contextual Brotli | 1,285,571 | 1,218,492 | −67,079 | −5.22% |
| Core npm 압축/해제 | 15,206,185 / 48,182,039 | 15,099,079 / 47,684,368 | −107,106 / −497,671 | −0.70% / −1.03% |
| Contextual npm 압축/해제 | 1,568,400 / 4,672,542 | 1,459,858 / 4,172,499 | −108,542 / −500,043 | −6.92% / −10.70% |

JS 원본/gzip/Brotli는 Core 진입 333/220/193, glue 42,709/6,712/6,470,
Node 45,500/6,976/6,668이다. Contextual은 각각 376/244/212,
49,383/7,078/6,829, 52,264/7,353/7,041이다.
공통 Precise에 필요한 Rust 통사 기능은 두 빌드에 들어간다. WASM 전용
Contextual API와 문형 디코더 표식은 Core 검사에서 제외 대상이다.

Core gzip에서 fat LTO는 99바이트, 수준 2는 16,444바이트 늘었다.
수준 z는 KFPF1 표식 검사에 실패했다. 수준 s는 1,300,705바이트로 줄었으나
설치본 17,000쌍의 상세 Smart가 374.33→444.24ms, 상세 Precise가
1,030.32→1,267.39ms로 늘었다. 브라우저의 사전 사용 첫 검색도 376.9→426.3ms였다.

### 설치본과 브라우저

설치한 Core에서 [측정기](assets/wasm-search-cost.mjs)로 같은 17,000쌍을
질의순으로 실행했다. 시작점과 후보를 번갈아 새 Node 프로세스에서 예열 1회,
측정 5회 실행했다. search 호출 시간 합계의 중앙값이며 준비·해시는 제외했다.
네 조합 각각 17,000쌍의 전체 JSON 해시가 모든 회차에서 같았다.

| 출력 | 시작 ms | 후보 ms | 증감 |
|---|---:|---:|---:|
| Smart 목록 | 458.42 | 457.51 | −0.20% |
| Smart 상세 | 387.66 | 380.71 | −1.79% |
| Precise 목록 | 436.54 | 429.50 | −1.61% |
| Precise 상세 | 1045.03 | 1061.01 | +1.53% |

Node 초기화는 scripts/benchmark-npm-startup.cjs에서 설치용 모듈을 불러온 뒤
내장 사전 20.22→18.28ms, 전체 품사와 성분 122.46→121.68ms다.
각각 RSS는 52,938,960→45,713,568바이트와 152,619,360→154,257,832바이트다.

Vite 8.1.4와 vite-plugin-wasm 3.6.0의 production 앱을 로컬 HTTP에서
gzip으로 제공했다. Playwright 1.66.0의 headless Chromium에서 새 컨텍스트와
같은 컨텍스트의 두 번째 페이지를 한 쌍으로 예열 1회, 측정 5회 실행했다.
전송은 서버가 보낸 HTML·JS·WASM·자료 본문의 합이며 헤더를 제외했다.
첫 결과는 페이지 시작부터, 반복은 같은 페이지 20회 평균의 중앙값이다.

| 경로 | 빈 캐시 요청 | 본문 B 시작→후보 | 첫 결과 ms | 반복 ms | 재방문 ms |
|---|---:|---|---|---|---|
| 걸었다 Literal | 4 | 1,543,650→1,433,431 | 54.6→54.4 | 0.030→0.025 | 50.9→51.3 |
| Worker Literal | 6 | 1,555,891→1,445,672 | 78.3→76.9 | 0.085→0.085 | 73.9→72.4 |
| v:걷다 Smart | 7 | 15,038,830→14,928,611 | 363.3→354.7 | 0.425→0.350 | 359.7→349.4 |
| Contextual 걷다 | 3 | 1,557,810→1,449,096 | 56.6→55.2 | 0.020→0.040 | 53.7→52.5 |

후보의 빈 캐시 20회에서 엔진 요청은 각 1건, Literal 두 경로 10회의 선택 사전
요청은 0건이다. Smart는 전체 품사 1,728,057, 보강 5,913, 성분 11,761,210바이트를
추가로 받았다. 재방문에서는 Smart만 성분 1건을 다시 받았다.
컴파일·인스턴스화와 선형 메모리는 분리 측정하지 않았다. 짧은 반복 시간의
차이를 속도 개선 근거로 쓰지 않았다.

## 재현 자료

Rust 1.97.0 release, Node 26.15.0, wasm-pack 0.15.0, wasm-bindgen 0.2.126,
wasm-opt 117, zlib 1.2.12, Brotli 1.2.1 quality 6을 사용했다.
검색 자료는 data/generated의 full-pos·morphology-component-compact 해시와
data/enriched/predicates.tsv, data/frames/krdict.kfpf를 사용한다.
dev·test는 [Dockerfile](../../tools/morph-compare/Dockerfile)의 dataset.py와
apply_fixture_contract.py로 생성한다. 아래 D는 SDK의 share/kfind다.

```sh
export KFIND_FULL_POS_LEXICON="$D/lexicon.bin"
export KFIND_COMPONENT_RESOURCE="$D/morphology-component-compact.kfc"
export KFIND_ENRICHED_PREDICATES="$D/predicates.enriched.tsv"
cargo build --locked --release --manifest-path tools/morph-compare/runner/Cargo.toml
runner=tools/morph-compare/runner/target/release/morph-benchmark-runner
for input in target/dev.jsonl target/test.jsonl tools/morph-compare/hard-negatives.jsonl; do
  "$runner" boundary full-pos smart "$input" "target/$(basename "$input").json"
done
node scripts/check-smart-boundaries.mjs target/release/kfind "$D"
scripts/benchmark-run.sh run --name core -- scripts/build-wasm-profiles.sh core
scripts/benchmark-run.sh run --name contextual -- scripts/build-wasm-profiles.sh contextual
scripts/benchmark-run.sh run --name package -- scripts/check-npm-package.sh
scripts/benchmark-run.sh run --name contextual-package -- scripts/check-contextual-package.sh
scripts/benchmark-run.sh run --name search -- node docs/benchmarks/assets/wasm-search-cost.mjs \
  target/contextual-package/both/node_modules/@kfind/kfind target/input.jsonl
```

| 입력 | SHA-256 |
|---|---|
| dev | 694141b8d576f63437f291410a833b831e8f0c83ff250a9be258e1f7cda2e8bf |
| test | ad9efd9a90b317556f63aff7f8207f2ee8117bf650dda4702ec120cd97d7dd70 |
| hard-negative | 51b0229880144e9d228de2427dd7f20d49a4c66edc25a43f901b436e1a71326a |
| 6,000행 aligned-status.tsv | e7f754e3b389a4ba1a6229feb00de33db124a33bf17019ccc858f814e17a5dd5 |
| 17,000쌍 | 82089e23b913e742835ca6c4ca4ad17cd1e5d43fc3528b154c2f50e6fe92ec7d |
| 추가 자동 표본 | 53f19c9303a3219767c3d99f7a9f163d244d82a8098f235863bbe0e10af06632 |
| 장문 | 38211e743bbe4198ef0a9f3758cab2e98fa15f38ede81922b1d426a1b99c43b9 |
| Core 후보 | f60aed8a43ba756c3ebee158320db19333c5c54937500d40b823a91168cd7aef |
| Contextual 후보 | d2b16222594e75c6da7931d11cbf10ea299c33ec5a8817e0a0a05cd6c648c8dd |
