# 자연 원문 검색 평가

저장소 루트에서 실행한다. 원문과 검수표, 개별 관측은 `target`에 둔다.
[출처](sources.json)의 URL은 Git revision을 포함한다. 파일을 처음 가져올 때와
재사용할 때 SHA-256을 대조한다. Python 3.13과 Node 26, Rust 1.97,
JDK 24 환경에서 다음 명령으로 평가한다.

## 명사 위치별 검토 후보

문서마다 `id`, `text`를 담은 JSON 한 줄을 `python3 tools/morph-compare/natural/positions.py`의
표준 입력으로 전달한다. v2는 명사 대조쌍 양쪽의 모든 출현을 문서·질의별로 묶고
명사와 어절의 UTF-8 반열린 범위를 기록한다. `candidate`는 독립 표기 또는 검토 대상
조사 결합, `allomorph`는 받침 조건 불일치, `review`는 내부 출현 또는 그 밖의 결합이다.
검수자는 같은 질의의 모든 위치를 검토해 정답을 결정한다. 표준 오류에 표시하는
`overlap`은 같은 입력에서 기존 생성기도 선택한 문서·명사 쌍의 수다.
입력 행의 선택 필드 `nouns`에 추가 명사를 문자열 배열로 지정할 수 있다.
분해된 현대 한글도 음절로 합쳐 찾고 원문 바이트 위치를 반환한다.
`review_only_pairs`는 모든 위치가 검토 대상인 쌍으로 표준 출력에 그대로 남는다.
`extra_occurrences`는 기본 목록 밖의 명사별 출현 수이고 `no_occurrences`는
어느 명사도 찾지 못한 입력 행 수다. 후보 통계와 검수한 정답의 채점은 분리한다.

## 독립 질의 검수

추가 원문은 `python3 tools/morph-compare/natural/reserve.py target/reserve 과거1.jsonl 과거2.jsonl`
형태로 동결한다. 과거 파일에는 사용한 문서와 교정문, 질의를 포함한다.
출처 순서와 원문 순서를 유지하고 기존 문서 ID, 정규화 중복과 5글자 묶음의
자카드 유사도 0.8 이상을 제외한다. 원문 캐시 위치는 `--cache`로 지정한다.
각 영역에서 최대 2,000쌍을 선택하고 입력과 정답 후보의 해시를 `manifest.json`에 기록한다.
`blind.jsonl`의 문장 전체를 먼저 읽고, `key.jsonl`의 자동 후보와 별개로
같은 어휘의 활용·준말·다른 출현 및 허용 분석을 표시한다. `보고`가 있어도
`봐도`나 `본`이 같은 문장에 더 있을 수 있다. 작성자·어휘 계열 분리와
표준 표기 판정은 검수 단계에서 확인한다.

비공개 입력은 로컬 전용 디렉터리에 둔다. 아래 예제는 절차 확인용이며 독립 점수에서 제외한다.

```sh
t=tools/morph-compare/natural/independent.py
d=$(mktemp -d)
python3 "$t" example --output "$d/author.json"
python3 "$t" collect "$d/author.json" --output "$d/blind.json"
python3 "$t" freeze "$d/author.json" tools/morph-compare/natural/example-review.json --output "$d/gold.json"
python3 "$t" observe "$d/gold.json" --output "$d/observed.json"
python3 "$t" score "$d/gold.json" "$d/observed.json" --seed 220 --output "$d/report.json"
```

실자료는 별도 비공개 경로에서 `python3 "$t" template --output "$private/author.json"`으로
다섯 장르별 20개 입력란을 만든다. 익명 작성자 ID를 사용하고 작성자가 직접 확인한
필드만 채운다. 수집 전 빈 행은 별도 양식에 남기고 실제 제출분을 새 배열로 저장한다.
한 행은 질의·문서 한 쌍이다. 모드와 문서가 달라도 같은 질의는 한 번 센다.
출처, 이용 조건, 판본, 원문 UTF-8 SHA-256, 문서와 유사 문서 그룹, 장르, 작성자,
검색 의도, 질의 변형 그룹, 모드를 기록한다. gold는 문서 시작 기준 UTF-8 반열린 구간
전체이며 alternatives는 허용할 전체 구간 목록들의 배열이다. 음성은 빈 배열과 근거를 쓴다.
exhaustive는 해당 문서 전체 검토를 뜻한다. natural과 challenge를 분리한다.
final은 결과를 보지 않은 사람 작성자의 비노출 자료로 한정한다. 공개 예제와 문서 ID,
작성자, 유사 문서 그룹, 질의 변형 그룹 또는 정규화한 질의가 겹치면 거절한다.
노출 시 기존 동결본과
점수를 보존하고 새 수집본에 exposure 이력과 dev 구분을 넣는다.
collect와 freeze에 같은 `--history 경로`를 반복해 노출된 작업 원문과 교정 전후
자료를 추가한다. 각 JSONL 행의 text를 기존 이력과 함께 중복·근접 중복 검사한다.
고정 자연 원문에는 자체 검토 541쌍의 출처도 포함된다.

