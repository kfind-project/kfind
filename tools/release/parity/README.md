# 언어별 검색 결과 대조

## 명사 경계 대조

```sh
python3 tools/release/parity/nominal_changes.py "$executions" --detail "$changes"
```

`executions`의 각 JSONL 행은 실행 키, 입력, 기준 응답, 비교 응답 순이다.
실행 키는 무조사(`""`) 또는 의 결합(`of-`), 기본(`replay`) 또는 파생(`derived`),
0부터 시작하는 질의 순번과 정밀 여부로 구성한다. 입력은 `index`, `text`, `query`,
`kind`, `role`, UTF-8 바이트 범위 `span`을 포함한다. 응답은 순번, 정밀 여부,
열거·검증 진행 상태, 정밀 프로필, 표시 제한 여부, 적중 배열과 상세 출력 순이다.

기본 자료는 `data/rules/nikl-nominal-boundaries.tsv`이며 `--table`로 다른 판본을
선택한다. `letter`, `numeral-prefix`, `particle-loan` 행은 문법 검증용 자료로 실행 순번을
부여하지 않는다. 표제어, 직접 구성 단위, 경계를 가로지르는 질의를 복원해 실행 키의
중복·누락을 검사한다. `extended`와 `extended-of`는 같은 시작점에서 목표보다
길었던 범위가 사라진 실행 수다. `extended_pairs`는 두 집단의 원문·질의 조합 수다.
`--detail`은 새 파일에 변화 및 잔여 사례의 키, 변화 유형, 사라진 긴 범위, 입력과
두 응답을 기록한다. 각 분석의 결합 조건은 원천 자료와 개별 대조한다.

## 분석 경로와 사전 원천

```sh
python3 tools/release/parity/path_review.py "$observations" "$decisions" "$entries" "$reviews"
```

관측 원장과 위치 판독을 먼저 검산한다. 각 참조의 위치 ID, 적중 배열과 거절 여부로
기존 분석 구분을 복원한다. 모드와 적중·대안·원자·출처의 순번을 포함하므로 같은 규칙이
반복돼도 순번별로 판독해야 한다. 미반환은 상세 응답 해시로 구분한다.
공개 응답에서 보이지 않는 병합 전 후보와 최초 거절은 별도 계측이 필요하다.

- `entries`는 판독 전에 고정한 사전 원천 JSONL이다. 각 행은 판본과 항목을 식별하는
  `id`, 표제어 `word`, 해당 항목의 전체 `xml`을 담는다. `units`가 XML에서 뜻과
  용례를 직접 열거한다. 사전 추출 범위와 판본 해시는 원본 파일과 별도 대조한다.
- `reviews`는 원천의 `units`와 분석의 `paths`에서 나온 ID별 JSONL이다.
  모든 행에 `id`, `status`, `reason`을 기록한다. 사전 관련성은 `support`,
  `against`, `unrelated`로 구분한다. 경로에는 `group`, `location`, 근거 ID 배열
  `evidence`와 표면 복원·형태 결합·구성 경계·질의 계약 순서의 불리언 배열
  `checks`가 필요하다. 네 조건이 모두 성립하면 `accept`, 위반이 확인되면
  `reject`다. 유보는 별도 원장에 보존하고 미완료로 남긴다.
- 미검토 ID가 남으면 종류별 수와 다음 키를 출력하고 종료 코드 1을 반환한다.
  이 검사는 연결과 누락을 확인한다. 판정 근거의 타당성은 원문과 사전으로 검토한다.

## 자연문 위치 판독 원장

```sh
python3 tools/release/parity/location_review.py "$observations" "$decisions"
```

관측 디렉터리에는 `집단/품사지정/기본또는파생/입력해시/result.jsonl`과 다음 두 JSONL을 둡니다.
품사지정은 `True` 또는 `False`, 검색 설정은 `basic` 또는 `derived`입니다.

