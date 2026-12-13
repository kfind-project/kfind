# Compact 성분 자료의 접근 범위와 Pages 전송량

현재 사이트의 성분 자료를 Brotli 품질 6으로 미리 압축하면 첫 요청 본문이
37,321,433 B에서 12,302,905 B로 67.0% 줄어든다. 원본 요청과 압축 요청 모두
R2에서 객체 하나를 읽는다. 배포 시 압축본을 한 번 더 올리며 두 객체의 합은
49,624,338 B다. 브라우저에서 압축을 푼 뒤에는 같은 검증과 캐시 경로를 사용한다.

## 접근 범위

`79666902c6958fdd0d9d9a69c4ba310b8c4d5dc9`의 v5 자료를 사용했다.
헤더 212 B, DoubleArray 인덱스 14,364,672 B, 분석 자료 22,938,364 B,
문자열 18,185 B다. 표면형 그룹 773,356개, 분석 812,036개, 세부 성분
583,138개가 있다. 분석 531,037개는 세부 성분이 비어 있다.

다음 네 줄을 LF로 이어 마지막 줄바꿈 없이
`kfind --data-dir "$resources" --raw --json --no-pager [옵션] -- "$query" -`에 넣었다.
release 빌드의 `kfind-data/src/component/mod.rs`에서 접두어 탐색 진입 횟수와
반환 그룹 번호, 품사 조회와 성분 반복자를 요청한 분석 번호를 추적했다.
그룹의 품사 목록 조회에는 해당 그룹의 분석 범위를 포함하고 참조만 반환하면
실제로 조회한 분석만 포함했다. 그룹·분석·세부 열은 질의별 중복을 제거했다.
세부는 비어 있지 않은 성분 목록을 요청한 분석 수다. 초기 검증을 제외한
논리적 접근이며 실제 디스크 읽기나 CPU 캐시 접근을 세지 않았다.

```text
학생이 학교에서 도서관까지 걸어갔다. 나는 어제 공원을 걸었다.
사과를 먹고 싶다고 말했다. 도서관에서 책을 읽었어요. 대학교 교수님이 오셨습니다.
한글 검색과 검색기를 개발한다. 날씨가 좋지만 걸엇다. 학교에 가지 않을 때에는 책을 읽는다.
오늘도 걷는 사람이 많아 길을 걷다가 넘어졌다. 사과를 먹었다.
```

| 질의·옵션 | 접두어 탐색 | 그룹 | 분석 | 세부 | 64 KiB 블록 | 분할 시 추정 본문 B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 학교 Literal·Exact·Broad 각각 | 0 | 0 | 0 | 0 | 0 | 0 |
| 의자 Smart | 0 | 0 | 0 | 0 | 0 | 0 |
| 학교 Smart | 42 | 24 | 220 | 2 | 31 | 9,059,121 |
| v:걷다 Smart | 49 | 21 | 200 | 0 | 21 | 8,948,251 |
| v:걷다 Precise | 177 | 50 | 423 | 0 | 47 | 9,269,471 |
| v:걷다 Fuzzy | 64 | 22 | 202 | 0 | 21 | 8,948,251 |
| n:사과 v:먹다 | 47 | 9 | 87 | 0 | 15 | 8,876,318 |
| n:검색 Derived | 41 | 16 | 97 | 0 | 16 | 8,878,881 |
| j:에서 | 2 | 5 | 27 | 0 | 5 | 8,751,967 |
| adj:좋다 | 19 | 9 | 87 | 0 | 11 | 8,826,741 |
| 책 Fuzzy·Precise | 60 | 28 | 244 | 0 | 32 | 9,098,739 |

[원시 계수](assets/2026-12-13-component-access.jsonl)의 tags는 첫 품사 기호별
분석 수다. 조회가 있는 질의는 전체 분석의 0.0033~0.0521%에 닿았다.
동사 Precise에서 V는 110/423(26.0%), N은 102/423(24.1%), E는 69/423(16.3%)이고
조사 질의에서도 J는 6/27(22.2%)이다. 경계 판정에서 경쟁 분석이 필요해 질의
품사만으로 적재 범위를 정하기 어렵다. Smart의 의자는 원문에서 후보를 찾지
못해 조회가 없지만 질의 계획 시점에는 자료를 준비한다.

헤더·인덱스와 문자열을 따로 압축한 합은 8,680,705 B다. 나머지 구간을 64 KiB씩
독립 압축해 그룹 오프셋 쌍, 분석과 요청한 성분의 12 B 레코드가 걸친 블록을
합산했다. 전체 351개 중 13개 질의의 합집합은 72개다. 모든 블록을 더하면
11,225,505 B다. 블록당 한 번씩 받으면 공통 부분 외에 질의당 5~47회가 필요하다.
추정치에는 블록 디렉터리, 검증 정보, HTTP 헤더와 요청 지연이 빠져 있다.
현행 섹션 해시와 오프셋·참조 검사에는 전체 자료가 필요하다. 분할 시 블록
경계의 무결성 검증과 동기식 WASM 검색 중 미적재 블록 처리가 필요하므로
한 번에 전송하는 압축본을 선택했다.