이용이 허용된 별도 검수자에게 blind.json만 전달한다. 검수자는 각 행에 reviewer, human,
blind, gold, alternatives, reason을 채운다. 신원과 노출 여부는 수집 담당자가 확인한다.
미제출·불일치는 합의 전까지 보류한다. freeze 직후 SHA-256을 기록하고 이후에만 엔진을
실행한다. 합의한 각 ID의 전체 spans와 complete, incomplete, unsupported 중 하나를
example-results.json 형식으로 제공한다. 출력은 검토된 쌍 기준이며 전체 코퍼스 재현율로
외삽하지 않는다. 문서 그룹을 복원 추출한 1,000회 쌍 성공률 구간의 기본 seed는 220이다.
observe는 아래의 natural-search 실행기와 사전 환경 변수를 사용한다. 합의한 행만
모드별로 실행하며 scope 기본값은 raw, derived 기본값은 false다. 미지원과 미완료는
전체 성공에서 실패로 계산하고 문서와 범위 혼동행렬은 완료된 관측으로 계산한다.

## 자료 생성과 검수

```sh
t=tools/morph-compare
n=$t/natural
cargo build --locked -p kfind-testkit --bin regression-sources
python3.13 -m venv target/venv
py=target/venv/bin/python
"$py" "$n/freeze.py"
"$py" "$n/gold.py"
"$py" "$n/audit.py"
"$py" "$n/review.py" target/blind.tsv
python3 -m unittest discover -s "$n"
```

`freeze.py`는 파일 순서대로 각 출처의 표적과 대조어를 선택한다. 명사 뒤의 조사는
받침에 맞는 형태만 후보로 삼는다. 예를 들어 ‘음악가’의 ‘가’는 ‘음악’의 주격 조사로
쓸 수 없다. 구 질의의 두 번째 명사에도 같은 조건을 적용한다. 기술 문서는 파일마다
처음 조건을 만족한 Markdown 줄이나 노트북 셀의 줄을 택하며 Python 주석을 먼저
확인한다. 위치는 Markdown의 1부터 시작하는 줄 번호 또는 0부터 시작하는 셀/줄이다.
뉴스는 URL로 묶고 NLI는 원문 전제만 사용한다. 리뷰는 원래 ID를 사용한다.
10–350자 안에서 전자우편·URL·긴 숫자열·연락처 표지 등을 거른다.
개인의 신원과 민감 정보에 대한 수동 검수 전에는 원문을 공유하지 않는다.

추가 영화평 검증 표본은 위 자료와 이력 대조를 마친 뒤
`python3.13 tools/morph-compare/natural/diversity.py`로 만든다.
원문·교정문을 함께 고정하고 아래의 Rust 실행 파일과 자원을 준비한 뒤
`python3.13 tools/morph-compare/natural/diversity_score.py`로 평가한다.
결과는 `target/diversity-{정책}.json`에 기록한다. 자동 표지의 검수 상태는
`pending`이다. 품사·오류군·구문별 표본이 서로 겹치므로 합산할 때는
`original/all`을 사용한다.