- `references.jsonl`의 각 행은 `path`와 입력 순번 `j`, `mode`(판독 집단·품사지정·검색 설정·
  Smart 0 또는 Precise 1), `kind`(extra 또는 missing), `unit`(full 또는 core), UTF-8
  `span`, 관련 `hits`, 상세 응답 해시 `answer`와 참조 해시 `id`를 가집니다.
- `locations.jsonl`은 같은 입력 위치의 참조 ID를 `refs`로 묶습니다. 원문 `text`, 접두사를 뺀
  `query`, 기대 범위 `expected`, `group`, `j`, `kind`, `start`, `end`와 위치 해시 `id`를 기록합니다.
  분석·질의 방식이 다른 각 참조의 근거는 원래 응답에 남습니다.

판독 JSONL은 위치마다 `id`, 판정 `status`, 출처 `sources`, 사유 `reason`을 기록합니다.
위치 해시는 id를 제외한 행에서 계산합니다. 해시 입력은 키를 정렬하고 유니코드를 이스케이프하지 않은
Python 기본 JSON의 UTF-8 바이트이며 SHA-256을 사용합니다. 참조 해시의 필드 순서는
`check_answers`에 정의합니다. 검사는 입력 원장 안의 누락·중복·해시 불일치를 찾습니다.
원장에 수집한 후보의 완전성과 개별 문법 판정은 원시 결과와 별도로 대조합니다.

## 단일 어휘 전수 재생과 재개

입력 JSONL에는 각 행의 `query`, `text`와 원래 ID, 정답을 넣습니다. 리소스
디렉터리에는 `lexicon.bin`, `morphology-component-compact.kfc`,
`predicates.enriched.tsv`, `krdict.kfpf`가 필요합니다.

```sh
python3 tools/release/parity/build.py upgrade --output target/upgrade
python3 tools/release/parity/word_batch.py target/upgrade resources input.jsonl target/replay --derived
```

같은 명령을 다시 실행하면 입력, 실행 파일, 스크립트, 리소스와 옵션 해시가 같고
출력 해시가 일치하는 완료 묶음을 재사용합니다. `--queries`는 프로세스 하나에
전달할 고유 질의 수입니다. 기본은 256개입니다. 각 질의를 Smart·Precise에서
한 번씩 컴파일합니다. `--individual`은 입력마다 컴파일하고, `--derived`를
빼면 활용만 확장합니다. 결과 디렉터리의 `result.jsonl`은 원래 순서로 행 번호,
입력 행 전체, 두 모드의 결과를 담습니다. 상세 디버그 문자열은 같은 구조의
빌드 간 비교용입니다.

단계별 비용은 `build.py cost`와 `build.py allocations`로 빌드한 실행 파일에
`resources phases` 인자를 주고 같은 JSONL을 표준 입력으로 전달해 측정합니다.
각 행은 단계, 반복 수, 총 나노초, 할당 횟수와 요청 바이트를 출력합니다.
할당 열은 allocations에서 측정합니다. 첫 질의의 cold만 새 엔진의 첫 컴파일이며
이후 행의 cold는 같은 엔진에서 그 질의를 처음 컴파일하는 비용입니다.

## 혼합군의 분리 위치

같은 `review-input.jsonl`에 대해 양쪽 `upgrade`의 `audit` 결과를 준비합니다.
아래 명령은 원문과 예측 문자열을 출력하지 않습니다. 반환·기대 범위를 UTF-8 바이트로
대조하고, Smart에서 잘못 반환한 범위와 누락한 범위가 서로 겹치지 않는 위치를
판독 원장의 행 ID·종류·시작·끝에 연결합니다. `LEDGER`에 해당 기준의
분리 위치 TSV 경로를 지정합니다. 판정은 통계 출력에만 사용합니다.

```sh
python3 tools/release/parity/apart_review.py review-input.jsonl before.raw after.raw \
  "$LEDGER"
```

## 설치본 대조

