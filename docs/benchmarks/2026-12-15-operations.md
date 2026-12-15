# 기술 문서와 코드 과제의 검색 위치 재생

macOS 26.6.2 arm64, M1 Max, Python 3.13과 rustc 1.97.0 release에서
ebdaac7c0과 db0832f95를 비교했다. [고정 원본](../../tools/morph-compare/real_corpus/sources.json)의
revision과 SHA-256으로 9개 파일을 확인한다. 사전은 [프로필 측정](2026-12-15-profiles.md)과 같은 구성이다.

## 기존 검색 평가

25개 중 양성 21개다. 계약 검토 0건으로 raw와 contract-adjusted 값이 같다.
행마다 TP/FP/FN/TN과 P/R/F1을 순서대로 썼다. 시간은 과제별 1회 예열과
5회 교대 측정에서 각 중앙값의 합이다.

| 조건 | raw | contract-adjusted | 후보 행 | ms |
|---|---|---|---:|---:|
| rg 고정 문자열 | 7/3/14/1 · .700/.333/.452 | 7/3/14/1 · .700/.333/.452 | 58 | 207.81 |
| 기준 agent | 21/3/0/1 · .875/1/.933 | 21/3/0/1 · .875/1/.933 | 108 | 465.24 |
| 후보 agent | 21/3/0/1 · .875/1/.933 | 21/3/0/1 · .875/1/.933 | 108 | 473.78 (+1.84%) |
| 기준 user | 20/2/1/2 · .909/.952/.930 | 20/2/1/2 · .909/.952/.930 | 70 | 1224.57 |
| 후보 user | 20/2/1/2 · .909/.952/.930 | 20/2/1/2 · .909/.952/.930 | 70 | 1231.64 (+0.58%) |

## 순차 명령 재생

[과제](../../tools/morph-compare/real_corpus/operations.tsv)는 주석 6, 문서 7, 코드 4,
복수 문서 6, 식별자 7개다. 과제마다 두 조건의 순서를 교대하고 각 조건은 새 사본에서 실행한다.
A는 미리 정한 rg 정규식, B는 같은 rg와 후보 kfind를 사용할 수 있다.
B의 한국어 검색은 먼저 표제어를 사용하고 빈 결과일 때 rg를 쓴다.
용어 일괄 변경과 식별자는 양쪽 모두 rg를 쓴다. 호출당 60초, 최대 2회다.
필수 위치는 대상 파일에서 anchor가 나타난 모든 행의 UTF-8 범위다.
검색 범위가 각 위치와 한 바이트 이상 겹치고 정상 종료하면 성공이다.
발견 시각은 첫 정답이 포함된 명령 종료 시점이다. 열람량은 결과에 등장한 파일 수의 합이다.

| 조건 | 전체 위치 발견 | 위치 | 호출 | 파일 | stdout 바이트 | 도구 시간 합 ms | 사본 준비·정리 포함 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| A | 30/30 | 174/174 | 30 | 55 | 97967 | 224.53 | 345.94 |
| B | 30/30 | 174/174 | 35 | 52 | 88820 | 408.47 | 529.27 |

실패·시간 초과 0건, 대응 성공 차이 0/30이다. B의 C3·C4·C5·C6·threads는
두 번째 명령이 필요했다. B의 출력은 D3에서 3821바이트 작고 D7에서 946바이트 컸다.
JSON 형식이 다르고 rg의 시간 필드도 출력량에 포함된다. 조건별 한 번의 명령 재생으로
반복 시간의 변동이나 모델별 성공률을 추정할 수 없다. 설치 시간은 미측정이고
프로세스 초기화는 도구 시간에 포함된다. 독립 모델 수행과 신규 수정 pilot은 각각 0건이다.
[기존 코드 작업](2026-09-12-code-task-pilot.json)의 네 과제 양쪽 패치 8건은
원본 실패와 변경 후 성공을 재현했다. 문서 변경의 적합성은 미평가다.

## 재현

두 실행 파일을 아래 경로에 준비한다. 원시 결과에는 로컬 경로와 일치 행이 들어 있다.
검증 시 입력 해시, 조건별 순서와 개수, 원시 일치 범위에서 다시 계산한 집계를 대조한다.

```sh
scripts/benchmark-run.sh run --name real-search-tasks -- python3.13 tools/morph-compare/real_corpus/task_search.py --baseline target/p0-base --baseline-revision ebdaac7c0 --candidate target/release/kfind --candidate-revision db0832f95 --data-dir target/p12-data --warmups 1 --runs 5 --output target/p22/report.json
scripts/benchmark-run.sh run --name real-search-tasks -- python3.13 tools/morph-compare/real_corpus/task_search.py --baseline target/p0-base --baseline-revision ebdaac7c0 --candidate target/release/kfind --candidate-revision db0832f95 --data-dir target/p12-data --warmups 1 --runs 5 --output target/p22/operations.json --operations
scripts/benchmark-run.sh run --name real-search-tasks -- python3.13 tools/morph-compare/real_corpus/task_search.py --baseline target/p0-base --baseline-revision ebdaac7c0 --candidate target/release/kfind --candidate-revision db0832f95 --data-dir target/p12-data --warmups 1 --runs 5 --output target/p22/operations.json --verify-operations
python3.13 tools/morph-compare/real_corpus/replay_code_tasks.py docs/benchmarks/2026-09-12-code-task-pilot.json --source-cache target/task-search/sources --work-root target/p22-replay
```

독립 실행에는 마지막 검색 검증 명령에서 `--verify-operations`를
`--prepare-trial D1`로, 출력 경로를 새 디렉터리로 바꾼다.
수행자에게 표준 출력의 과제 설명과 해당 디렉터리만 제공한다.
각 조건에서 모델·추론 설정·시간·호출 한도를 일치시키고 수정 결과는 원본과 비교한다.