## 검증 비용과 재사용

Native는 파일 크기에 맞춰 읽은 버퍼를 소유하고 WASM은 JS 바이트를 선형
메모리에 복사한다. 양쪽 모두 검증된 자료에서 레코드를 직접 읽는다.
[플레이그라운드 Worker 측정](2026-12-12-playground-precision-worker.md)과 같이
브라우저는 검증된 자료를 SHA-256으로 구분해 Cache Storage에 저장하고,
Node는 엔진에 설치한 리소스의 Promise를 재사용한다. 아래 반복 검색은 동일한
WASM 인스턴스에서 실행했다.

오프셋을 연속된 4 B 묶음으로 읽고 빈 성분의 시작 위치 검증 후 빈 구간 순회를
생략하는 실험은 채택하지 않았다. 파일을 메모리에 읽은 후 Native는
`decode_component_resource`, Node는 `loadComponentResource`만 측정했다.
새 프로세스에서 각각 1회 예열 후 10회 교차 실행했다.
[측정 원본](assets/2026-12-13-component-decode.jsonl)의 index 0은 기준선,
1은 실험이며 RSS는 `/usr/bin/time -lp` 기준 프로세스 최대값의 중앙값이다.

| 환경 | 기준 ms 중앙값 [최소, 최대] | 실험 ms 중앙값 [최소, 최대] | 최대 RSS 중앙값 B 기준 → 실험 |
| --- | --- | --- | --- |
| Native | 11.280 [11.103, 11.480] | 11.286 [11.152, 11.591] | 39,411,712 → 39,403,520 |
| Node WASM | 149.688 [143.909, 204.371] | 157.185 [144.739, 247.502] | 215,883,776 → 217,079,808 |

다른 빌드가 동시에 진행되어 특히 WASM 측정 편차가 크다. Native의 개선은
관측되지 않았고 WASM 중앙값은 5.0% 늘었다. 압축 전송 실험은 기준 WASM을 사용한다.

## 전송 검증

배포 전 `https://kfind.pages.dev/api/component-resource?resource=<원본 SHA-256>`에
`Accept-Encoding: gzip, deflate, br, zstd`를 보내면 Content-Encoding 없이
37,321,433 B가 전송됐다. ICN에서 1회 98.83초였으며 gzip만 보낸 요청도
37,321,433 B로 41.85초였다. 이 두 관측은 응답 크기 확인용이다.