같은 소스에서 빌드한 npm 압축본과 Python wheel을 각각 빈 소비 프로젝트에 설치합니다.
SDK의 사전 경로와 npm 설치 경로를 지정하고 저장소 루트에서 실행합니다.

```sh
cargo build --release --locked -p kfind-capi --example parity
python3 tools/release/parity/check.py target/release/examples/parity "$SDK/share/kfind" "$CONSUMER/node_modules/@kfind/kfind/node.js"
```

[공통 입력](cases.json)은 standard 사전과 Smart를 사용합니다. 분해 자모, 이모지,
결합문자, CRLF, 마크다운 조각, 복수 분석, 표시 건수 한도, 무적중, 교정과 검증 한도,
사동 파생, 어절 내부 보조 용언의 관형형 조건, 조사와 의존 명사의 범위,
프로그램 한도와 잘못된 빈 질의를 검사합니다. 한도 초과 입력은
실패한 원자 위치와 실제 프로그램 수, 적용된 상한을 대조합니다.
JS UTF-16 위치와 Python 문자 위치는 각각 앞부분을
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

## 단일 어절 문법 검사

아래 품사 감사와 같은 자원 디렉터리 `r`와 Python 3.11 이상을 사용합니다.
모든 검사는 새 출력 경로를 사용합니다. `word_transitions.tsv`에서 세로줄은
질의가 반환할 부분의 끝입니다. 근거의 K·S·O는 한국어기초사전·표준국어대사전·
우리말샘 ID이며 matching과 query-language는 같은 이름의 사양을 가리킵니다.
빠른 검사는 품사 지정과 완성형을 사용합니다. 전체 검사는 자동 질의, 분해·혼합 표기,
문중 좌표와 경계 대조를 추가합니다. 영문·숫자·밑줄·한글을 덧붙인 입력은
접두 반환을 검출하는 별도 음성군입니다. 체언 뒤 주격 조사 등 짧은 반환은
부분 반환으로 남기며 보류와 함께 별도 판독합니다.

```sh
p=tools/release/parity
python3 "$p/build.py" upgrade --output "$PWD/target/upgrade"
python3 "$p/word_transitions.py" target/upgrade "$r" target/quick.jsonl
python3 "$p/word_transitions.py" target/upgrade "$r" target/full.jsonl --full
python3 "$p/word_compounds.py" target/upgrade "$r" target/compounds.jsonl
python3 "$p/word_causal.py" target/upgrade "$r" "$RECORDS" target/causal.jsonl
python3 "$p/word_past.py" target/upgrade "$r" "$RECORDS" target/past.jsonl
node "$p/word_adverbs.cjs" "$WASM_PROFILE" "$r" data/enriched/REPORT.tsv
python3 "$p/word_replay.py" "$UD" "$CORRECTED" target/mixed \
  --build before "$OLD_UPGRADE" "$OLD_RESOURCES" --build after target/upgrade "$r"
```

부사형 검사는 `scripts/build-wasm-profiles.sh core`로 만든 `WASM_PROFILE`의
Node 모듈과 같은 빌드의 사전을 사용합니다. REPORT의 두 부사 규칙에 대해
용언 질의에서 해당 출처가 허용되는 확장 모드와 어절 전체 범위를 검사합니다.
독립 부사와 다른 출처의 일치는 이 검사에서 제외합니다.

합성어 재생기는 등록된 각 분절의 전망 인용형과 조사 결합을 완성형·분해형·혼합형으로
검사합니다. `차이`에는 피동사 명령 인용형이 성립하는 경우도 포함되므로 분석 출처와
전체 범위를 함께 확인합니다. 응답이 누락되거나 미완료이면 실패합니다.

원인 연결형 검사는 두 사전의 일반어에서 같은 받침을 유지하는 동사와 형용사를
대조합니다. 모음 조화를 바꾼 대조군과 세 가지 한글 표기를 포함합니다.
동형어가 따로 성립할 수 있으므로 차이는 원래 분석 출처와 함께 판독합니다.

