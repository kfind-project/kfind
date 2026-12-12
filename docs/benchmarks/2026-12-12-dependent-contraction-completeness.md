# 의존 명사 축약의 문맥 검증 상태

기준 `90f3e9eddd128d8988fc5d6e4c8312522baec91c`와 후보
`572998eb110d8f82d0f93bd8a3e031a4d5eedabd`를 Apple M1 Max arm64, macOS 26.6.2,
Rust 1.97.0, Node.js 26.11.1, wasm-pack 0.15.0에서 비교했습니다.

주제형 `건`과 목적형 `걸`은 `것`과 `거`의 축약 경로에서 선행 관형형을 확인합니다.
기준은 앞 어절을 찾아보는 중 추출 상한을 넘었거나 형태 격자를 만들지 못한 결과를
근거 없음으로 처리했습니다. 후보는 성분 사전에서 해당 축약형의 품사 결합을 확인한 뒤
선행 문맥을 조사합니다. 필요한 창이나 격자를 준비하지 못하면 검색의 구조 검증 미완료를
기록합니다. 각 어절과 사이 간격에 적용하는 기존 원문 창 한도는 256바이트입니다.

## 범위와 상태

`n:것`, `n:거`와 `건`, `걸`의 4개 조합을 NFC·NFD와 5개 문맥에서 교차해 40개를
검증했습니다. WASM의 UTF-16 좌표를 같은 원문의 UTF-8 바이트 좌표로 변환해 Native의
core·token과 규칙 ID를 대조했습니다. 기준과 후보의 Native는 같은 범위 16개를 반환했고,
후보의 WASM 공개 Raw와 expert 검색도 같은 범위와 규칙을 반환했습니다.

| 문맥 | 관측 수 | 반환 범위 | 기준 → 후보 Native 종료 | 후보 WASM 검증 |
| --- | ---: | ---: | --- | --- |
| 일반 공백 | 8 | 8 | 0→0 | `Complete` |
| 선행 어절과 축약형 사이 공백 300개 | 8 | 0 | 1→2 | `Partial` |
| 원문 창보다 긴 선행 어절 | 8 | 0 | 1→2 | `Partial` |
| 문장 종결부호 | 8 | 0 | 1→1 | `Complete` |
| 공백 300개가 있는 줄 뒤에 정상 대조 추가 | 8 | 8 | 0→2 | `Partial` |

Rust 공개 API 회귀에서 네 축약형의 정상·종결부호 대조와 공백이 긴 입력 뒤 정상 일치를
확인했습니다. 기준은 공백이 긴 입력의 검증을 `Complete`로 반환해 이 검사에서 실패했습니다.
사전이 축약형을 지원하지 않는 대조는 `Complete`이며, 격자 노드 예산을 소진한 probe는
`Unavailable`입니다. 사전이 선행 관형형의 근거를 이미 제공한 경우에는 격자를 준비할
예산이 없어도 근거를 보존합니다. WASM expert 대조는 `normalization: "canonical"`을
지정합니다. 첫 NFD 실행의 expert 기본 `Nfc`는 Native와 공개 Raw의 정규화 조건과 달랐습니다.
[상태·좌표·실행 파일 체크섬](assets/2026-12-12-dependent-contraction-completeness.jsonl)

## 밀집 검색 비용

`읽은 건 맞고 걸 보았다. 쓴 건 읽었다.`를 줄마다 한 번씩 반복한 6,815,744바이트 파일에서
한 스레드 `--raw --count n:것`을 각각 1회 예열한 뒤 순서를 교대로 바꿔 5회 실행했습니다.
일치 줄 수는 131,072개이고 양쪽 종료 코드는 0입니다. 전체 시간과 최대 RSS는 각각
`performance.now()`와 `/usr/bin/time -l`로 관측했습니다.

| 지표 | 기준 중앙값 [최솟값, 최댓값] | 후보 중앙값 [최솟값, 최댓값] |
| --- | ---: | ---: |
| 전체 시간 ms | 249.18 [245.52, 266.21] | 252.28 [250.14, 254.44] |
| 최대 RSS MiB | 63.14 [63.13, 63.31] | 63.39 [63.33, 63.45] |

시간 중앙값은 1.25%, RSS 중앙값은 0.25 MiB 증가했습니다. 시간의 관측 범위는
겹칩니다. 측정에는 [동일한 Full POS, 보강 용언, 성분 자료](2026-12-11-integrated-stability-audit.md#대용량과-산출물)를 사용했습니다.

## 재현 명령

기준과 후보에서 같은 기능 플래그로 Native를 빌드하고 후보에서 Node 대상 WASM을 만듭니다.

```console
cargo build --release --locked -p kfind-cli --features robust,contextual-evidence --bin kfind
wasm-pack build crates/kfind-wasm --target nodejs --out-dir "$WASM_DIR" --out-name kfind --release -- \
  --locked --no-default-features --features kfind/contextual-evidence,kfind/robust
scripts/benchmark-run.sh run --name dependent-contraction-completeness -- node \
  docs/benchmarks/assets/dependent-contraction-completeness.mjs BASELINE CANDIDATE "$WASM_DIR/kfind.js" RESOURCES
```
