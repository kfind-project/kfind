# Raw 활용 검증의 물리 줄 경계

기준 `d9ce07a8a`와 구현 `1d1bd757fa40f791473c218fd0bdc0676b2d524f`를 합친 검증
revision `146e11cabf59f698534fb25cffd44bea1c857551`을 Apple M1 Max arm64, macOS 26.6.2,
Rust 1.97.0, Node.js 26.11.1, wasm-pack 0.15.0에서 비교했습니다.

Raw의 `-(으)ㄹ락 말락`은 단일 LF 또는 CRLF를 사이에 둔 별도 `말락`을 활용 근거로
확인합니다. 일치 범위는 `-(으)ㄹ락`에서 끝납니다. 빈 줄과
공백만 있는 줄을 사이에 두면 분절합니다. 일반 인접 어절 검사와 구의 성분 사이에는
기존 줄 경계를 적용합니다. 네이티브의 Raw 읽기는 이 활용 경로가 있는 프로그램에서
기존 256바이트 문맥 창을 사용해 라인을 확정합니다. `말락`이 창 끝에 있으면
원문에서 그 오른쪽 어절 경계를 확인한 뒤 근거로 사용합니다.

## 반환 범위와 상태

- 직접 ㄹ 받침형과 과거·높임·높임+과거의 다섯 가지 활용 예를 아홉 가지 분리자,
  NFC·NFD로 교차했습니다. 90개 조합의 Native 파일/stdin과 Node WASM의 Raw가
  전체 core·token 범위와 규칙 출처에서 일치했습니다. 40개 조합에서 기준 Native가
  놓쳤던 단일 줄바꿈의 근거를 회수했습니다. 이 중 10개는 들여쓰기 공백 200개를 포함합니다.
- 기존 문맥 한도 밖의 공백 260개는 `말락` 근거를 열지 않습니다. 256바이트 끝에서
  독립 `말락`과 `말락하라고`를 가르는 추가 12개 조합에서도 Native와 WASM 결과가
  같습니다. 기준 Native가 같은 줄의 잘린 `말락하라고`를 독립 어절로 처리했던 경우도
  이 대조에 포함했습니다.
- 명사 질의와 용언·명사 괄호 대안을 섞은 `n:파도 (v:들리다|n:소리)`는 같은 줄의
  두 경로를 반환합니다. `파도가`와 `들릴락` 사이의 줄바꿈으로 분리한 대조에서는 구가
  만들어지지 않습니다. NFC·NFD 두 관측과 고정 fixture의 `alternating-rak` 및
  `near-rieulrak` 전체 19개는 원시 관측에 있습니다. 고정 fixture의 Native 범위, 출처,
  진단과 종료 코드는 기준과 같습니다.
- CRLF 기본 예의 Native UTF-8, CP949, UTF-16LE, UTF-16BE는 디코딩한 원문 기준
  `10..19`와 종료 0을 반환했습니다. 그 예의 Fuzzy, Precise, Fuzzy+Precise는
  Native와 Node WASM에서 같은 `10..19`, 완료 상태와 빈 진단을 반환했습니다.

[범위·출처·진단·체크섬 원시 관측](assets/2026-12-12-raw-wrapped-context.jsonl)

## Native Raw count 비용

`v:걷다`를 고정 Full POS·보강 용언·compact component로 한 스레드에서 검색했습니다.
프로그램·입력별 1회 예열 후 순서를 교대로 바꾸어 5회 측정했습니다. 전체 시간은 Node
`performance.now()`로, 최대 RSS는 macOS `/usr/bin/time -l`로 기록했습니다. 시간과
관측은 각각 중앙값 [최솟값, 최댓값]과 중앙값입니다.
[리소스 출처와 SHA-256](2026-12-11-integrated-stability-audit.md#대용량과-산출물)

| 입력 | 기준 ms | 후보 ms | 차이 | 최대 RSS MiB | 일치 줄 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wikimedia 104,852,399 B | 280.68 [278.95, 284.13] | 271.36 [270.63, 273.85] | −3.32% | 65.52→65.52 | 607 |
| 행당 2일치 11,272,192 B | 2,651.58 [2,641.31, 2,678.66] | 2,608.10 [2,584.21, 2,640.82] | −1.64% | 64.75→64.88 | 262,144 |
| 행당 16일치 2,367,488 B | 688.68 [686.05, 703.54] | 679.39 [675.47, 708.00] | −1.35% | 64.78→64.89 | 8,192 |
| 단일 거대 행 14,000,025 B | 52.64 [52.46, 52.87] | 52.92 [52.64, 53.49] | +0.53% | 64.61→64.70 | 1 |

후보마다 구조 캐시를 새로 만들던 초기 구현의 행당 2일치 측정은
2,623.73→4,999.50 ms였습니다. 최종 경로는 기존 Raw 순회기의 구조 캐시와 범위 전용
결과 계산을 재사용합니다. 후보 Native 파일 크기는 14,640,240→14,974,544바이트입니다.

## 재현 명령

양쪽 revision에서 같은 기능 조합으로 Native를 빌드하고 후보에서 Node WASM을 생성합니다.
`CORPUS`는 이전 구조 검색의 `natural-100mib.txt`이며 생성 입력과 실행 파일 SHA-256은
원시 관측에 있습니다.

```console
cargo build --release --locked -p kfind-cli --features robust,contextual-evidence --bin kfind
wasm-pack build crates/kfind-wasm --target nodejs --out-dir "$WASM_DIR" --out-name kfind --release -- \
  --locked --no-default-features --features kfind/contextual-evidence,kfind/robust
scripts/benchmark-run.sh run --name raw-wrapped-context -- node \
  docs/benchmarks/assets/raw-wrapped-context.mjs BASELINE CANDIDATE "$WASM_DIR/kfind.js" RESOURCES CORPUS
```