[Cloudflare의 원래 요청 헤더](https://developers.cloudflare.com/fundamentals/reference/http-headers/)에서
br을 허용한 경우 [압축 응답을 그대로 전송](https://developers.cloudflare.com/workers/runtime-apis/response/)한다.
로컬 Pages와 R2에서 위 복합 헤더와 `BR;q=0.9`에는 br, `identity`,
`br;q=0`, 헤더 생략에는 원본을 받았다. 다섯 응답 모두 200,
`Vary: Accept-Encoding`이었고 표현별 ETag가 달랐다. 압축 해제 후 SHA-256이 일치했다.

[루프백 원자료](assets/2026-12-13-component-transfer.jsonl)는 매번 새 Node 프로세스에서
양쪽을 1회씩 예열하고 순서를 바꿔 가며 5회씩 측정한 값이다. 수신은 fetch부터
압축 해제를 마친 arrayBuffer까지, 적재는 WASM에 전달해 검증할 때까지다.
첫 검색과 반복 검색은 각각 명사 2개, 동사 Smart·Precise·Fuzzy, 명사와 동사의
연속 질의 등 6개 상세 검색의 합이다. 모든 결과에 일치가 있고 검증을 마쳤으며
전체 반환 JSON의 SHA-256은
`ad3c4d42c6c09282a719272b21dc33115fce5e836c928895422036204d9aa0e2`로 같다.

| 항목 | 원본 중앙값 [최소, 최대] | 압축본 중앙값 [최소, 최대] | 증감 |
| --- | ---: | ---: | ---: |
| 수신 ms | 75.19 [72.33, 78.26] | 178.95 [172.22, 182.81] | +138.0% |
| 적재 ms | 143.26 [140.73, 145.78] | 142.84 [140.09, 146.99] | −0.3% |
| 첫 검색 ms | 41.27 [40.93, 41.54] | 41.30 [40.68, 42.31] | +0.1% |
| 반복 검색 ms | 2.90 [2.77, 3.22] | 2.74 [2.58, 2.92] | −5.5% |
| Node 최대 RSS KiB | 274,496 [264,992, 282,288] | 279,392 [274,096, 282,192] | +1.8% |

루프백에서 압축본의 수신 비용은 약 104 ms, 최대 RSS 중앙값은 4,896 KiB 늘었다.
이번 선택의 근거는 첫 전송에서 줄어드는 25,018,528 B다. 원격 브라우저의 지연과
최대 메모리는 이 측정으로 판단할 수 없다.

## 재현

Apple M1 Max, macOS 26.6.2 arm64, Rust 1.97.0, wasm-pack 0.15.0, Node 26.15.0,
Wrangler 4.127.1에서 실행했다. `target/base`는 위 기준 커밋을 푼 경로다.
후보 `3ef903368ed62d50295359dcd334d7c60a6d4c8f`의 로컬 Pages Function에서 원본과 압축본을 번갈아 요청했다.
원본 요청은 변경 전 전송 형식과 같은 응답을 받는다.

| 대상 | 식별자 |
| --- | --- |
| 성분 자료 SHA-256 | `fb094e7244de83f88f76c1fa9e58491866048bb9d91c1ec6e1663c5c1e5bf1e4` |
| 압축본 SHA-256 | `279d6e62fc756eaacde493649d4f571399e2af24fb76977097d90a417228746a` |
| 기준 Core WASM SHA-256 | `707d173956d9a391b092ce9b4cc4a54daf6f4e81cc1752e1a3b1e408a4b9f85b` |

```bash
(cd target/base && scripts/build-npm-package.sh)
scripts/build-component-resource.sh target/component-resource
node site/scripts/compress-component-resource.mjs target/component-resource/morphology-component-compact.kfc
state=$PWD/target/evaluation/r2
cd site
for ext in '' '.br'; do
  enc=()
  if [[ "$ext" == ".br" ]]; then enc=(--content-encoding br); fi
  pnpm exec wrangler r2 object put "kfind-assets/morphology-component-compact.kfc$ext" \
    --file "../target/component-resource/morphology-component-compact.kfc$ext" \
    --content-type application/octet-stream --cache-control "public, max-age=3600" \
    --local --persist-to "$state" "${enc[@]}" || exit 1
done
pnpm exec wrangler pages dev public --persist-to "$state" --port 8791 \
  --inspector-port 9336 --show-interactive-dev-session=false
```

다른 터미널에서 저장소 루트를 기준으로 실행한다.

```bash
scripts/benchmark-run.sh run --name compact-http -- node docs/benchmarks/assets/component-transfer.mjs \
  http://127.0.0.1:8791 target/base/packages/kfind
```

## 운영 Pages와 독립 Chrome

[`75dfc2e25`의 Pages 배포](https://github.com/kfind-project/kfind/actions/runs/49092714400)
직후 [운영 플레이그라운드](https://kfind.pages.dev/playground)를 Playwright CLI 0.1.26,
headless Google Chrome 158.0.8127.108에서 열었다. 기본 `v:걷다` 검색이 성분
자료를 자동으로 요청했다. ICN 응답은 HTTP 200, `Content-Encoding: br`,
`Vary: Accept-Encoding`이었다. Chrome Resource Timing의 전송 본문은
12,302,905 B, transferSize는 12,303,205 B, 압축 해제 본문은 37,321,433 B였다.
빈 캐시에서 완료된 세 요청은 각각 22.55초, 25.92초, 34.41초가 걸렸다.
네트워크 상태가 달라 배포 전후 지연 개선율은 산출하지 않았다.

[운영 검증 실행기](assets/component-pages.mjs)는 세 시나리오를 별도 브라우저
컨텍스트에서 실행한다. 반환 범위는 화면의 Raw JSON에 표시된 UTF-16 단위다.

- Cache Storage의 원본 SHA-256이 요청 revision과 일치했다. `n:요리` →
  Literal → `n:요리`에서 3건 → 2건 → 3건이 나왔다. 스위치를 다시 켜고
  페이지를 새로 열 때 모두 저장소에서 복원했고, 처음과 같은 2..5, 19..21,
  35..37 및 atom 범위를 반환했다. Syntax Worker 검색까지 성분 요청은 총 1회였다.
- Syntax Worker의 스크립트 요청을 잠시 보류하고 질의를 `n:도구`로 교체했다.
  요청을 재개한 뒤 22..25 한 건이 표시됐다. `(`의 컴파일 오류는 0..1 바이트를
  가리켰고 `n:요리`로 고치면 전체 결과가 복구됐다.
- 별도 컨텍스트 안에서 성분 요청에 HTTP 503을 주고 재시도에는 잘못된 본문을
  주었다. 화면에 각각 503과 손상된 헤더 진단이 표시됐다. 스위치는 꺼진 채
  유지됐고 캐시는 비어 있었다. 실제 요청 중 페이지를 벗어나면 Chrome에서
  `net::ERR_ABORTED`가 발생했고 캐시 항목이 생기지 않았다.

Chrome과 Playwright CLI가 설치된 환경에서 저장소 루트로부터 실행한다.

```bash
(
  set -eu
  script="$PWD/docs/benchmarks/assets/component-pages.mjs"
  work=$(mktemp -d)
  cd "$work"
  session="component-$$"
  component_browser() {
    npx --offline --package @playwright/cli playwright-cli -s="$session" "$@"
  }
  trap 'set +e; component_browser close; component_browser delete-data; rm -rf "$work"' EXIT
  component_browser open about:blank --browser chrome
  component_browser --raw run-code --filename "$script"
)
```
