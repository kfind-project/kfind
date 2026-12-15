# 통합 검색과 오류 복구 검증

macOS 26.6.2 arm64, M1 Max, Rust 1.97.0, Python 3.13, Node.js 26.15.0에서
검증했다. 통합 후보의 제품 코드는 `05c46133f`와 같다.
[프로필 측정](2026-12-15-profiles.md)의 네 파일을 target/p12-data에 둔다.
성분 SHA-256은 `22da7fe51932b6173df3eb6392e100d81168fe60c20dda741ff58c99f681b3e1`이다.

## 원래 정답과 계약 판정

TP/FP/FN/TN · P/R/F1(%) 순서다. 자연 원문 및 KSL의 추가 계약 판정은 0건이다.
KSL은 양성 목표 범위 적중과 음성 문서 반환을 기준으로 센다. 어려운 음성은 45개 중
원래 contract_expected가 참인 5건을 보정한다. 고정 사례의 새 독립 검수는 0건이다.

| 측정 | raw | contract-adjusted |
|---|---|---|
| 자연 문서 Smart | 6794/0/254/5010 · 100.000/96.396/98.165 | 6794/0/254/5010 · 100.000/96.396/98.165 |
| 자연 문서 Fuzzy·Recall | 7044/0/4/5010 · 100.000/99.943/99.972 | 7044/0/4/5010 · 100.000/99.943/99.972 |
| 자연 범위 Smart | 7134/6/260/5010 · 99.916/96.484/98.170 | 7134/6/260/5010 · 99.916/96.484/98.170 |
| 자연 범위 Fuzzy·Recall | 7384/7/10/5010 · 99.905/99.865/99.885 | 7384/7/10/5010 · 99.905/99.865/99.885 |
| KSL 원문 Smart | 2/0/200/202 · 100.000/0.990/1.961 | 2/0/200/202 · 100.000/0.990/1.961 |
| KSL 원문 Fuzzy | 117/0/85/202 · 100.000/57.921/73.354 | 117/0/85/202 · 100.000/57.921/73.354 |
| KSL 원문 Recall | 120/0/82/202 · 100.000/59.406/74.534 | 120/0/82/202 · 100.000/59.406/74.534 |
| KSL 교정 Smart | 195/0/7/202 · 100.000/96.535/98.237 | 195/0/7/202 · 100.000/96.535/98.237 |
| KSL 교정 Fuzzy·Recall | 196/0/6/202 · 100.000/97.030/98.492 | 196/0/6/202 · 100.000/97.030/98.492 |
| 어려운 음성 세 모드 | 0/12/0/33 · 0.000/해당 없음/0.000 | 5/7/0/33 · 41.667/100.000/58.824 |

자연 원문에서 전체 범위 성공은 Smart 11798/12058, Fuzzy·Recall 12047/12058이다.
[영화평 오류 1,000건](2026-12-14-integrated-recovery.md) 중 Fuzzy와 Recall이
편집으로 검출한 입력은 각각 250건이다. [자연 원문](2026-12-14-natural.md)의
일보, 학교, v:가다, 최고, n:최고와 파생 사용의 지적 범위에서는 오탐이 재현되지 않았다.
기존 원문 경쟁 판정과 인접 어절 제약이 적용됐다. 참조 수집 변경 전후에 저장한
Smart, Fuzzy, Recall의 36,174개 관측은 바이트 단위로 일치했다.
기존 12,058쌍은 독립 검수 대기 상태다.

