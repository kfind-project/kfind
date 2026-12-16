# Smart 동사 경계의 원문 평가

기준은 cb5f3fdda88b4af12ac67990f245bac23fdd9ea6이다. #1740의 제품과 동일하다.
기존 [경계 감사](../../../../docs/benchmarks/2026-12-17-grammar-boundaries.md)의
보존된 target/boundary, target/precision, target/grammar를 읽는다.
실행 위치는 저장소 루트다. 생성 파일과 비공개 원문은 target/path-review에 둔다.

```sh
d=tools/morph-compare/predicates
export PYTHONPATH=$d/grammar:$d/precision:$d/boundary
shasum -a 256 -c $d/boundary/sha256.txt
shasum -a 256 -c $d/boundary/reserve-sha256.txt
python3 $d/paths/restore.py
python3 $d/paths/losses.py
python3 $d/paths/freeze_inputs.py
python3 $d/paths/seal_inputs.py
```

restore.py는 이전 부록 없이 cases.tsv와 2차 판정, 실제 반환, 예비군 양쪽 표본을
대조한다. keys.tsv의 문서·구간·질의·시작·끝·모드가 고유 키다.
1,030행의 SHA-256은 e37da63e232be2d5bc70225fe458ea215abedb765354cdfdc8839860502ec52f다.
losses.py는 81,346개 단순 삭제를 출처·경계·기존 경로별로 나눠
loss-cb5f/ 시드로 순위를 정한다. 2,615개 표본의 포함 확률은 n/N, 가중치는 N/n이다.
sample 열은 추출 여부다. 직접 판정은 별도 원장에서 관리한다.

## 평가 동결

위키책·위키인용집·위키낱말사전 덤프의 SHA-256은 순서대로 다음과 같다.

```text
8338058bece0b339f24dc5b9d4cced0e7e368ef6f63b126f4a97187fc64d0920
8788ac35a2fd0e14c11e6507e05d2f6df5a016a3be17f12bef4e447da11da947
58eb9863fdae82ba601deac359a2c567167271dfd0fb9730457c7302d344f11f
```

기존 문서 ID와 한글 중복 키를 제외하고 paths-cb5f/와 문서 ID의 해시로 분할한다.
freeze_inputs.py는 사용한 문서와 남은 문서의 줄 수를 구분한 뒤 길이, 공백·출력 가능 문자,
마크업, 한글 비율, 인용 종결 표현, 중복 키의 순서로 처음 탈락한 사유를 센다.
seal_inputs.py는 서술 정밀도 분할에서 종결 조건으로 제외한 수를 기록한다.
각 출처의 문서 소진과 필터별 감소를 확인하려면 두 명령의 출력을 함께 사용한다.
위키책의 서술 종결 문장 26개, 위키인용집의 구어체 후보 11개, 사전 38,286개를
각각 평가한다. 인용은 실제 대화의 대리 표본이며 중복 키로 걸러지지 않는 변형은
남을 수 있다. 마지막 단계는 비공개 manual.tsv의 doc, part, surface, yes, no 열을
사용한다. 직접 선주석한 양성과 음성은 각각 6·3·3개다.

| 파일 | SHA-256 |
|---|---|
| inputs.tsv | 92651e240211cab2b0205881ea6ae4cbb857993ebe92413175ea7f9801bc24ff |
| gold.tsv | a88753b601c0ad6d5a6afdba4bdf8ca4e69f65a8d125f78af0f9c31bd4820c26 |
| queries.tsv 1,021개 | 2e308cde56068afd607df6b77c87d3af55ec2aecf7b1eed09d8f026f86c4b087 |

구현 동결 후 각 출처에 grammar/sample.py의 grammar-1302644/ 순위를 적용한다.
빌드별 최대 2,000개 합집합을 가림 검토한다. V와 H의 합을 전체로 나눈
보수적 정밀도 목표는 출처별 90%다. 완료분은 M과 U를 분모에서 뺀다.
원형별 평균과 관측 수, Wilson 95% 구간, 문서 단위 쌍별 2,000회 재표집
차이 구간을 구분한다. 선주석에서 틀린 범위는 FP와 FN으로 함께 센다.
결과를 열고 수정한 경우 해당 분할은 회귀군으로 옮긴다.

