# 내장 용언 자동 판정과 활용형 검색

기준 fb65685d7, 제품 a5539bf46, 평가기 921c7cd8f. macOS arm64, Rust 1.97.0,
Python 3.13, Node 26.15, rg 16.0.0에서 로컬로 측정했다.

## 선정

core 93행·80표제어에서 `없다`를 삭제한 이력은 `git log -G '^없다' -- data/lexicon/predicates.tsv`에서
찾지 못했다. 미등록 자동 질의의 마지막 Literal 처리에서 최초 누락이 생긴다.
`--explain query`에서 `없다`의 NFC·NFD 프로그램 2개가 형용사 프로그램 62개로
바뀌며, 기존 `allows_present_adnominal_neun`이 `없는`을 만든다.
[국립국어원 답변](https://www.korean.go.kr/front/onlineQna/onlineQnaView.do?mn_id=90&pageIndex=1&qna_seq=337227&searchCondition=&searchKeyword=)에 따라
새 자동 형용사 분석은 현재 관형형에 `-는`을 쓴다. 독립 기본형 `없다`의
`없은`을 생성하지 않는다. 복합어 용례와 동사 `있다`의 `있은`은 구분한다.

[검토표](assets/embedded-predicates/selection.tsv)는 [국립국어원 자료](../../data/enriched/NOTICE.md)
CC BY-SA 2.0 KR과 UD 2.18 [Kaist](https://github.com/UniversalDependencies/UD_Korean-Kaist/tree/r2.18) dev,
[KSL](https://github.com/UniversalDependencies/UD_Korean-KSL/tree/r2.18) train의
주석 집계(CC BY-SA 4.0)다. 국립국어원 두 사전에 ID가 있고 한 음절 어간의 규칙 대조,
혼합 규칙, core 중복 또는 직접 `-는` 진단이 있는 51표제어 53쌍을 검토했다.
`import_nikl.py@4`의 REPORT.tsv SHA-256은
`2cf4bff3b70c5ebc98936238065c325567ec8c9c484e3ddf4fb83650a09d78f9`이다.

UD 어절 첫 형태소의 표제어·품사와 어미열을 사용했다. 오기 표지가 있는 어절,
기본형과 파생형은 활용 집계에서 뺐다. 어간이 그대로인 진단형에서 기준 CLI가
Literal만 생성하면 해당 활용의 누락으로 집계했다. 문서별 중복을 제거하고
Kaist 문서 ID 9개와 KSL 그룹 1,172개에서 누락 비율을 각각 구해 산술평균했다.
동점은 누락 출처 수, 활용형 수 내림차순, 표제어·품사 오름차순이다.
사용자 질의 빈도는 측정하지 않았다.

| 기본형 | 품사 | 누락 문서 Kaist / KSL | 활용형 수 |
| --- | --- | ---: | ---: |
| 없다 | VA | 8 / 207 | 11 |
| 뽑다 | VV | 2 / 3 | 5 |
| 쏟다 | VV | 2 / 1 | 4 |
| 씹다 | VV | 1 / 4 | 4 |
| 씻다 | VV | 1 / 3 | 2 |

기존 분석 15쌍, 두 출처의 활용 근거 부족 19쌍, 품사·활용 경합 14쌍을 보류했다.
`있다`에는 부사와 VV·VA·VX가 경합한다. `없다`는 두 사전이 직접 지지한
VA 관형형만 자동 품사의 근거로 삼았다. F의 VV·VX와 R의 부사형은 원래 조회에서 유지한다.
`많다`의 관련 부사와 `읽다`의 피동 관계는 규칙 대조나 관형형 진단에 해당하지 않는다.
적격 5쌍을 고정해 0개와 비교했다. core 등록은 명시 품사·외부 조회에 관여하고
수동 불규칙 승격 조건도 충족하지 않는다. 기존 TSV 전체를 파싱할 때 항목을 더 만드는
대신 미등록 자동 질의의 마지막 분기에서 정적 표를 조회한다. 갱신 시 검토표의
채택 행과 코드·출처 고지·회귀를 함께 대조한다.

## 원문과 회귀

선정 자료의 단일 어간 문장과 유보한 [GSD train](https://github.com/UniversalDependencies/UD_Korean-GSD/tree/r2.18)
(CC BY-SA 4.0)에서 문장 중복을 제거했다. 어절 전체 UTF-8 범위와 같은 문장에
어간이 없는 대조 질의 하나를 짝지었다. 각 행의 문서·범위 결과가 같다.
어려운 음성의 기존 판정 5건을 제외하면 계약 검토 0건으로 raw와 contract-adjusted가 동일하다.
행렬 순서는 TP/FP/FN/TN, 지표 순서는 P/R/F1(%)이다. 분모가 0이면 –로 표시한다.

| E Smart | 기준 행렬 · 지표 | 후보 행렬 · 지표 | 전체 성공 전후 |
| --- | --- | --- | --- |
| Kaist | 0/0/73/73 · –/0/0 | 73/0/0/73 · 100/100/100 | 73→146 |
| KSL | 0/0/258/258 · –/0/0 | 258/0/0/258 · 100/100/100 | 258→516 |
| GSD | 0/0/84/84 · –/0/0 | 84/0/0/84 · 100/100/100 | 84→168 |

양성 표제어 macro F1도 각각 0→100%다. GSD에서 없다 77, 뽑다 4, 씹다 3개를
회수했다. 쏟다·씻다의 유보 표본은 0개다. 부재 대조군은 동형어 판별력을 측정하지
않는다. 주석을 이용한 공개 원문 검증이며 독립 사람 검수는 0건이다.

[자연 원문](2026-12-14-natural.md)의 12,058쌍은 E·FR 각각 36,174개 관측이
전후 바이트 단위로 같았다. E Fuzzy·Recall은 형태 atom이 없는 5개 질의
516쌍씩 미지원으로 전체 성공에서 실패 처리했다. 미완료는 0개다. 행렬은 완료분,
macro는 문서 F1이 정의된 질의의 평균이다. KSL·어려운 음성은 명시 품사 FR로
[반복 절차](2026-12-15-followup-integration.md)를 적용해 시간 외 결과가 모두 같았다.
범위 TN은 양쪽 모두 빈 쌍 수다.

| 입력 | 문서 행렬 · 지표 | 범위 행렬 · 지표 | 전체 성공 | macro F1 (수) |
| --- | --- | --- | ---: | ---: |
| E Smart | 6597/0/451/5010 · 100.000/93.601/96.695 | 6937/6/457/5010 · 99.914/93.819/96.771 | 11601 | 99.246 (635) |
| E Fuzzy·Recall 각각 | 6528/0/4/5010 · 100.000/99.939/99.969 | 6868/8/10/5010 · 99.884/99.855/99.869 | 11530 | 99.977 (630) |
| FR Smart | 6794/0/254/5010 · 100.000/96.396/98.165 | 7134/6/260/5010 · 99.916/96.484/98.170 | 11798 | 99.872 (635) |
| FR Fuzzy·Recall 각각 | 7044/0/4/5010 · 100.000/99.943/99.972 | 7384/7/10/5010 · 99.905/99.865/99.885 | 12047 | 99.977 (635) |
| KSL 원문 off | 16/0/186/202 · 100.000/7.921/14.679 | 2/18/200/202 · 10.000/0.990/1.802 | – | – |
| KSL 원문 exploratory | 126/0/76/202 · 100.000/62.376/76.829 | 117/22/85/202 · 84.173/57.921/68.622 | – | – |
| KSL 원문 high-recall | 129/0/73/202 · 100.000/63.861/77.946 | 120/22/82/202 · 84.507/59.406/69.767 | – | – |
| KSL 교정 off | 200/0/2/202 · 100.000/99.010/99.502 | 195/15/7/202 · 92.857/96.535/94.660 | – | – |
| KSL 교정 탐색·회수 각각 | 201/0/1/202 · 100.000/99.505/99.752 | 196/15/6/202 · 92.891/97.030/94.915 | – | – |
| 어려운 음성 세 모드 각각 raw | 0/12/0/33 · 0.000/–/0.000 | 0/13/0/33 · 0.000/–/0.000 | 33 | – |
| 어려운 음성 세 모드 각각 계약 | 5/7/0/33 · 41.667/100.000/58.824 | 별도 범위 정답 없음 | 38 | – |

어려운 음성은 원본 `contract_expected`가 참인 5개 문서 모두 한 곳씩 반환했다.
KSL의 위 두 열은 문서 유무와 반환 범위 전체를 별도로 센 값이다.
[기존 표적 기준](2026-12-15-integrated.md#원래-정답과-계약-판정)으로도
원문은 2·117·120/202, 교정문은 195·196·196/202, 음성 반환은 각각 0/202로 같았다.

자동 품사 gold 926건의 raw 차이 11건과 기존 [경쟁 분석 검토](2026-12-01-competition-proof-residual.tsv)를
유지했다. UD 5,833개 검사에서 raw 차이 680개, 계약 차이 656개가 기록과 일치했다.

## 사전과 작업 재생

성분 사전을 고정했다. E에서 `없다`의 첫 행 token 27..33은 유지되고 core는
27..30, 둘째 행 `없는`의 core/token은 10..13/10..16이다. 같은 파일과 분리 파일에서
동일하다. F는 VV·VA·VX, R은 VA 표면형과 일반 보완, FR은 표면형과 Full POS
세 분석으로 `없는`을 찾았다. `없이`는 R·FR에서만 일반·파생 모두 찾았다.
Chrome 159.0.8154.59에서 npm tarball을 Vite 8.1.4로 묶어 Playwright로 확인했다.
Exact의 이모지 뒤 NFC·NFD, Markdown, Rust 주석의 UTF-16 범위는 각각
3..5, 3..9, 5..7, 6..8이었다. 매처 재사용 시 네 원문 모두 후보 계획을 통과했다.
Minimal의 외부 사전 요청은 0회, Standard는 Full POS와 enriched 각 1회였다.
사전 파일을 제외한 Node Minimal도 Smart·Exact·Broad에서 두 형태를 찾았다.
성분이 필요한 Smart `이다`는 Node에서 MissingSearchResource, CLI에서 종료 코드 2였다.
명시 품사·인용과 사용자 사전 추가 및 교체, 미등록어, 식별자와 인라인 코드,
NFC·NFD 대조에서 기존 token 손실은 0이었다. 관계없는·값없는·수없는의 내부는
Any에서만 추가됐다. `--literal`은 첫 행만 반환했다.

[고정 재생](2026-12-15-operation-rounds.md)의 같은 인자에서 후보 실행 파일과
revision, 출력 경로만 바꿨다. 예열 1회 뒤 5회 중앙값이다. 시간은 도구/사본 포함 ms다.

| 과제 | A 기준→후보 실행 | B 기준→후보 실행 | B 첫 성공→재시도 후 | B 비대상 행 |
| --- | --- | --- | --- | ---: |
| 기존 | 223.37/368.01→271.36/434.79 | 418.23/553.62→461.12/595.28 | 양쪽 25→30 | 29 |
| 신규 | 237.98/379.04→265.90/402.27 | 476.62/617.50→518.16/657.22 | 23→29, 24→30 | 82 |

A는 양쪽 모두 60/60이다. B의 C3·C4·C5·C6·threads 첫 결과는 모두 0행이며
rg 재시도 결과는 1·2·2·1·3행이다. 신규 재시도는 V2–V5·H3·H4 여섯 건이다.
H1–H5의 첫 결과 1·36·0·0·1행에서 마지막만 2행으로 늘었다.
H3·H4는 재시도로 1·15행을 찾았다. 비대상은 각각 0·35·0·14·1행,
다중 파일은 12행이다. H5는 재시도 없이 hashmaps2.rs 30행 37..43을 찾았다.
사용자 사전과 data-dir 인자를 뺀 실행도 같은 두 행을 찾았다(KFIND_DATA_DIR 지정).
기존 편집은 A·B 13/13, 신규 정확 편집은 A 30/30, B 29→30/30이었다.
두 번째 재생에서 A도 느려져 시간 차이를 전부 검색 변경에 귀속할 수 없다.

## 비용과 재현

| 산출물 | 기준 원본 / gzip | 후보 원본 / gzip | 원본 / gzip 증감률 |
| --- | ---: | ---: | ---: |
| Native | 15639824 / 4812386 | 15639904 / 4813260 | +0.001% / +0.018% |
| WASM | 4068959 / 1404149 | 4069252 / 1404466 | +0.007% / +0.023% |
| npm tgz | 15078574 / 14014242 | 15079950 / 14015731 | +0.009% / +0.011% |

기본 release strip 설정, Python gzip 레벨 9·mtime 0이다. [재측정 중앙값/최소/최대](assets/embedded-predicates/cost.txt)는
예열 1회 후 새 프로세스 순서를 교대해 12회 측정했다. Rust 열은 초기화 µs,
없다·걷다·제품다·인용 각각 250회 컴파일 p50/95/99 ns, RSS KiB다.
CLI 열은 두 행 입력의 프로세스 ms, RSS KiB, 행 수다. Node는 엔진 생성,
Exact 컴파일 포함 첫 검색, 준비된 매처 200회 p50/95/99 ms, RSS KiB, 적중 수다.
밀집은 `없는 과일은 없다. ` 128회다. 마지막 KSL 표는 기준·후보 각각 예열 1회 뒤
5회 초기화 ms, cases/s, p95 ms이며 중간 행은 문서 행렬과 범위 TP/FP/FN이다.

`없다`의 CLI Broad는 형태 질의가 되어 선택적 성분 37,321,433바이트를 읽는다.
첫 측정 10.61→27.63ms, 재측정 9.73→26.32ms, 최대 RSS 10,352→47,344 KiB다.
Minimal은 9.23→9.29ms다. Node Minimal은 첫 검색 17.83→22.27ms,
재검색 8.0→17.2µs, 밀집 0.217→1.330ms(128→256건)다. Standard 첫 검색은
65.78→65.49ms다. 미변경 질의의 초기화·검색 중앙값과 RSS 중앙값은 5% 이내였다.

```sh
cargo build --locked --release -p kfind-cli --features robust,contextual-evidence
cargo build --locked --release --manifest-path tools/morph-compare/runner/Cargo.toml --bins
npm --prefix packages/kfind run build
(cd packages/kfind && npm pack --silent --pack-destination ../../target)
export KFIND_DATA_DIR=$PWD/target/p12-data
export KFIND_COMPONENT_RESOURCE=$KFIND_DATA_DIR/morphology-component-compact.kfc
export KFIND_FULL_POS_LEXICON=$KFIND_DATA_DIR/lexicon.bin
export KFIND_ENRICHED_PREDICATES=$KFIND_DATA_DIR/predicates.enriched.tsv
t=tools/morph-compare
p=$t/natural/predicate_coverage.py
python3.13 "$p" target/ep/base/kfind | cmp - docs/benchmarks/assets/embedded-predicates/selection.tsv
for g in kaist-ud-dev ksl-ud-train gsd-ud-train; do
  python3.13 "$p" "$t/runner/target/release/natural-search" --validate "$g"
done
```

기준 CLI는 fb65685d7에서 빌드해 target/ep/base에 둔다. 기준 평가기는 같은 revision에
921c7cd8f의 natural-search.rs를 사용한다. target/corpora의 UD 2.18 원본과
추출기 입력 해시는 스크립트에 고정했다. 검토표를 두 번 생성한 SHA-256은
`2c4658e20586743c2e405d111338e3ef3ab8c0bca7d5fca1c335b97e1990969d`로 같았다.
