# 용언 활용과 합성 동사 성분 검색

기준선 `d2dd35657636b9b3cfd32f46b0af38c16bb57644`, 구현·회귀 종료
`572c1fdc57e0a730303b676823f906c418610c8a`, 측정 도구 `73a2ebf53`.
[고정 관측](../../tools/morph-compare/predicates/observed.tsv)과
[227쌍별 차이](assets/2026-12-16-predicates.tsv)의 행 순서는 같다.
`=`는 원문과 같은 결과, `-`는 미일치, NA는 입력 미생성이다.
자동 생성한 과거형과 관측 결과는 비교에만 사용했다.

## 고정 표본

199개 전체 어간, 227쌍, 각 빌드에서 입력별 두 질의 1,640회.
Native와 Node WASM에서 기준선은 첨부와 같았고 후보도 두 구현의 원문 범위가 같았다.
1,249건에서 1,324건으로 성분 74건과 전체 1건이 추가되고 삭제는 0건이다.

| 관측 | 기준 | 후보 |
|---|---:|---:|
| 성분 기본형 / -고 / -지만 | 129 / 124 / 124 | 136 / 135 / 135 |
| 과거 입력 / 전체가 -고와 과거 모두 일치 | 139 / 138 | 139 / 139 |
| 기존 103쌍의 성분 과거 유지 | 59/103 | 93/103 |
| 각 빌드에서 전체 두 형태와 성분 -고 일치 중 과거 유지 | 59/103 | 104/114 |

고정 소실군 44쌍 중 34쌍을 복구했다. 표본 선택상 전체 미탐률을 추정할 수 없다.
다음 표의 첫 다섯 행은 선행 용언의 연결형과 뒤 동작의 결합을 수동 검토하고,
MeCab VV 전체 어간과 후행 활용을 대조한 33쌍이다. 어휘가 굳어진 용법도
동일한 분절이 가능하면 보존했다. 뜻별 검색은 채점하지 않았다.

| 처분과 근거 | 전체 표제어 또는 성분 → 전체 |
|---|---|
| 복구 · 동작 뒤에 위치·자세 변화 | 걷어올리다, 들어올리다(들다), 들어앉다(들다), 끌어올리다, 돌아앉다, 쓸어올리다 |
| 복구 · 넣거나 안는 대상에 연속 동작 | 끌어넣다, 끌어안다, 집어넣다, 밀어넣다, 몰아넣다, 잡아넣다, 쓸어안다 |
| 복구 · 들다와 사동형 들이다의 어간 구별 | 끌어들이다, 집어들다, 뛰어들다, 찾아들다, 돌아들다, 잡아들다, 잡아들이다, 뽑아들다, 받아들다, 받아들이다 |
| 복구 · 먹다와의 결합 | 집어먹다, 알아먹다, 잡아먹다, 뜯어먹다, 붙어먹다, 받아먹다 |
| 복구 · 잡다·치다·살다의 동작 결합 | 걷어잡다, 몰아치다, 붙어살다, 받아치다 |
| 복구 · 강조 보조 동사 | 듣다 → 들어먹다 |
| 근거 부족 · 걸어가 두 어간에서 생성되고 앉다와의 결합 출처가 불명확 | 걸다·걷다 → 걸어앉다 |
| 근거 부족 · 해당 분절에서 듣다의 연결을 입증할 자료 필요 | 듣다 → 들어붙다·들어앉다·들어올리다 |
| 근거 부족 · 강조 문형의 호스트 또는 접두 성분과의 구별 필요 | 들다 → 들어먹다·들어붙다 |
| 근거 부족 · 집어치우다의 준말 표기 문제 | 집다 → 집어치다 |
| 근거 부족 · VV 원자 행 외에 해당 어간의 분절 자료 필요 | 잡다 → 잡아달다, 쓸다 → 쓸어치다 |