## 음성 대조군 검토

음성은 양성과 별개로 선정한다. 같은 원문 위치에서 가능한 어간·활용·성분과
해당 분석에 필요한 조건이 충돌하는 지점을 기록한다. 표기 유사만으로 고른 쌍은
문법 경로의 검증 분모에서 분리한다. 질의 계획에 앵커가 없으면 활용 생성 단계의
대조인지, 관련 근거가 없는지 구분한다. 앵커가 있어도 뒤의 검증기 실행은 별도 확인한다.
원래 정답과 점수는 보존한다.

```sh
python3 $d/paths/competition.py target/path-start/release/kfind target/pred-data
python3 $d/paths/controls.py
```

competition.tsv는 원장별 키와 앵커, 원래 정답, 보존된 결과를 연결한다.
controls.tsv는 원문 대조쌍을 구성 근거별로 묶는다. 두 파일의 분류는 독립적이다.
수기 표의 음성 중 표기 유사 8건은 문법 검증에서 제외한다. 피며·익는다는
파생형 생성 대조로 구분한다. 떠서·지은은 각각 떨-어서와 지-ㄴ이 요구하는
활용을 대조한다. 원래 12개 양성은 별도로 유지한다.

## 사전과 원문 결과의 대조

기준 질의 계획을 추출한 뒤 다음 명령으로 사전 후보와 반환 근거를 연결한다.
MeCab 자료는 target/mecab-ko-dic-2.1.1-20180720의 VV·VA·VX CSV를 사용한다.

```sh
python3 $d/paths/crosscheck.py
python3 $d/paths/trace_controls.py "$END" target/pred-data
python3 $d/paths/reconcile.py "$END"
python3 -m unittest discover -s $d/paths
```

crosscheck.tsv는 원문 음성 및 수기 대조, 사전 활용 후보와 고정 검사의 원장별 키를
보존한다. candidate-evidence.tsv의 번호는 candidate 키에서 첫 슬래시 앞의 수다.
전체어·선행 원형·연결형·후행 원형을 모두 일치시켜 population.tsv와 같은 방식으로
id를 계산한다. original은 초기 판정, reclassified는 재분류와 추가 판정이다.
reading은 가림 판정, verdict와 rationale은 precision/ledger.tsv에 기록한 최종 판정과
근거다. 판정이 바뀐 행은 report에 보고서 경로도 기록한다. 대안의 부모와 판정은
같은 순서로 나열한다. label은 관계 판정이며 승인 출처와 활성 여부는 approval,
active_explicit에 기록한다. fixedInputs는 개별 입력의 기대 범위다. 미연결 중 이 세
열에 근거가 있는 관계는 별도로 집계한다. mecabStem은 단일 어간 표기와 일치하는 사전 품사다. 문장 분석과 다르며
빈칸만으로 파생·활용이나 결합 가능성을 판단할 수 없다.

trace-controls.tsv는 원문 음성과 모든 후보 관계의 활용 입력에서 반환한 범위와
경로를 기록한다. 원문은 위치와 겹치는 결과를 검사하며 기존 합성어 카드는 원래
채점 단위인 문장 전체를 사용한다. 관계 불성립은 특정 합성 분석에 대한 판정이므로
같은 범위에 있는 피동·활용·보조 용언 경로는 따로 검토한다.

reconcile.py는 target/compound-audit/run1의 records.tsv, decisions.tsv, sources.json과
target/generalization/review.tsv를 사용한다. relations.tsv의 prior는 이전 후보 심사,
screening은 기계 검사이고 state는 관계 판정에 연결하지 못한 행의 과거 근거까지
구분한다. target/boundary/independent의 natural.tsv와 outside.tsv에서 분절을 복원해
audit1335/independent-results.tsv와 연결한다. generalization/reserve.tsv의 확정 입력도
independent-check.tsv에 함께 기록한다. linked는 네 성분이 모두 맞는지 나타낸다.
독립 입력 기대값이 관계 판정과 반대이면 state에 충돌을 표시하고 label은 유지한다.
paths와 actual은 표제어·연결 어미 고·과거형 순서다. 사전 항목과 원문을
포함한 산출물은 로컬에 보존한다. sources.sha256에는 입력과 결과의 해시를 기록한다.