`RECORDS`는 `scripts/build-enriched-predicates.sh`가 출력한 후보 디렉터리의
`records.tsv`입니다. 과거형 검사에서는 먼저 원문 전체를 채점하고 같은 번호의
교정 행을 덧붙입니다. `UD`와 `CORRECTED`는 각각 보존한 혼합 원문
`review-input.jsonl`과 교정본 `standardized.jsonl`의 경로입니다. 혼합 재생기는
두 SHA-256과 17,000개 ID를 확인한 뒤 각 빌드를 같은 순서로 실행합니다.
원본 파일은 별도로 확보해야 합니다. 첫 빌드와 비교한 반환 범위와 근거 차이는
`.diff`에, 원문 발췌를 포함한 각 결과는 `.raw`에 기록합니다.

## 품사 감사 재생

Python 3.11 이상과 저장소 Rust 도구를 사용합니다. 새 체크아웃에서 아래 변수를
각 원본의 절대 경로로 지정합니다. AUDIT은 kfind-pos-audit-467c54633.tsv,
MECAB은 MeCab 2.1.1-20180720 tar.gz입니다. STANDARD, UD, CARDS, REVIEWS는
각각 standard-full-token.jsonl, review-input.jsonl, cards.jsonl, replay-follow.jsonl입니다.
[고정 SHA-256](predicate_inputs.py)을 먼저 검사합니다. 없는 입력은 해당 옵션을 생략하면
미실행으로 표시합니다. 원천 압축 해제와 합성 명사 검증에는 AUDIT과 MECAB이 필요합니다.
LEDGER는 비교 보고서에 지정한 합성 명사 판정 TSV입니다.
원문·사전·측정 파일은 target 아래에만 둡니다. 재실행할 때는 새 출력 경로를 사용합니다.

```sh
set -e
p=tools/release/parity
python3 -m unittest discover -s "$p"
python3 "$p/predicate_inputs.py" target/input --audit "$AUDIT" --mecab "$MECAB" \
  --standard "$STANDARD" --ud "$UD" --cards "$CARDS" --reviews "$REVIEWS"
tar -xzf "$MECAB" -C target
d=target/mecab-ko-dic-2.1.1-20180720
r=target/resources
mkdir -p "$r"
cargo run --release --locked -p kfind-data --bin kfind-data-extract-mecab -- "$r/lexicon.bin" "$d"/*.csv
cargo run --release --locked -p kfind-data --bin kfind-data-build-component -- \
  "$r/morphology-component-compact.kfc" fd62d3d6d8fa85145528065fabad4d7cb20f6b2201e71be4081a4e9701a5b330 \
  data/rules "$d"/*.csv data/rules/stdict-nominal-prefix-components.csv \
  data/rules/attested-nominal-compound-components.csv data/rules/stdict-adverb-components.csv
ln -s "$PWD/data/frames/krdict.kfpf" "$r/krdict.kfpf"
ln -s "$PWD/data/enriched/predicates.tsv" "$r/predicates.enriched.tsv"
shasum -a 256 "$r"/*
python3 "$p/build.py" upgrade
python3 "$p/build.py" cost
python3 "$p/predicate_verify.py" target/input/compounds.jsonl target/upgrade "$r" \
  --ledger "$LEDGER"
scripts/build-wasm-profiles.sh core
scripts/build-wasm-profiles.sh contextual
for group in standard ud cards compounds; do
  python3 "$p/predicate_verify.py" "target/input/$group.jsonl" target/upgrade "$r" \
    target/wasm-profiles/core target/wasm-profiles/contextual
done
```