보류 10쌍은 -고에서 VX 분석이 가능한 기존 일치를 유지한다.
[국립국어원 336429](https://www.korean.go.kr/front/onlineQna/onlineQnaView.do?mn_id=44&qna_seq=336429)의
들어 올리다는 띄어 쓰는 구성이다. 걸어 다니다도 [걷다의 활용](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=29667)과
[용례](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=59676)를 대조했다.
붙인 입력은 사전에 등재된 검색 표면으로 다루며 정서법 권고와 분리한다.
[집어치다 표기](https://world.kbs.co.kr/service/contents_view.htm?board_seq=230022&id=&lang=k&menu_cate=learnkorean)와
원사전 Inflect의 집어치워·집어치웠을 대조했다.
걷어차다는 걷다의 독립 성분 근거가 부족하고, 알아듣다는 [불규칙 후행 활용](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=66569)을
별도로 검토해야 하므로 규칙 활용 자료에서 보류했다.

## 생성과 검증

- `307bd849b`의 수정 전에는 regular_aeo가 전체 어간의 직전 모음을 읽어
  `받아쌌다`를 생성했다. SurfaceOnly의 써는 단독 표면만 추가한다.
  보강 129행 중 ㅡ 보정 8행을 대조했다. 네 쓰다 행을 메모리에서 제거하면
  기준은 써를 잃고 쌌다를 유지한다. 후보는 제거 전후 모두 써·썼다만 찾는다.
  동트다·본뜨다·싹트다·크나크다도 REPORT의 어근 경계로 일반 생성한다.
  VV.csv의 쓰 종결 33행 중 양성 모음 선행은 못쓰·받아쓰·손쓰·악쓰·별짝쓰·않쓰다.
  뒤 두 행과 무릎쓰·뒤어쓰 등은 독립 표준어 회귀로 채택하지 않았다.
  강제 동사 질의는 미등록 어간도 쓰 종결 규칙을 적용하므로 표제어의 표준성까지 보장하지 않는다.
- `87554f352`에서 StructuralPredicateEnding은 AOrEo 연결을 만든 atom의 표제어와
  [검토한 관계](../../data/rules/compound-verbs.rs)를 맞춘다. 기존 auxiliary_splits는
  VX 단독 뒤의 어미나 완성된 VX 복합 행을 받는다. 먹+었다 같은 연쇄와
  들이→들였 같은 축약이 이 검사에서 탈락했다. 연결형으로 이진 탐색 후 해당 전체
  표제어의 일반 활용 분기만 지연 생성하고 끝까지 소비한 경우 VV를 조회한다.
  별도 보조 경로가 완결되면 그대로 사용한다. 이후 범위 병합에서 같은 일치를 한 번만 낸다.
  내부 VV+EC 뒤 VX가 붙은 경우에도 어간과 연결형의 끝을 확인해 후행 성분의 시작점을 유지한다.
  `걷어붙여봤다`에서 붙이다의 UTF-8 범위는 6..18이다.
- [강조 먹다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=77243)는 일부 동사 뒤에 붙는다.
  이 항목의 용례 및 [국립국어원 334593](https://www.korean.go.kr/front/onlineQna/onlineQnaView.do?mn_id=90&pageIndex=1&qna_seq=334593)에서
  확인한 호스트만 허용한다. 들어갔다의 듣다와 걸어갔다의 걸다는 기존
  `ending.auxiliary-gada` 경로다. 뛰어내리다의 내다+리다 분석은 그대로 두고,
  내리다의 독립 활용은 구조 테스트에서 VX 없이 확인했다.
- 한국어기초사전에서 후행 동작과 그 축약을 대조한 항목은
  [뛰어넘다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=15196),
  [끌어당기다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=16270),
  [잡아당기다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=24754),
  [집어던지다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=82156),
  [뛰어내리다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=14452),
  [끌어내리다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=38026),
  [쓸어내리다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=66478),
  [깎아내리다](https://krdict.korean.go.kr/kor/dicSearch/SearchView?ParaWordNo=38426)다.
  [뛰어다니다](https://www.korean.go.kr/front/onlineQna/onlineQnaView.do?mn_id=216&pageIndex=1&qna_seq=328710)의
  연결형 결합도 확인했다. 분절은 자체 검토이며 사전 어원 주석의 전사와 구별한다.

## 품질

수동 계약 282건과 UD Korean-GSD train 18건은 별도 표본이다.
한 질의에 여러 일치가 있으면 범위별로 세며 TN은 반환이 없는 음성 질의 수다.
각 칸은 TP/FP/FN/TN과 정밀도/재현율/F1(%)이다. 모든 행은 raw와
contract-adjusted가 동일하다. 계약 보정 검토 0건, 기존 정답 변경 0건이다.

| 분류 | 기준 raw 및 보정 | 후보 raw 및 보정 |
|---|---|---|
| 전체 | 105/8/41/20 · 92.92/71.92/81.08 | 146/0/0/28 · 100/100/100 |
| 성분 | 20/0/44/2 · 100/31.25/47.62 | 64/0/0/2 · 100/100/100 |
| 독립 | 10/0/0/4 · 100/100/100 | 10/0/0/4 · 100/100/100 |
| 보조·중첩 | 11/0/8/3 · 100/57.89/73.33 | 19/0/0/3 · 100/100/100 |
| 미등록 | 2/0/0/1 · 100/100/100 | 2/0/0/1 · 100/100/100 |
| Fuzzy | 4/1/0/1 · 80/100/88.89 | 4/1/0/1 · 80/100/88.89 |
| GSD 전체·독립·보조·미등록 각각 | 2/0/0/1 · 100/100/100 | 2/0/0/1 · 100/100/100 |
| GSD 성분 | 1/0/1/1 · 100/50/66.67 | 2/0/0/1 · 100/100/100 |
| GSD Fuzzy | 1/0/1/1 · 100/50/66.67 | 1/0/1/1 · 100/50/66.67 |

미등록은 VV 원자 행 기준이며 강추하다·클릭하다는 명사 파생이 가능하다.
GSD s2337의 받아들였다가 복구됐다. s455 호강햇어요는 복구하고 s3829 봣으나는 놓쳤다.
철자 오류는 원문 Fuzzy에만 사용했다. 별도 비교에서 실제 단어 걸다를 편집한
두 오탐이 있었다. 편집 전 표면이 독립 사전 동사인 결과를 유보하는 모의 실험은
8건에서 4/2/1/1 · 66.67/80/72.73에서 4/0/1/3 · 100/80/88.89로 바뀌었다.
같은 표면의 반복 두 건이므로 실제 단어 간 오타가 포함된 독립 자료를 추가한 뒤 정책을 판단한다.
제품의 Fuzzy 정책은 유지한다.

## 자원과 범위

Minimal은 받아썼다·걸었다를 찾고 집어넣었다의 집다와 걷어붙여봤다의 붙이다는
Standard·Full에서 찾았다. full POS만 있고 성분 자원이 필요한 Smart는
MissingSearchResource를 낸다. 전체 VV를 제거한 구조 시험, 미등록 관계,
동형 선행 성분 교체, 강조 문형 호스트 교체와 보정 행 제거를 별도로 검사했다.
외부 문형 파일이 없는 Standard에서도 기본 검색은 동일하다.
Exact는 집어넣었다의 집다를 제외하고 Broad는 집어만 반환한다.
CLI 파일·stdin의 행 수와 JSON 범위, Rust 배치·스트림 UTF-8과 JS의 UTF-16을 대조했다.
`matrix.mjs` 시드 0x1216으로 10개 질의의 수동 활용 조합에서 NFC/NFD,
반복 횟수와 청크 경계를 바꿔 781개 일치를 검사했다. 잠그다·치르다·들르다는
구현 후 평가에만 썼다. 뽑아들다와 몰아넣다는
필수 예문 밖의 교체 대조다. 부록에 이미 노출된 어휘이므로 독립 평가로 간주하지 않는다.
문형·어미 전수, 의미 판별, 장시간 무작위 퍼징과 고급 문맥 모드 전체는 미검증이다.

## 실행 비용

macOS arm64 T6000, Darwin 25.6.0, Rust 1.97.0, Node 26.15.0, wasm-pack 0.15.0.
같은 장비에서 각 조건을 새 프로세스로 한 번 예열하고 순서를 교대로 바꿔 5회씩 측정했다.
[입력 SHA-256과 중앙값/최소/최대](assets/2026-12-16-predicate-cost.tsv)를 함께 기록했다.
첫 출력은 프로세스 시작부터 stdout 첫 데이터 수신까지이며 버퍼링을 포함한다.
전체 시간은 종료까지, RSS는 macOS time -l의 최대 상주 바이트를 MiB로 환산했다.

| CLI 입력 | 첫 출력 ms 전→후 | 전체 ms 전→후 | 변화 | RSS MiB 전→후 |
|---|---|---|---:|---|
| 일반 | 50.05→50.49 | 73.47→74.04 | +0.78% | 65.55→65.73 |
| 합성 밀집 | 49.19→50.33 | 140.53→217.58 | +54.83% | 65.64→65.69 |
| 합성 동일 반환 | 49.23→49.44 | 217.76→218.17 | +0.19% | 65.72→65.95 |
| 장문 미등록 | 48.74→49.06 | 60.68→60.99 | +0.51% | 65.48→65.66 |
| 장문 부분 검증 | 50.25→50.43 | 440.02→440.64 | +0.14% | 66.09→66.20 |
| Fuzzy | 61.06→62.11 | 66.33→67.09 | +1.15% | 67.94→68.33 |
| 115,225,000바이트 | 49.24→49.34 | 450.85→453.22 | +0.53% | 65.56→65.81 |

밀집은 2,000행에서 일치가 2,000→8,000건으로 늘어 검증·출력 시간이 증가했다.
나머지는 전후 JSON 해시가 동일하다. 집어 뒤 힣 1,000개는 양쪽 모두 partial과
종료 코드 2를 확인했다. 기존 분석 한도를 유지했다.
Standard의 논리적 사전 입력은 양쪽 모두 41,739,657바이트
(4,374,674 + 43,550 + 37,321,433)다. OS 캐시 아래의 물리 I/O는 측정하지 않았다.
기본 WASM은 4,068,690→4,081,401바이트, 성분 사전은 동일하다.

| Node WASM 1,640회 | 초기화 ms | 건/s | p95 ms | RSS MiB |
|---|---|---|---|---|
| 기준 | 172.837/172.595/175.488 | 4572.751/4547.389/4588.523 | 0.463/0.456/0.480 | 293.938/293.766/296.953 |
| 후보 | 173.644/170.095/175.080 | 4501.358/4491.085/4568.597 | 0.466/0.457/0.471 | 294.203/292.031/294.344 |

중앙값/최소/최대 순이며 초기화에 첫 검색을 포함한다. 매번 질의를 준비하고
상세 결과를 받는 조건에서 처리량은 1.56% 줄었다. 기준 WASM은 로컬 패키지
`6ac42131e`로, 기준선과 kfind·morph·query·matcher·wasm 및 data의 차이는 0건이다.

## 재현

각 revision에서 `cargo build --release --locked --bin kfind`로 빌드한다.
기준 바이너리를 target/predicate-before에 보존한다. 각 버전의 JS 패키지 디렉터리는
`scripts/build-wasm-profiles.sh core <패키지 디렉터리>`로 생성한 모듈과
packages/kfind의 Node 래퍼·assets를 사용한다. 기준은 packages/kfind,
후보는 target/predicate-js다. data/generated의 SHA-256 4개를 대조하고
target/pred-data에 full POS를 lexicon.bin, 나머지는 assets 파일명으로 둔다.
MeCab 원본은 scripts/lib/full-pos-source.sh의 고정 SHA-256을 검증했다.
GSD train SHA-256은 `0bd96ceae934d1089ece599b8904b43b0074df75e41a8e07e4b72264337b39f8`이다.

```sh
d=tools/morph-compare/predicates
b=target/predicate-before
c=target/release/kfind
r=target/pred-data
g=target/corpora/ko_gsd-ud-train.conllu
node "$d/replay.mjs" "$b" "$c" "$r"
node "$d/wasm-replay.mjs" packages/kfind target/predicate-js
node "$d/contracts.mjs" "$b" "$r" "$g"  # 기준선은 수정 대상 불일치로 실패한다.
node "$d/contracts.mjs" "$c" "$r" "$g"
node "$d/recovery.mjs" "$c" "$r"
node "$d/matrix.mjs" target/predicate-js "$c" "$r" packages/kfind
node "$d/measure.mjs" "$b" "$c" "$r"
node "$d/throughput.mjs" packages/kfind target/predicate-js
cargo test --workspace --locked
cargo test --locked -p kfind-morph -p kfind-matcher -p kfind-query -p kfind --all-features
cargo clippy --workspace --all-targets --locked -- -D warnings
```

로컬 workspace 검사 후 강조 문형을 추가하고 관련 네 패키지 전체 기능과
추가 회귀, Clippy를 통과했다. 원격 CI와 병합 SHA는 해당 PR 기록에서 확인할 수 있다.
