# Auto·Text 구조 검색 처리량

기준 `733e0746bfb505650a79d592af35d14affcfc264`과 검색 코드 후보
`cd61bef4841e3e82d848ce95dbe76513495a6dd0`을 Apple M1 Max arm64, macOS 26.6.2,
Rust 1.97.0, Node 26.11.1에서 비교했습니다. `contextual-evidence`를 활성화한
Native release 바이너리를 사용했습니다. 실행 파일 SHA-256은 각각
`b936874d8f2c4f4131c1686a34df666edf6adddf7a9daf98d8b7fafddf420c47`,
`2d868651a0bf1f5e51d1c0d13cdc880f92be98b0135fdb2338664f9493daceca`입니다.
Full POS, 보강 용언, compact component와 문형은 [통합 감사의 자원](2026-12-11-integrated-stability-audit.md#대용량과-산출물)을 사용했습니다.

## Wikimedia 단일 스레드

2026-12-01 한국어 Wikimedia 덤프의 문서를 원문 순서로 LF로 연결했습니다. 100 MiB
입력은 104,852,399바이트, 1 GiB 입력은 1,073,740,912바이트입니다. [원천과 입력 체크섬](2026-12-11-auto-wikimedia-boundaries.md)

`걷다`를 단일 스레드 `--count`로 검색했습니다. 예열 1회 뒤 실행 순서를 교대로 바꿔
5회 측정했습니다. 시간은 전체 프로세스의 중앙값 [최솟값, 최댓값]이고, 처리량과
최대 RSS는 각 5회의 중앙값입니다. [개별 실행과 상세 반환 관측](assets/2026-12-11-structured-throughput.jsonl)

| 입력·모드 | 기준 ms | 후보 ms | 처리량 MiB/s | 최대 RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| 100 MiB Raw | 339.56 [339.11, 347.87] | 340.95 [339.23, 341.69] | 294.48 → 293.29 | 64.75 → 64.56 |
| 100 MiB Auto | 3,239.73 [3,230.91, 3,246.65] | 2,008.75 [2,005.50, 2,009.92] | 30.87 → 49.78 | 93.30 → 92.66 |
| 100 MiB Text | 2,583.81 [2,572.05, 2,588.21] | 1,611.69 [1,608.73, 1,621.08] | 38.70 → 62.04 | 93.19 → 92.81 |
| 1 GiB Raw | 3,036.57 [3,013.57, 3,061.83] | 3,013.78 [3,005.58, 3,455.15] | 337.22 → 339.77 | 65.14 → 64.94 |
| 1 GiB Auto | 41,072.71 [41,007.25, 41,628.88] | 24,102.34 [23,906.81, 24,284.12] | 24.93 → 42.49 | 94.17 → 93.97 |
| 1 GiB Text | 34,707.32 [34,639.46, 35,563.68] | 19,603.98 [19,563.48, 20,362.44] | 29.50 → 52.23 | 93.75 → 94.03 |

Auto/Raw는 100 MiB에서 9.54배 → 5.89배, 1 GiB에서 13.53배 → 8.00배입니다.
Text/Raw는 각각 7.61배 → 4.73배, 11.43배 → 6.50배입니다. Auto는 목표인 1.6초와
20초에 각각 0.41초와 4.10초의 차이가 남았습니다.

별도로 `--json`의 첫 레코드와 종료를 한 번씩 관측했습니다. Auto의 첫 레코드는
100 MiB에서 493.91 → 176.07 ms, 1 GiB에서 10.56 → 4.15초였습니다. Text는
241.81 → 173.28 ms, 10.26 → 3.91초였습니다. 이 관측에서 1 GiB 상세 JSON의
전체 시간은 Auto 42.05 → 24.62초, Text 35.23 → 20.15초입니다.

## 구조 처리와 원문 재생

기준 Auto의 100 MiB 실행에서 macOS `sample PID 3 1`을 사용했습니다. 실행 스택 상단에서
겹치는 앵커 탐색 309개, 파서 작업 공간 계산 233개, Markdown 블록 파싱의 `parse_line`
128개, 주석 렉서 73개를 관측했습니다. 문장 경계와 좌표 구성의 `SentenceText::source`와
`RegionBuilder::source`는 각각 108개와 134개였습니다. 스택 상단 표본은 해당 함수가
스택의 맨 위에 나타난 횟수이며 전체 단계의 배타적 실행 시간으로 합산하지 않습니다.

- 입력 길이의 최악 비용이 작업 공간에 들어가면 구분자별 비용을 합산할 필요가 없습니다.
  경계를 확인한 블록에서 참조와 뒤따르는 목록의 영향을 확인할 필요가 없으면 인라인
  검사를 끝냅니다.
- 문장 경계가 물리 줄바꿈과 일치하는 확정 평문은 원문에서 검색합니다. 논리 텍스트에
  그대로 들어가는 내부 공백은 인접 원문과 같은 연속 구간으로 유지합니다.
- 참조 정의 후보를 발견한 뒤에는 들어오는 원문을 저장하면서 레이블을 수집합니다.
  후보 발견 전에 저장한 범위를 읽은 후 디코더에 이어 붙여 파서에 전달합니다. 전역
  참조를 확인한 뒤 검색용 범위를 재생합니다. 유효한 참조 정의는 100 MiB에 0개, 1 GiB에
  6개이므로 큰 입력은 참조 수집·재생 비용까지 포함합니다.

## 반환 동등성

파일 입력에서 경로 필드를 뺀 전체 JSON Lines의 일치 수, core 범위 수와 SHA-256을 비교했습니다.
세 모드 모두 종료 코드 0이었으며 진단은 없었습니다. 해시는 core·token과 조각, 질의 atom,
원문 표면, 분석 근거 및 출력 순서를 포함한 레코드 전체를 대상으로 합니다.

| 입력·모드 | 일치 줄 | 고유 core | SHA-256 |
| --- | ---: | ---: | --- |
| 100 MiB Raw·Auto | 577 | 645 | `cd8206bb058b30240e198969adc8e885e07a6175f1e1b8a3e6c6aa968a8e040d` |
| 100 MiB Text | 570 | 635 | `5a780e98b80cafbfdc8d72b06f9a1e3f6a9f124e7c7387af3ce3e75c2698607d` |
| 1 GiB Raw·Auto | 5,991 | 6,603 | `94b076f92b11b96adbe3c002ea359c7afdd69881cd1667dbad48189e52b48147` |
| 1 GiB Text | 5,861 | 6,446 | `bf3bd1f0a768d89157937d150a47aafdfbb2124f57aa711e7f41c3bd209e4932` |

## 재현 명령

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
python3 tools/morph-compare/workflows/prepare_wiki.py \
  https://dumps.wikimedia.org/kowiki/20261201/kowiki-20261201-pages-articles.xml.bz2 \
  WIKI.jsonl --bytes 1073741824
node docs/benchmarks/assets/join-wikimedia-throughput.mjs WIKI.jsonl WIKI_100 WIKI_1G
scripts/benchmark-run.sh run --name structured-throughput -- \
  node docs/benchmarks/assets/structured-throughput.mjs BASELINE CANDIDATE RESOURCE_DIR WIKI_100 WIKI_1G
```

동일 입력에서 범위별 원본 시간과 RSS를 보존합니다. `KFIND_BENCH_TRANSPORT=both`는 파일과
표준 입력을 비교하고 `KFIND_BENCH_DETAILS_ONLY=1`은 상세 반환과 첫 레코드만 확인합니다.