[학습자 평가의 재현 절차](2026-12-13-fuzzy-recall.md#재현)로 KSL 원문과 교정문을
각각 target/intbase/ksl-original.jsonl과 target/intbase/ksl-corrected.jsonl에 준비한다.
원문의 SHA-256은 `3b43d8292f0a72f4480e039ca87946cb24ceefd8a5e9c0bd173436fff3c5ab37`이다.
양성은 spans에 gold_byte_start와 gold_byte_end가 함께 일치해야 한다.
음성은 spans가 비어야 한다. 문서 적중과 표적 범위 적중은 다를 수 있다.

```sh
cargo build --release --locked --manifest-path tools/morph-compare/runner/Cargo.toml --bin morph-benchmark-runner --bin natural-search
export KFIND_FULL_POS_LEXICON="$PWD/target/p12-data/lexicon.bin"
export KFIND_COMPONENT_RESOURCE="$PWD/target/p12-data/morphology-component-compact.kfc"
export KFIND_ENRICHED_PREDICATES="$PWD/target/p12-data/predicates.enriched.tsv"
python3.13 tools/morph-compare/natural/recovery_boundaries.py
scripts/benchmark-run.sh run --name natural-final -- python3.13 tools/morph-compare/natural/observe.py smart fuzzy recall
scripts/benchmark-run.sh run --name p21-check -- zsh -ec 'for file in target/intbase/ksl-{original,corrected}.jsonl tools/morph-compare/hard-negatives.jsonl; do for m in off exploratory high-recall; do tools/morph-compare/runner/target/release/morph-benchmark-runner robustness full-pos $m $file target/p21-${file:t:r}-$m.json; done; done'
```

## 설치와 첫 검색

[프로필](2026-12-15-profiles.md)을 선택한 npm tarball은 15,066,570바이트이고
설치 디렉터리는 46,720 KiB다. 엔진 생성은 모듈 import 이후부터 잰다.
새 프로세스에서 같은 엔진으로 두 번 검색하고 리소스 적재를 포함한 첫 호출과
재사용 호출을 나눴다. 예열 한 번 뒤 순서를 교대해 5회 실측했다.
표는 중앙값과 최소–최대다. 네 설정 모두 두 번씩 두 건을 반환했다.
Standard와 Full의 첫 검색은 기본 설정보다 각각 65.7%, 64.3% 길었다.
명시한 프로필의 SHA-256 검사 비용을 포함한다. 일반 Smart에서는 Full의
문형 자료를 읽지 않는다. Minimal은 추가 사전 없이 이 용언을 검색하지만
성분이 필요한 ‘사람’은 부재 진단을 반환한다.

| 프로필 | 생성 ms | 걷다 첫 검색 ms | 재사용 ms | 최대 RSS B |
|---|---:|---:|---:|---:|
| 기본 | 20.07 (19.65–20.17) | 219.81 (218.81–222.43) | 0.69 (0.68–0.73) | 208879616 (207650816–209321984) |
| Minimal | 20.55 (19.74–27.49) | 22.16 (21.87–35.19) | 0.37 (0.35–0.92) | 111067136 (110215168–111493120) |
| Standard | 20.32 (20.17–50.26) | 364.24 (356.64–815.64) | 0.71 (0.69–1.72) | 208699392 (208519168–210386944) |
| Full | 20.44 (20.20–20.53) | 361.19 (356.97–369.58) | 0.71 (0.68–0.72) | 208879616 (203964416–209256448) |

후보 tarball을 설치한 별도 소비자 프로젝트 target/p13에 다음 load.mjs를 둔다.

```js
import { createKfind } from "@kfind/kfind";
import assert from "node:assert/strict";

const mode = process.argv[2];
const resourceProfile = mode === "auto" ? undefined : mode;
const creation = performance.now();
const engine = await createKfind({ resourceProfile });
const init = performance.now() - creation;
try {
  const timings = [];
  for (let i = 0; i < 2; i++) {
    const start = performance.now();
    const result = await engine.search("길을 걸었다. 매일 걷고 있다.", "걷다");
    timings.push(performance.now() - start);
    assert.equal(result.matches.length, 2);
  }
  const rss = process.resourceUsage().maxRSS * 1024;
  console.log(JSON.stringify([mode, init, ...timings, rss, engine.resourceStatus().installed]));
} finally {
  engine.free();
}
```

```sh
scripts/benchmark-run.sh run --name npm-profile -- zsh -ec '
for i in {0..5}; do
  modes=(minimal standard full auto)
  ((i%2)) && modes=(auto full standard minimal)
  for m in $modes; do node target/p13/load.mjs $m; done
done'
```

## 브라우저와 후보 정책

[모듈 Worker](2026-12-15-module-worker.md)와 같은 소비자에서 HTTP 격리 여부를 바꿨다.
Chromium, Firefox, WebKit 모두 일반 전송을 강제해 풀 포화, 대기 취소, 소비자 예외,
실행 중 해제, Worker 생성 거절을 확인했다. ‘🙂길을 걸었다. 매일 걷고 있다.’에서
‘걷다’의 UTF-16 범위는 동기 검색과 같이 [5,8), [13,15)였다.
1건 단위의 느린 소비자에서 미소비 묶음은 최대 86바이트였다.
최초 요청, 취소 후 교체와 풀 밖의 독립 호출에서 Worker가 각각 1개씩 생겼다.

풀을 만든 직후부터 첫 콜백까지를 측정했다. 메인 스레드에서는 1 MiB와
1,024개 일치를 처리하는 동안 4ms 간격 타이머의 실제 호출 사이 최댓값을
관찰했다. 각 환경의 단일 관측으로 타이머의 스케줄링 변동을 포함한다.

| 브라우저 | 일반 첫 콜백 ms | 격리 첫 콜백 ms | 일반 최대 간격 ms | 격리 최대 간격 ms |
|---|---:|---:|---:|---:|
| Chromium | 27.10 | 23.53 | 5.00 | 5.78 |
| Firefox | 55.00 | 47.24 | 5.00 | 4.14 |
| WebKit | 38.00 | 33.86 | 25.00 | 8.12 |

[DB 검증](2026-12-15-db-policy.md)과 별도로 PostgreSQL 17, MySQL 8.4, MongoDB 8에
‘가’, ‘가🙂’, ‘x’를 넣었다. Literal ‘가’의 후보는 각각 두 건이다.
‘가’를 먼저 받은 순서에서 3바이트 예산으로 한 건을 검증하고 두 번째 행에서 멈췄다.
모의 커서에서는 세 어댑터의 동기·비동기 경로로 NULL, 빈 값, 다중 필드,
탈락 후보, 재개 합집합, 시간 만료와 커서 오류를 확인했다.
두 SQL 어댑터에서 기존 바인딩 65,535개로 전체 후보를 유도하면
`allowFullScan: false`에서 드라이버 호출 수는 0이다.

## 과제의 수정 검증

[고정 명령 재생](2026-12-15-operations.md)의 각 조건에서 문서 7개와 일괄 변경 6개를
새 사본에 적용했다. 수행자는 검색 결과 행에서 과제 설명에 지정된 문자열만 치환했다.
일괄 변경은 각 용어의 모든 출현을 영문으로 바꾸고 나머지 바이트는 보존하는 조건이다.
치환 전 9개 파일의 원본을 대조하고, 적용 후 대상 파일의 지정 치환 결과 및 나머지
파일과 대조했다. 양쪽 모두 13개에서 치환했고 전체 바이트 검사를 통과한 과제는
D4–D6 세 개다. D1–D3·D7·M1–M6에서는 패치 도구가 마지막 개행이 없는
README.md 또는 limit-range.md에 LF 하나를 추가했다. 모델 독립 수행은 0건이다.

문서 수정의 성공은 검색 성공과 별도로 센다. A와 B 모두 엄격한 수정 성공률은
3/13이다. 두 조건에 같은 도구와 치환을 사용해 검색 도구별 편집 능력의 차이를
추정할 수 없다. 단일 과제의 재현에는 `--prepare-trial`로 각 사본을 만들고
아래 대상과 치환 문자열로 바이트 단위 기대 결과를 만든다.

| 과제 | 대상 | 치환 |
|---|---|---|
| D1 | 설치해주세요 | 설치해 주세요 |
| D2 | 재시작해주세요 | 재시작해 주세요 |
| D3 | 실행하지 마세요 | 실행하지 마십시오 |
| D4 | `운영체제를`과 `필요로` 사이 공백 두 칸 | 공백 한 칸 |
| D5 | 확인해보자 | 확인한다 |
| D6 | `## 업그레이드` | `## CRI 업그레이드` |
| D7 | `## 리소스 제약 예시` | `## 리소스 제약 예제` |
| M1–M6 | 런타임, 컨테이너, 쿠버네티스, 파드, 클러스터, 노드 | runtime, container, Kubernetes, Pod, cluster, node 순서 |
