# 언어별 검색 결과 대조

같은 소스에서 빌드한 npm 압축본과 Python wheel을 각각 빈 소비 프로젝트에 설치합니다.
SDK의 사전 경로와 npm 설치 경로를 지정하고 저장소 루트에서 실행합니다.

```sh
cargo build --release --locked -p kfind-capi --example parity
python3 tools/release/parity/check.py target/release/examples/parity "$SDK/share/kfind" "$CONSUMER/node_modules/@kfind/kfind/node.js"
```

[공통 입력](cases.json)은 standard 사전과 Smart를 사용합니다. 분해 자모, 이모지,
결합문자, CRLF, 마크다운 조각, 복수 분석, 표시 건수 한도, 무적중, 교정과 검증 한도,
잘못된 빈 질의를 검사합니다. JS UTF-16 위치와 Python 문자 위치는 각각 앞부분을
UTF-8로 인코딩해 바이트로 환산합니다. Python은 같은 wheel에서 C ABI를 직접
호출한 결과와도 대조합니다. 각 일치의 외곽 원문, 조각, 교정 여부, 주 분석과
대안별 출처·규칙 경로, 열거·검증 상태, 정밀도 프로필과 표시 제한을 비교합니다.

| 항목 | Rust | JS | Python | C ABI |
|---|---|---|---|---|
| 좌표 | UTF-8 | UTF-16 | 문자와 UTF-8 | UTF-8 |
| fuzzy·precise·comments·limit | 지원 | 지원 | 지원 | 지원 |
| 질의 오류 | SearchCompileError::Query | SearchCompileError | QueryError | KFIND_QUERY |
| 첫 적중 전용 검색 | search_first | searchFirst | 검색 limit 1 | 검색 limit 1 |

표의 마지막 행은 호출 방식 안내입니다. 공통 검사는 네 경로 모두 같은 limit을
지정합니다. Worker 전송, 개별 언어의 자원 수명과 관계 분석은 별도 검사 대상입니다.

## 버전별 검색 대조

비교할 두 체크아웃을 A와 B, 각 빌드의 검증된 Full 자료 디렉터리를 DA와 DB로
지정합니다. [표본 원장](../../../docs/benchmarks/2026-12-17-search-samples.md)의
UD 2.18 두 원본을 CORPUS에 두고, 물레방아와 세계인권선언의 HTML을
각각 WATER와 RIGHTS로 지정합니다. 저장소 루트에서 실행합니다.

```sh
set -eo pipefail
python3 tools/release/parity/build.py upgrade "$A"
python3 tools/release/parity/build.py upgrade "$B"
PYTHONPATH=tools/morph-compare/python python3 tools/release/parity/samples.py \
  "$CORPUS" "$WATER" "$RIGHTS" | tee target/input.jsonl | wc -l
"$A/target/upgrade" "$DA" < target/input.jsonl | tee target/a.jsonl | wc -l
"$B/target/upgrade" "$DB" < target/input.jsonl | tee target/b.jsonl | wc -l
python3 tools/release/parity/compare.py target/input.jsonl target/a.jsonl target/b.jsonl target/review
```

입력은 그룹별 SHA-256이 일치할 때만 출력합니다. 각 실행기는 네 자료의 적재를
확인하고 raw 범위에서 Smart와 Precise를 실행합니다. 두 번째 인수로 smart 또는
precise를 주면 한 모드만 측정합니다. 마지막 값은 준비된 매처의 검색 시간(ns)입니다.
차이 원장 ledger.jsonl은 두 버전의 상태·순서·근거와 정답 대비 추가 및 누락을
보존합니다. 양방향 차이가 하나씩이고 구간이 겹칠 때만 이동으로 연결합니다.
blind.jsonl은 차이·미완료 쌍과 그룹·품사·양성 여부별 일치 대조군을 포함합니다.
검수자에게는 원문 이용 권한을 확인한 뒤 이 파일만 전달하고 key.jsonl은 분리합니다.
