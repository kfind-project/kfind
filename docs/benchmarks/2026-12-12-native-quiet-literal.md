# Native Literal 존재 확인의 처리 비용

`--literal --quiet`의 단일 고정 문자열이 원문 바이트에 그대로 대응하면, 다중 행
Literal과 같은 선형 입력 창에서 첫 일치를 확인합니다. 디코더가 찾은 완성 줄은
바로 소비하고 열린 줄에서는 패턴 길이만큼 청크 경계를 보존합니다. 존재 확인에
필요한 것은 첫 일치와 검색 상태이므로 이 경로에서는 줄 번호를 세지 않습니다.

NUL을 받은 경우 단일 행 Literal은 그 앞에서 닫힌 줄의 일치를 보존합니다. 열린
바이너리 줄에 대해서는 공통 디코더가 처리한 경계를 적용합니다. UTF-8과 두
UTF-16 및 CP949는 공통 디코더를 사용합니다.

## 과거와 현재의 자동 판별

동일한 원문에서 과거 `6219246c3e97bf6270872846f28eb0208ca7091d`와
현재 `90f3e9eddd128d8988fc5d6e4c8312522baec91c`를 교대했습니다. 과거는
`grep-searcher`의 재사용 가능한 Raw 실행기를 사용했고 현재는 공통 구조 검색의
Raw 분기로 들어갑니다. 자동 인코딩의 중앙값은 47.40→69.65ms, 명시 UTF-8은
118.66→70.17ms였습니다. 이 측정에서 ripgrep 16.0.0은 37.01ms였습니다.
[회차별 기록](assets/2026-12-12-native-literal-historical.jsonl)

## 단일 행 Literal 경로의 측정

직전 제품 기준 `9e75a4e326af1dbb637ff13b1da945d609a6e43b`와 후보를 교대했습니다.
측정 환경은 Apple M1 Max arm64, RAM 32 GiB, macOS 26.6.2, Rust 1.97.0, Node.js
26.11.1입니다. 같은 1 GiB 디렉터리에서 도구별 예열 1회 후 5회 스캔을 한 묶음으로
5번 실행했습니다. 묶음별 1회 평균 시간의 중앙값과 범위, 묶음 내부 최대 RSS의
중앙값과 범위를 기록했습니다.

| 모드 | 기준 시간 ms | 후보 시간 ms | 기준 RSS MiB | 후보 RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| 자동 인코딩 | 65.78 (64.80–67.13) | 56.23 (52.64–62.96) | 12.98 (12.88–13.14) | 13.08 (12.92–13.23) |
| 명시 UTF-8 | 66.40 (65.03–69.86) | 53.52 (53.24–58.52) | 13.03 (12.92–13.16) | 13.03 (12.91–13.09) |

자동 인코딩 시간은 14.5%, 명시 UTF-8 시간은 19.4% 줄었습니다. 도구별 일치 수는
0개이고 종료 코드는 1입니다. 이 대조에서 ripgrep은 중앙값 36.70ms, 최대 RSS는
5.36MiB였습니다. [회차별 기록](assets/2026-12-12-native-literal-candidate.jsonl)

파일과 파일 디스크립터로 연결한 stdin, UTF-8·CP949·UTF-16LE·UTF-16BE, Raw·Auto·Text,
한글 NFC·NFD, 64 KiB 경계 일치, 1 MiB 단일 행, NUL·손상 입력, count·상세 출력을
포함한 298개 CLI 비교의 표준 출력·진단·종료 코드가 같았습니다. 검색 크레이트의
테스트 99개가 통과했습니다. 성능 표는 디렉터리의 미적중 Literal을 대상으로 합니다.

## 재현

원문 내용을 파일 이름 순으로 연결한 SHA-256은
`fbb57e78aec449eb75702a3bdc386d7aca49c7dedea6b870a249db2f4b61a2b7`입니다.
생성 옵션과 파일 분포는 [1 GiB 실행기](../../scripts/benchmark-1gib.sh)와
같습니다. 기준 Native SHA-256은
`76fdb66d88449d83d5badac70d91da5c84b5771ced13d93f8e7526a6d83c0bdb`, 후보는
`1ca0b5364ad17cc0553e00c980fc4ed4cb02f27f9bde8dd715d16a0bb9240a0c`입니다.

```sh
scripts/benchmark-run.sh run --name native-quiet-literal -- env -u RIPGREP_CONFIG_PATH \
  node docs/benchmarks/assets/literal-quiet-comparison.mjs BASE CANDIDATE RG CORPUS
```