[KLUE](https://github.com/KLUE-benchmark/KLUE)는 CC BY-SA 4.0에 따라
저자와 변경 사항을 표시하고 가공 자료를 배포할 때 같은 조건을 적용한다.
[TensorFlow 번역](https://github.com/tensorflow/docs-l10n)은 Apache-2.0의
라이선스·저작권·변경 고지와 각 문서의 별도 표시를 따른다.
[NSMC](https://github.com/e9t/nsmc)는 CC0 1.0이고 작성자 표기는 manifest에 둔다.
중복 검사 전용 자료는 [UD manifest](../sources.json), [KSL](../recovery/ksl_fixture.py),
[기존 발췌](../recovery/original-domains.mjs), [긴 원문](../recovery/long-originals.mjs)에
있는 원천 조건을 따른다.

### Gold JSONL

한 행은 한 판본이다. `document`는 출처 파일과 원본 식별자의 조합이고
`location`은 레코드 또는 줄, `text`와 `sha256`은 실제 검색 입력과 그 해시다.
`version`은 original 또는 corrected, `scope`는 raw, markdown 또는 comment다.
`genre`, `split`, `error`와 교정 전후 범위 및 근거인 `edit`를 함께 보관한다.
삽입은 원문에서 길이 0이다. 모든 좌표는 해당 판본의 UTF-8 반열린 구간이다.

- `cases[]`의 `query_id`는 유형과 질의 문자열을 결합한다. `query`, `kind`,
  `derived`, 문서 적중 `expected`, 근거 `reason`, 검수 상태 `review`를 기록한다.
- `gold[]`는 모든 정답이다. 각 항목의 `span`은 전체 일치, `fragments`는 물리적
  조각이며 빈 배열은 연속 범위다. `atoms[]`에는 `core`, `token`과 허용하는
  [표제어, 품사] 쌍의 배열 `analysis`를 넣는다. 예를 들어 ‘집을’의 ‘집’은
  `[{"span":[0,6],"fragments":[],"atoms":[{"core":[0,3],"token":[0,6],"analysis":[["집","noun"]]}]}]`이다.
- `adjusted`는 같은 형식의 계약 정답이며 `contract_reason`으로 근거를 남긴다.
  판정이 열린 행은 uncertain으로 구분한다. pending은 미검수 자동 정답으로 집계한다.

검수자는 검색 실행 전에 별도 환경에서 TSV의 JSON 문자열 `text`를 읽고
`review`에 reviewed, `reason`에 근거, `gold`에 위 배열을 입력한다. 음성은
`[]`를 쓴다. 판단을 유보할 때는 uncertain과 근거를 쓴다.
`"$py" "$n/review.py" target/blind.tsv --compare`는 누락·중복·원문 변경과
범위 오류를 검사하고 차이가 있는 ID를 출력한다. 검수표는 고정 자료와 별도로 보관한다.
`audit.py`는 과거 원문과의 중복을 검사하고 조사 이형태, 접미사 경쟁 및 Markdown
경계의 검토 대상을 `target/label-risks.jsonl`에 기록한다.

`python3.13 tools/morph-compare/natural/self_review.py`는 고정 자료의 위험 신호
541쌍에 대한 자체 검토표를 `target/natural-self-review.jsonl`에 만든다.
원문·질의·자동 정답·제안 범위·검토 근거를 담고 독립 검수는 pending으로 둔다.
독립 검수자는 제안과 관측을 보기 전에 위의 빈 검수표를 작성한다.
`score.py --self-review`는 제안 범위를 정답으로 사용해 `natural-self-report.json`을
만든다. 기본 실행의 정답과 보고서는 원래대로 보존한다. 두 판본에서 계약 보정은
각각 선택한 정답의 adjusted가 있는 행에만 적용한다.

공개 후에는 이 묶음을 회귀 자료로 분류한다. 후속 모델과 Fuzzy 개발에는 검증용
리뷰 및 공개한 재현 ID를 제공한다. 다음 최종 평가는 새 출처·문서 계열을 확보하고
기존 묶음까지 중복 검사에 포함한다. 작성자 식별이 가능한 경우 같은 작성자를 한
split에 두고, 검수와 체크섬 확정까지 질의·정답을 모델 개발자에게 공개하지 않는다.

## 검색과 집계

```sh
"$py" -m pip install --no-deps kiwipiepy_model==0.25.0 mecab-ko-dic==1.0.0
"$py" -m pip install --only-binary=:all: kiwipiepy==0.25.1 mecab-ko==1.0.3 numpy==2.5.5 tqdm==4.70.1
bash "$t/workflows/setup.sh" nori
cargo build --locked --release --manifest-path "$t/external/lindera-runner/Cargo.toml"
cargo build --locked --release --manifest-path "$t/runner/Cargo.toml" --bin search-workload --bin natural-search
scripts/build-full-pos.sh target/full
scripts/build-component-resource.sh target/component
export KFIND_FULL_POS_LEXICON="$PWD/target/full/lexicon.bin"
export KFIND_COMPONENT_RESOURCE="$PWD/target/component/morphology-component-compact.kfc"
export KFIND_ENRICHED_PREDICATES="$PWD/data/enriched/predicates.tsv"
scripts/benchmark-run.sh run --name natural-search -- target/venv/bin/python tools/morph-compare/natural/observe.py
"$py" "$n/score.py"
scripts/benchmark-run.sh run --name natural-cost -- target/venv/bin/python tools/morph-compare/workflows/run.py --output target/natural-cost --level quick --runs 5 --repeat 1000 --backend native-smart-untagged --backend kiwi-scan --backend kiwi-sqlite --backend mecab-ko-scan --backend lindera-scan --backend nori-lucene --native tools/morph-compare/runner/target/release/search-workload --lindera tools/morph-compare/external/lindera-runner/target/release/lindera-benchmark-runner --nori target/benchmark/nori --corpus-source target/gold.jsonl --size 8192 --size 131072 --query noun --query predicate --query absent
"$py" "$t/workflows/compare.py" target/natural-cost/report.json
"$py" "$n/snapshot.py"
```

`observe.py smart`처럼 이름을 지정하면 해당 구현만 실행한다. 한 프로세스에서
자료를 초기화하고 Native는 질의마다 컴파일한다. Kiwi, MeCab-ko, Lindera는 판본마다
한 번 분석하고 Nori는 전체 판본을 한 번 색인한다. 개별 관측은 gold 해시,
구현, 0부터 시작하는 판본·질의 순번, 반환값의 배열이다. 미지원은 null이다.
`score.py`는 전체 구현의 관측을 확인하고 `target/natural-report.json`에
`reports.smart.panels["genre/news"]`와 같은 장르별 결과를 쓴다.
`snapshot.py`는 검토 0건인 이번 측정의 요약 JSON과 SVG를 생성한다.

문서 적중은 반환 유무, 범위는 좌표의 일대일 정확 일치로 센다. 범위 TN은 음성
질의에서 빈 반환 한 건이다. exact와 overlap은 기대 범위 중 정확히 맞춘 비율과
한 바이트 이상 겹친 비율이다. 부분 일치에는 최대 이분 매칭을 적용한다.
success는 누락·추가·미완료가 모두 없는 질의 비율이다. analysis는 기대 atom 중
core와 허용 분석이 함께 맞은 비율이다. error_retrieval은 원문 오류 표적의 정확한
검색 비율이며 recovery와 edit는 복구 표시가 있는 반환 및 실제 편집 좌표를 채점한다.
micro는 전체 건수를 더해 계산한다. macro는 질의 ID별 문서 지표가 정의되는
질의만 동일 가중으로 평균하고 각 분모를 남긴다. 미지원과 미판정은 별도 집계한다.
검증 미완료는 현재까지의 반환을 보존하며 성공에서 제외한다.

## 신규 검토 자료

Python 3.11 이상에서 아래 순서로 실행한다. `history`에는 이전 평가의 원문·교정문을
담은 JSONL 파일을 사용 순서대로 전달한다. 각 실행은 새 디렉터리에 원문과 질의
(`blind.jsonl`), 자동 판정 후보(`key.jsonl`), 사용 이력과 출력 해시(`manifest.json`)를 쓴다.

```bash
n=tools/morph-compare/natural
history=(target/gold.jsonl target/diversity.jsonl)
python3 "$n/reserve.py" target/reserve "${history[@]}"
history+=(target/reserve/blind.jsonl)
python3 "$n/panel.py" source target/source "${history[@]}"
history+=(target/source/blind.jsonl)
swiftc "$n/roundtrip.swift" -o target/roundtrip
python3 "$n/panel.py" pdf target/pdf "${history[@]}"
history+=(target/pdf/blind.jsonl)
python3 "$n/panel.py" spacing target/spacing "${history[@]}"
```

예시의 이력 파일 목록은 실행한 평가에 맞춰 확장한다. 이전 문서 ID와 정규화한
문장, 문자 5개 단위 집합의 Jaccard 유사도 0.8 이상을 제외한다. 같은 저자,
출처, 표제어와 어휘 계열은 겹칠 수 있다. KLUE의 GUID는 문장 쌍 단위이고
원래 게시물 전체의 식별자는 아니다. 문학은 작품, 번역 문서는 PO 파일,
리뷰는 리뷰 ID, 뉴스는 기사 URL을 기준으로 묶는다.

원문은 Python 문서 한국어 번역, Typerlude의 한국어 고전 작품, KLUE STS·NLI,
NSMC와 YNAT에서 가져온다. 주소와 SHA256은 `panel.py`와 `sources.json`에 있다.
조사·어미와 대조 어휘를 이용해 만든 정답 후보는 검토 대기 상태다.
검토자는 검색 결과와 자동 판정 후보를 가린 상태에서 문장 전체의 표기, 질의에
맞는 모든 UTF-8 반열림 범위, 성분과 품사, 경쟁 분석 및 유보 사유를 기록한다.
원문과 교정문을 별도로 판정하고 판정 파일의 해시를 고정한 뒤 결과와 결합한다.

PDF 시험은 macOS AppKit으로 제목을 좁은 지면에 조판하고 PDFKit으로 추출한다.
공백을 제외한 문자 순서가 같고 어절 경계가 달라진 쌍만 남긴다. 시스템 글꼴과
운영체제에 따라 줄바꿈이 달라질 수 있다. 조판 실험의 오류율과 실제 배포 문서의
오류율은 구분한다. 비표준 입력과 PDF 판본은 교정문과 같은 표적을 공유하므로
두 판본을 합쳐 독립 표본 수를 계산하지 않는다.
