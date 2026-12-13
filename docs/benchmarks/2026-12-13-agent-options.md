# 에이전트의 형태 검색 옵션 선택

일반 표제어 검색에는 품사를 지정한 Smart를 권장한다. 지정 범위 37개를 모두
찾으면서 Broad보다 정답 밖의 범위를 5개 덜 반환했다. 독립 어절만 필요한 경우에는
Exact, 부분 일치도 검토할 경우에는 Broad를 선택한다. 대용량 파일의 입력 범위는
[원문과 표시 텍스트의 비용](2026-12-13-structured-large.md)을 참고한다.

## 실행 조건

기준 694585e7b0972bdb27457441140da18d6dc14097과 문서 변경
deb619cd3355f6df90f10e024c5ca3712bc5001f의 검색 구현은 같다. 후보판에서 기존
권장 명령(Broad)과 새 권장 명령(Smart)을 비교했다. Apple M1 Max, macOS 26.6.2,
Rust 1.97.0, Node.js 26.15.0에서 다음 명령을 사용했다.

```sh
cargo build --locked --release -p kfind-cli --bin kfind
scripts/build-full-pos.sh target/agent-data
scripts/build-component-resource.sh target/agent-data
target/release/kfind --data-dir target/agent-data --raw --json "$query" -
```

Smart 외에는 질의 앞에 각 행의 옵션 하나를 추가했다. 사전과 성분은
`data/generated/{full-pos,morphology-component-compact}.sha256`의 고정값을 사용했다.
추가 문형 자료는 사용하지 않았다. 입력은 UTF-8 표준 입력이며 문서 형식 처리 비용은 제외했다.

## 범위 정확도

[기본 표본](../../tools/morph-compare/recovery/independent-standard-morphology.jsonl)과
[릴리스 표본](../../tools/morph-compare/recovery/independent-standard-morphology-release.jsonl)
43개 중 질의에 품사 태그가 있는 40개를 모두 실행했다. 표본 SHA-256은 순서대로
`b4bf1f8c1df31125d4415cfc8c11abb5d7585418977975d5baf8627f29d6a8c9`,
`c00739b84287d0844945491a294a1ed46ba340d183b10d813e7f866158bdec95`다.

[평가기](../../tools/morph-compare/recovery/independent-standard-morphology.mjs)와 같이
`marked`의 ‹ ›를 빼고 줄바꿈을 붙이지 않았다. 각 행의 `scope`에 따라 core 또는 token의
UTF-8 범위를 정답과 일대일로 대조했다. TN은 반환이 없는 음성 질의 수다.
200회 모두 종료 코드 0 또는 1이었다. 계약 보정 검토는 0건이며 아래 값은 raw와
contract-adjusted에 공통이다. 정답 밖의 범위에는 문법적으로 가능한 분석도 포함될 수 있다.

| 옵션 | TP/FP/TN/FN | Precision % | Recall % | F1 % |
| --- | --- | ---: | ---: | ---: |
| `--broad` | 37/15/0/0 | 71.15 | 100 | 83.15 |
| Smart | 37/10/4/0 | 78.72 | 100 | 88.10 |
| `--exact` | 26/6/4/11 | 81.25 | 70.27 | 75.36 |
| `--precise` | 37/10/4/0 | 78.72 | 100 | 88.10 |
| `--fuzzy` | 37/10/4/0 | 78.72 | 100 | 88.10 |

## CLI 실행 시간과 출력량

각 줄에 LF를 붙여 512회 반복했다. `pro:저`는 “전 먼저 갑니다. 전화를 받았습니다.”
(`6e80854b9584870b092da38e879a9e8aa5d90f2d489b74a4fd6b35c01221ab46`),
`v:걷다`는 “길을 걸었다. 함께 걷고 싶다.”
(`7fb12df80b60fb5bc57346285ed3f9138dcb777a6465346cb3112fea951dc425`)다.
각 옵션을 새 프로세스에서 1회 예열하고 표 순서와 역순을 번갈아 5회 측정했다.
Node.js `performance.now()`로 `spawnSync` 호출부터 stdout 수신 완료까지 쟀다.
표는 중앙값 [최소, 최대]와 예열 시 stdout의 바이트 수다.

| 옵션 | 저 ms | 저 B | 걷다 ms | 걷다 B |
| --- | ---: | ---: | ---: | ---: |
| `--broad` | 48.58 [48.01, 49.14] | 290990 | 50.16 [49.38, 50.35] | 482941 |
| Smart | 52.94 [50.71, 54.15] | 200878 | 56.16 [54.45, 56.86] | 780925 |
| `--exact` | 31.55 [30.93, 31.74] | 0 | 33.92 [33.56, 34.85] | 482941 |
| `--precise` | 51.70 [50.86, 52.29] | 493742 | 69.87 [68.55, 70.66] | 1792965 |
| `--fuzzy` | 52.29 [51.43, 53.22] | 200878 | 60.07 [59.38, 60.51] | 780925 |

Broad 대비 Smart의 중앙값은 각각 8.98%, 11.96% 늘었다.
`pro:저`에서 Broad는 “먼저” 안의 “저”까지 1,024개, Smart는 “전” 512개를
반환했다. Exact는 “전”을 놓쳤다. `v:걷다`는 모두 1,024개를 반환했지만
Smart의 출력이 Broad보다 61.7% 컸다. 반복 입력 두 개의 결과이므로 일반적인
처리량이나 문형 자료를 설치한 Precise의 비용을 추정하는 데는 한계가 있다.