sources.jsonl은 파일명과 CSV 행 번호순입니다. compounds.jsonl은 원천별로
자동·동사·형용사 순서에 단독형과 조사 결합, 문장 입력을 교차합니다.
표준은 빈 원문을 빼고 질의순으로 안정 정렬합니다. 표준의 번호는 양성·음성이
공유하므로 검증에는 id를 씁니다. 나머지 입력은 원래 index와 순서를 유지합니다.
upgrade의 audit 모드는 Precise에서 형태 질의가 필요하다는 거절만 별도 기록합니다.
debug 모드는 같은 거절을 보존하고 성공 시 시간 대신 전체 Rust 상세 구조를 출력합니다.
같은 도구 버전으로 두 엔진을 빌드한 뒤 같은 입력 순서에서 행별로 비교합니다.
이 출력은 로컬 동등성 검사용이며 원문을 포함할 수 있습니다.
검증기는 마지막 시간 열을 뺀 Rust 상세 행을 Python json.dumps 기본값과 LF로
직렬화해 SHA-256을 출력합니다. Node는 UTF-16을 UTF-8로 바꿔 모드별 전체 범위,
첫 일치와 방문 수를 검사합니다. 보호군은 누락 ID까지 기준과 비교합니다.

기준 체크아웃 A에서 동일하게 준비한 뒤 두 자료 각각에 대해 실행합니다.
macOS와 GNU time의 프로세스 최대 RSS를 바이트로 통일합니다.

```sh
for group in standard ud; do
  python3 "$p/predicate_cost.py" "target/input/$group.jsonl" "target/$group-rust.jsonl" \
    --before "$A/target/cost" "$A/target/resources" --after target/cost "$r"
  python3 "$p/predicate_cost.py" "target/input/$group.jsonl" "target/$group-node.jsonl" --node \
    --before "$A/target/wasm-profiles/core" "$A/target/resources" --after target/wasm-profiles/core "$r"
done
```

JSONL의 run 0은 예열이고 1~21은 기준·후보 순서를 교대합니다. version, precise, mode별로
ns 합계의 중앙값과 20번째 값을 사용합니다. total은 반환 수, input은 입력 해시입니다.
Node의 sha256은 모드별 전체 출력 해시이고 Rust 상세 해시는 검증기에서 확인합니다.

### 잔여 어휘 전수 검색

위 입력 생성과 upgrade 빌드 후 빈 출력 경로를 지정합니다. 원천 ID 순서는 감사 TSV와
같습니다. 문장은 UD, 표준, 카드 검토 원문의 중복을 제거한 뒤 유니코드 순으로 정렬합니다.

```sh
python3 tools/release/parity/residual.py "$AUDIT" target/input target/resources target/residual
```

queries.jsonl은 원천 ID·원형·원천 품사, documents.jsonl은 문장 번호·원문·출처 ID를
담습니다. hits.jsonl은 원천 ID·질의·문장 번호·전체 반환 범위·진행 상태입니다.
routes.jsonl은 원천 ID·질의·문장 번호·시작·끝·분석 목록·열거 상태·검증 상태입니다.
각 분석은 표제어·세부 품사·출처·규칙 순서입니다. 합쳐진 출처가 모두 독립적으로
성공했다는 보장은 없습니다. 자동과 품사 지정의 교집합은 원천 ID·문장 번호·UTF-8
시작·끝을 키로 사용합니다. 한도나 부분 상태는 기록하고 집계를 중단합니다.

고정 판정을 재생하려면 기준과 후보의 출력 디렉터리와 새 위치 원장 경로를 줍니다.
기준 경로 해시, 입력 동일성, 두 모드의 반환·출처와 판정 위치를 검사합니다.
출력 JSONL에는 두 질의의 분석과 판정이 각각 남습니다. 표준 출력의 원천별 표는
자동·지정·공통을 따로 세며, 뒤의 판정 열은 합집합 위치를 한 번씩 셉니다.

```sh
python3 tools/release/parity/residual_history.py target/before target/residual target/history.jsonl
```

### 질의 방식별 판정

기준 ff7012b8c의 출력 디렉터리를 start로 둡니다. 두 버전에서 위와 같은 입력으로
실행합니다. 자동과 지정은 queries.jsonl의 원천과 실제 질의로 구별합니다.
기록의 mode는 auto 또는 forced이며 search는 Smart입니다.

