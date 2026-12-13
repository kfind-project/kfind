# 대용량 Markdown과 코드 주석의 검색 비용

## 실행 범위

[주석 및 구간 선별 측정](2026-12-13-structured-screening.md#실행-조건)의
기준 `79666902c6958fdd0d9d9a69c4ba310b8c4d5dc9`와 후보
`ddbf3c50913e59f4748339dbfec230f474fab870`을 같은 Native·Core WASM 실행 파일,
리소스와 장비에서 대조했다. 측정한 후보 트리와 커밋의 차이는 사양과 측정 자료다.
JS 100 MiB와 1 GiB에는 [코드 경계 수정](2026-12-13-structured-comments.md#native-비용)을
포함한 `738f794d13c3d78c79071dc3a542ce3d2475bcdd`의 실행 파일을 썼다.

## Native Wikimedia 1 GiB

[원문](2026-12-11-auto-wikimedia-boundaries.md)은 1,073,740,912바이트이며
SHA-256은 `a59dbeb8d4e53fa079ed23c6ef48fa1f88a6d72634b8dbd710068edf2cc91878`이다.
Full POS `걷다`의 단일 스레드 count를 매번 새 프로세스에서 예열 1회 후
5회 교대 측정했다. 아래는 중앙값이다. 동시에 진행된 빌드의 영향을 구분하기 위해
사용자·시스템 CPU 시간의 합도 기록했다.
[Native 표본과 해시](assets/2026-12-13-structured-large-native.jsonl)

| 범위 |          경과 시간 ms |    변화 |        CPU 초 |  최대 RSS MiB |
| ---- | --------------------: | ------: | ------------: | ------------: |
| Raw  |   2,436.82 → 2,408.76 |  −1.15% |   2.41 → 2.40 | 65.42 → 65.14 |
| Auto | 15,563.68 → 12,623.16 | −18.89% | 14.99 → 12.58 | 96.33 → 95.88 |
| Text | 15,327.70 → 12,032.80 | −21.50% |  11.74 → 9.87 | 96.48 → 94.50 |

경과 시간 기준 Auto/Raw는 6.39 → 5.24배, Text/Raw는 6.29 → 5.00배다.
Raw와 Auto는 5,991줄, 6,603개 core를 반환했다. Text는 5,861줄, 6,446개 core를
반환했다. 세 조건에서 경로를 제외한 전체 JSON 해시와 종료 상태가 각각 같았고 진단은 없었다.

| 별도 JSON 1회 |      최초 출력 ms |  전체 시간 초 |
| ------------- | ----------------: | ------------: |
| Raw           |       51.6 → 52.6 |   3.01 → 3.04 |
| Auto          | 4,545.5 → 3,029.6 | 20.72 → 35.36 |
| Text          | 3,958.1 → 2,300.0 | 15.45 → 10.13 |

Auto의 첫 출력이 빨라진 반면 전체 JSON 출력은 14.63초 더 걸렸다.
같은 실행의 프로세스 CPU 시간은 16.57 → 15.23초였다.
count의 개선율을 상세 결과 출력에 적용할 수 없다.
원문과 상세 해시는 [앞선 1 GiB 측정](2026-12-11-structured-throughput.md)과도 일치했다.

## 메모리 내 WASM과 Wikimedia

Wikimedia 100 MiB의 Full POS `걷다` 컴파일 결과를 재사용했다.
각 조건에서 예열 1회 후 5회 교대하고 반환과 진행 상태를 포함한 상세 해시를 대조했다.
[WASM 표본과 해시](assets/2026-12-13-structured-large-wasm.jsonl)

| 범위 |           중앙값 ms | 일치 | 표현 처리 제한 |
| ---- | ------------------: | ---: | -------------- |
| Raw  |     610.89 → 615.17 |  645 | 없음           |
| Auto | 2,309.23 → 2,219.38 |  645 | 있음           |
| Text | 2,030.63 → 1,965.22 |  635 | 있음           |

세 조건의 상세 해시가 각각 두 빌드에서 일치했다. 메모리 내 WASM의 Auto와 Text는
형태 검증이 끝나도 `presentationLimited`가 참이었다. 같은 원문의 Native 파일 검색은
표현 처리 제한 없이 끝났다. 1 GiB 원문은 UTF-16 코드 단위가 638,606,411개로
Node 26.15.0의 `MAX_STRING_LENGTH` 536,870,888개를 넘는다.
전체 원문을 한 문자열로 받는 WASM 호출은 이 입력을 표현할 수 없다.

## 단계별 작업량

[주석 앵커 선별](2026-12-13-comment-anchors.md)까지 반영한
`45c6c652e107b4ae0a8c34a58892be9fed2af1c9`의 별도 계측 빌드를 사용했다.
계측 빌드와 제품 빌드의 처리 시간을 섞지 않기 위해 호출 수와 요청 바이트를 기록했다.
기존 `structured-profile` 카운터에 다음 지점을 추가했다.

| 계측 지점                                           | 횟수와 바이트                                             |
| --------------------------------------------------- | --------------------------------------------------------- |
| `ProjectionAnchors::could_match`                    | 선별 요청과 구간 길이                                     |
| `raw_windows::merge_source`의 `merge_analysis` 직전 | 표시와 Raw에서 시작·끝이 같은 일치와 길이                 |
| `contextual_verifier`가 반환하는 클로저 진입        | `Matches`와 상세 증거의 검증 요청과 대상 토큰 길이를 분리 |

WASM에서는 `structured_profile`의 카운터 배열을 읽고 0으로 초기화하는 함수를
계측용으로 내보냈다. Native에서는 CLI가 출력한 카운터를 사용했다.
Native SHA-256은 `e21ceed9f71e8b1cea254bc69a3aa0490f4d86e8830a3f779f7d37f1abefa5e6`,
WASM은 `c76f0b966eeffff6107e08e78d1520a09ee580fabd85796bbe1a5d755d740093`이다.

Wikimedia 100 MiB `걷다`를 Native 단일 스레드 count와 WASM 상세 검색에서
각 1회 실행했다. 아래는 기본 Smart의 작업량이다. 앵커 탐색은 각 검색기가
실제로 진행한 거리의 합인 `AnchorFrontier`를 사용했다. 선별 요청 바이트는
구간과 문단이 겹치므로 서로 다른 원문 바이트 수보다 클 수 있다.

| 단계                            | Native Auto | Native Text |   WASM Auto |   WASM Text |
| ------------------------------- | ----------: | ----------: | ----------: | ----------: |
| 선별 요청 바이트                | 173,519,754 | 173,223,046 | 157,369,170 | 170,616,359 |
| 앵커 탐색 바이트                | 141,032,194 |  22,183,489 | 139,962,849 |  21,734,577 |
| 주석 렉서 바이트                | 105,328,168 |           0 | 104,855,071 |           0 |
| 경계 파서 바이트                |  30,712,849 |  28,703,105 |  90,739,803 |  98,415,885 |
| 표시용 파서 바이트              |  88,842,284 |  88,755,893 |  78,830,814 |  85,656,806 |
| 투영 원문 바이트                |  21,688,567 |  21,789,675 |  19,681,883 |  21,338,109 |
| 원문 좌표 매핑 횟수             |     347,307 |     353,737 |     315,897 |     334,617 |
| 형태 검증 횟수                  |       5,105 |       2,527 |       4,992 |       2,527 |
| Auto 병합 호출                  |       1,682 |           0 |           1 |           0 |
| 같은 좌표의 중복 일치 병합 횟수 |         635 |           0 |         595 |           0 |
| 원문 재생 바이트                |  88,141,586 |  88,141,586 |           0 |           0 |

Native Raw의 앵커 탐색은 119,895,138바이트, 형태 검증은 2,608회였다.
WASM Raw는 각각 198,486,878바이트와 2,578회였다.
Auto는 Raw와 표시 텍스트를 각각 탐색한 뒤 원문 좌표로 병합한다.
표시 변환을 거친 후보는 원문에서 직접 확인한 후보와 문맥이 다를 수 있다.
기존 원문 판정을 재사용하려면 경계와 주변 문맥의 동등성도 확인해야 한다.
Native에서 참조를 확인한 뒤 다시 읽은 범위는 두 모드 모두 1,346구간이다.
메모리 내 WASM은 이 재생 단계가 없지만 앞서 확인한 표현 처리 제한이 있다.

Smart에서는 문맥 검증 호출이 없었다. 같은 원문과 질의에 Precise와 문형 자료를
적용해 문맥 검증을 별도로 계측했다. WASM은 `details: true`로 상세 증거를
구하고 Native count는 판정만 요청한다. 두 실행 모두 세 모드에서
`verification-limit`을 보고했다. Native는 종료 코드 2로 끝났다.
아래는 제한에 걸린 분석을 포함한 요청 횟수다.
[전체 카운터와 결과 상태](assets/2026-12-13-structured-large-counters.jsonl)의
각 카운터는 횟수와 바이트 순서이며 호출이 없으면 생략했다.

| Precise | Native 문맥 판정 | WASM 문맥 판정 | WASM 상세 증거 | Native 일치 줄 | WASM 일치 |
| ------- | ---------------: | -------------: | -------------: | -------------: | --------: |
| Raw     |              654 |            645 |            637 |            570 |       637 |
| Auto    |            1,280 |          1,251 |          1,233 |            570 |       637 |
| Text    |              635 |            635 |            627 |            563 |       627 |

## Native 합성 원문

단일 스레드 count로 끝까지 읽고 일치 줄 수와 종료 코드를 확인했다.
각 조건을 한 번씩 관측했다. 괄호는 사용자·시스템 CPU 시간의 합이다.
동시 빌드와 경합한 조건이 있어 경과 시간과 CPU 시간을 함께 적었다.

| Full POS 1 GiB           |      Raw 초 |       Auto 초 |      Text 초 |   일치 줄 |
| ------------------------ | ----------: | ------------: | -----------: | --------: |
| 밀집 Markdown `n:빗자루` | 0.52 (0.43) | 24.68 (12.46) | 20.60 (7.12) |         0 |
| JS 주석 `n:빗자루`       | 0.50 (0.47) |         33.18 |  6.25 (6.20) |         0 |
| 긴 평문 문단 `걷다`      | 2.02 (2.02) |   3.59 (3.59) |  3.73 (3.64) |         2 |
| 참조 문서 `걷다`         | 2.09 (2.07) |   6.18 (6.14) |  3.84 (3.66) | 0 / 1 / 1 |

JS Auto는 [코드 경계 실험](2026-12-13-structured-comments.md#native-비용)의
경과 시간을 인용했다. [주석 앵커 선별](2026-12-13-comment-anchors.md) 이전 수치다.
긴 문단은 한 줄마다 완결된 문장을 두고 빈 줄을 제거했다.
참조 문서는 첫 줄의 링크와 끝의 정의 사이에 미해결 링크를 반복했다.
100 MiB에서 Raw, Auto, Text는 각각 0.24, 0.68, 0.43초였고
1 GiB와 같은 줄 수를 반환했다.

밀집 적중에서는 각 반복 단위에 있는 `걸었다`의 동사 활용을 조회했다.
Embedded `v:걷다`로 한 줄의 여러 일치를 한 번 세었다.
JS 주석의 활용은 강조 구분자를 사이에 두고 있어 Raw로는 일치하지 않는다.
[합성 원문의 각 실행](assets/2026-12-13-structured-large-synthetic.jsonl)

| 입력                  |        Raw 초 |         Auto 초 |       Text 초 |   Raw / Auto / Text 일치 줄 |
| --------------------- | ------------: | --------------: | ------------: | --------------------------: |
| 밀집 Markdown 100 MiB |   6.07 (2.69) |   28.76 (11.04) |   9.72 (6.53) |              모두 2,383,127 |
| 밀집 Markdown 1 GiB   | 29.51 (25.62) | 188.36 (106.05) | 60.32 (59.85) |             모두 24,403,223 |
| JS 주석 100 MiB       |   0.23 (0.21) |     6.79 (5.42) |   4.86 (3.42) |   0 / 2,330,168 / 2,330,168 |
| JS 주석 1 GiB         |   2.08 (2.05) |   52.75 (52.20) | 34.10 (33.36) | 0 / 23,860,929 / 23,860,929 |

1 GiB 밀집 Markdown의 Auto와 Text는 Raw의 CPU 시간을 각각 4.14배와
2.34배 사용했다. 모든 문단에 실제 일치가 있어 구간 선별 뒤에도 파싱과 투영,
원문 좌표 복원이 필요하다. JS 주석에서는 Auto와 Text가 원문에 인접하지 않은
활용을 복원하고 이에 대한 형태 검증까지 수행한다. 이 조건에서 Auto는
Raw보다 50.15 CPU초, Text는 31.31 CPU초를 더 사용했다.

| 입력                  | SHA-256                                                            |
| --------------------- | ------------------------------------------------------------------ |
| 밀집 Markdown 100 MiB | `787849168bd8918d1dea2be4353b068b247e5eb403fd59bdaef7e0d472e99a4e` |
| JS 주석 100 MiB       | `f8091d634b8befc127ff75a310f1458e530a4b94cc7b233517d42685583c409f` |
| 밀집 Markdown 1 GiB   | `ee6833b73e066ca82ca82ef1875931e114e292afc6c8789f1ffddd1378b88dbd` |
| JS 주석 1 GiB         | `9958c608666391b97a6b7ef5f2685672ee1bc0ba11206cf36dedcf16c36b4a9a` |
| 긴 평문 문단 1 GiB    | `183812495e95b821eddf5e7c73beb66bf9e6b04b7c67feca7fb4ab8d92f61dfd` |
| 참조 문서 100 MiB     | `8d5f5d00ec07603e7f2733a77cc231ed2ee5e7bc0283a5ecf5f1e5086292ee96` |
| 참조 문서 1 GiB       | `d203796a99ccc1c1130c66d851767d199a990dff9072bb7b5540ae19d1623575` |

## 재현 명령

`BASE`, `CAND`와 `CODE`는 각각 기준, 구간 선별 후보와 코드 경계 후보의
Native 실행 파일이다. [Wikimedia 생성 명령](2026-12-11-structured-throughput.md#재현-명령)의
100 MiB와 1 GiB 입력을 각각 `WIKI100`, `WIKI1G`로 지정했다.

계측은 앞서 설명한 카운터를 추가한 트리에서 아래 명령을 썼다. Core WASM에
Full POS, Compact component, 보강 용언, 문형을 설치하고
`compileSearch("걷다", { precise })`에서 얻은 검색기에
`search(source, { scope, details: true })`를 호출했다. 각 호출 전후 카운터를
읽고 초기화했다. Native는 아래 파일 검색과 같은 단일 스레드 count에
`--precise`를 선택적으로 적용했다.

```bash
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence,structured-profile
wasm-pack build "$PWD/crates/kfind-wasm" --target nodejs --out-dir "$WASM_PROFILE" --out-name kfind --release -- --locked --no-default-features -p kfind-wasm -p kfind-matcher --features kfind/contextual-evidence,kfind/robust,kfind-matcher/structured-profile
```

제품 빌드 측정에는 다음 명령을 썼다. 미적중은 종료 코드 1이다.

```bash
for scope in raw auto text; do
  KFIND_BENCH_MODES="$scope" scripts/benchmark-run.sh run --name structured-screening -- node docs/benchmarks/assets/structured-throughput.mjs "$BASE" "$CAND" "$DATA" "$WIKI1G"
done
scripts/benchmark-run.sh run --name structured-screening-wasm -- node docs/benchmarks/assets/structured-wasm-comparison.mjs "$WASM_BASE" "$WASM_CAND" "$DATA" 걷다 "$WIKI100"
for kind in dense comments references long-paragraph; do
  ext=md
  if [[ "$kind" == comments ]]; then ext=js; fi
  for mib in 100 1024; do
    node docs/benchmarks/assets/make-structured-workload.mjs "$kind" "$((mib*1048576))" "$kind-$mib.$ext"
  done
done
for scope in raw auto text; do
  flags=()
  if [[ "$scope" != auto ]]; then flags=("--$scope"); fi
  for binary in "$CAND" "$CODE"; do
    kind=dense ext=md
    if [[ "$binary" == "$CODE" ]]; then kind=comments ext=js; fi
    scripts/benchmark-run.sh run --name structured-miss -- /usr/bin/time -lp "$binary" --data-dir "$DATA" --threads 1 --count --no-pager --no-ignore "${flags[@]}" n:빗자루 "$kind-1024.$ext"
    for mib in 100 1024; do
      scripts/benchmark-run.sh run --name structured-dense -- /usr/bin/time -lp "$binary" --data-dir "$DATA" --embedded --threads 1 --count --no-pager --no-ignore "${flags[@]}" v:걷다 "$kind-$mib.$ext"
    done
  done
  for input in long-paragraph-1024.md references-100.md references-1024.md; do
    scripts/benchmark-run.sh run --name structured-sparse -- /usr/bin/time -lp "$CAND" --data-dir "$DATA" --threads 1 --count --no-pager --no-ignore "${flags[@]}" 걷다 "$input"
  done
done
```