```sh
python3 tools/release/parity/residual_review.py target/start target/start target/resources target/unreviewed.jsonl
python3 tools/release/parity/connected_reviews.py target/start target/decisions.tsv
python3 tools/release/parity/residual_review.py target/start target/residual target/resources target/review.jsonl --reviews target/decisions.tsv
```

판정 TSV의 열은 원천, 문서, 시작, 끝, 방식, 판정, 원형, 근거, 경계, 출처, 이전, 현재,
변경 근거입니다. 문서는 정렬된 문장 번호이고 범위는 UTF-8 바이트의 반열린 구간입니다.
이전과 현재에는 signature로 계산한 경로 목록의 SHA-256을 지정합니다. 미반환은
하이픈으로 표시합니다. 추가·삭제·출처 변경에는 변경 근거가 필요합니다. 변동 없이
검토하지 않은 위치는 미검토로 남습니다. 자동 판정은 지정에 복사하지 않습니다.

`connected_reviews.py`는 명사 경계 평가에 한정한 고정 판정을 복원합니다.
원천별 요약의 자동과 지정은 기준 입력에서 관측한 위치 수입니다.
대조표의 위치 키는 문서-시작-끝 순서입니다.
중첩은 대조 검색의 일부 범위가 겹친다는 뜻입니다. 대조는 별도로 검토한 분절 후보입니다.
근거 부족은 원형이나 해당 결합의 추가 자료가 필요한 경우에 사용합니다.

### 자동 승인 원천 대조

`A`는 비교할 기준 체크아웃, `r`은 두 버전에 공통으로 쓸 Full 자료 디렉터리입니다.
`d`는 원천 CSV 디렉터리, `audit`는 과거 감사 TSV 경로입니다. 고정 사전에서 감사 표제어만
추출한 `krdict.json`, `stdict.json`, `opendict.json`은 `cache`에 둡니다.
각 행은 표제어·품사·상태·사전 ID·뜻풀이 배열·활용 배열입니다.
`auto_sources.py`는 같은 표기의 활용·어미를 탐색합니다. 후보에 오른 사실만으로 제품의
자동 승인 여부가 달라지지 않습니다.

`input`은 고정 JSONL 디렉터리입니다. `old`는 구 Full POS 바이너리,
`signed`는 기존 판정과 경로 해시를 담은 TSV, `positions`는 우선 원형의 방식별 위치 TSV,
`evidence`는 기존 프로그램·결합 근거 JSONL 경로입니다. 외부 사전과 판정 자료는 배포하지 않습니다.
새 디렉터리를 지정하고 아래 순서로 실행합니다. 원문이 포함된 출력은 로컬에서만 확인합니다.

```sh
p=tools/release/parity
python3 "$p/auto_sources.py" "$d" "$audit" "$cache"
for probe in approval upgrade cost allocations; do
  python3 "$p/build.py" "$probe" "$A" --output "target/start-$probe"
  python3 "$p/build.py" "$probe"
done
python3 "$p/residual.py" "$audit" "$input" "$r" target/start --upgrade target/start-upgrade
python3 "$p/residual.py" "$audit" "$input" "$r" target/end --upgrade target/upgrade
python3 "$p/auto_review.py" target/start target/end target/start-upgrade target/upgrade "$r" target/replay
python3 "$p/auto_verify.py" target/replay "$signed" "$positions" target/start/documents.jsonl \
  "$evidence" "$r" "$old" "$input/compounds.jsonl" \
  --approval target/start-approval target/approval --upgrade target/start-upgrade target/upgrade
```

단일 원자 질의는 정규화한 한 표제어의 Full POS만 조회합니다. 검수표에서 표기가
중복되면 단독 실험과 동시 실험을 분리하도록 검사를 중단합니다. `positions.jsonl`은
유지까지 포함한 방식별 반환, `evidence.jsonl`은 달라진 위치의 기존 판정과 대조 근거입니다.
`trace.jsonl`의 원천·방식·문서 키로 `before.debug`와 `after.debug`의 실제 핵·소비 범위와
분석 인덱스, 규칙을 연결합니다. `examples.jsonl`은 두 버전의 `predicate_verify.py`에도
전달합니다. `changed.jsonl`은 Precise에서도 검색 가능한 OR 질의 비용 측정용입니다.
`allocations`는 `cost`와 같은 입력을 받으며 별도 실행의 표준 오류에 모드별 할당 횟수와
요청 바이트 합을 출력합니다.

### 독립 보조 용언 검사

비교 보고서의 기준 Full POS 파일을 OLD에 지정합니다. 사전에서 가져온 VX 119개와
고정 질의 993개를 자동·동사·형용사로 컴파일합니다. 네 사전 조합에서 분석과
프로그램 출처를 확인하고 Full POS가 없는 두 조합의 기존 비정형 입력 오류 8건을 검사합니다.

```sh
test "$(shasum -a 256 "$OLD" | cut -d' ' -f1)" = 6bb7d24d2e8f4ccfb7bc152444d8827a16596eb9f91ceedddd32cd27308d91d5
python3 tools/release/parity/build.py origins
target/origins "$OLD" target/resources
```

## 출력별 검색 비용

아래 버전 대조용 입력을 질의순으로 전달합니다. Full 사전과 문형을 미리 읽고
연속된 동일 질의의 매처를 재사용합니다. `new`만 매 행마다 컴파일 시간도 포함합니다.
출력은 Precise 적용 여부, 출력 방식, 전체 일치 수, 합계·p50·p95 나노초 순서입니다.
짝수 표본의 p50은 가운데 두 값 중 큰 값입니다. p95는 누적 비율이 95%에 도달한 첫 값입니다.

```sh
python3 tools/release/parity/build.py cost "$A"
scripts/benchmark-run.sh run --name cost -- "$A/target/cost" "$DA" < "$INPUT"
```

## 버전별 검색 대조

아래 입력에서 판정할 영역을 먼저 골라 같은 JSONL을 두 단계에 사용한다.
Full 설치본의 상세 결과를 UTF-8 위치로 바꾼 뒤 모드별 불일치와 판정 키를 출력한다.

```sh
node tools/release/parity/details.mjs "$CONSUMER/node_modules/@kfind/kfind/node.js" < "$INPUT" > target/details.jsonl
python3 tools/release/parity/review_units.py "$INPUT" < target/details.jsonl > target/units.jsonl
```

`modes`는 각 관측의 검색 모드와 프로필이다. 문서·원문 해시·질의·기대 범위·반환 범위와
해당 반환의 핵·조각·경로·상세 대안·완료 상태가 같을 때만 판정 키를 공유한다.
겹침 대응은 검토 순서를 정한다. 같은 문장 안의 분할과 병합은 상세 결과 전체를 참조해
실제 성분이 일치하는지 확인한다. 입력과 관측의 원문 해시가 다르거나 모드가 누락되면
실행을 실패로 처리한다.

비교할 두 체크아웃을 A와 B, 각 빌드의 검증된 Full 자료 디렉터리를 DA와 DB로
지정합니다. `samples.py`에서 해시를 확인하는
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
보존합니다. 중복 좌표를 한 번만 세고 정확 일치를 고정한 뒤, 끝이 빠른 순서로
겹치는 쌍을 최대한 많이 연결합니다. 끝이 같으면 시작이 빠른 범위가 우선합니다.
`moved`는 두 버전 사이의 이동 쌍, `overlaps`는 정답과 후보 사이의 겹침 쌍입니다.
`unpaired_gold`와 `unpaired_hits`에는 각각 남은 정답과 반환이 들어갑니다.
blind.jsonl은 차이·미완료 쌍과 그룹·품사·양성 여부별 일치 대조군을 포함합니다.
검수자에게는 원문 이용 권한을 확인한 뒤 이 파일만 전달하고 key.jsonl은 분리합니다.
