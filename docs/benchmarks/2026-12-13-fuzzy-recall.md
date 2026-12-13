# Fuzzy Recall의 자연 오류 회수와 원문 경쟁

기준은 `7011f83212f142d42c0a5dd38d8011b35d7a1b7f`, 후보는 `0cb3078df5f3a943e87b6e154e13933e9621067c`다.
기존 Fuzzy와 같은 Smart 표준 검색 뒤에 조사·접속 부사 대안과 세 가지 활용 오류를 확인한다.
KSL에서 목표 어절 6개, 별도 KoLLA에서 2개를 더 찾았다. KSL 문서 재현율은
62.87%다. KoLLA 문서 재현율은 70.21%지만 정밀도는 94.29%다.
두 평가 모두에서 재현율 70%와 정밀도 95%를 함께 만족하는 목표는 남아 있다.

## 단위와 원문

[전체 점수](assets/2026-12-13-recall-quality.tsv)는 각 행에 TP/FP/TN/FN과 P/R/F1(%)을 기록한다.
`off`는 Smart, `exploratory`는 Fuzzy, `high-recall`은 Fuzzy Recall,
`regular-precise`와 `precise`는 각각 두 복구 정책에 구문 검증을 결합한 결과다.
문서는 질의에 대한 반환 유무, 표적 겹침은 [외부 비교](2026-12-12-external-natural-errors.md)의
양성 표적과 한 바이트 이상 겹치는 반환, 표적 어절은 기존 KSL의 시작·끝이 모두 같은 반환이다.
뒤의 두 지표에서 음성 문서에 반환이 있으면 FP다. 전체 범위는 표적과 일치한 위치를 한 번 세고
그 밖의 모든 반환을 FP로 센다. 따라서 같은 표제어의 다른 유효 위치도 비용에 포함된다.
TN은 반환이 없는 음성 질의 수다. 분모가 0인 정밀도는 —로 표시한다.

| 원문 | 정책 | 문서 raw · 보정 동일 | 표적 어절 raw | 표적 어절 보정 |
| --- | --- | --- | --- | --- |
| KSL | off | 16/0/202/186 · 100.00/7.92/14.68 | 2/0/202/200 · 100.00/0.99/1.96 | 4/0/202/198 · 100.00/1.98/3.88 |
| KSL | exploratory | 121/0/202/81 · 100.00/59.90/74.92 | 112/0/202/90 · 100.00/55.45/71.34 | 114/0/202/88 · 100.00/56.44/72.15 |
| KSL | high-recall | 127/0/202/75 · 100.00/62.87/77.20 | 118/0/202/84 · 100.00/58.42/73.75 | 120/0/202/82 · 100.00/59.41/74.53 |
| KoLLA | off | 3/1/46/44 · 75.00/6.38/11.76 | 1/1/46/46 · 50.00/2.13/4.08 | 1/1/46/46 · 50.00/2.13/4.08 |
| KoLLA | exploratory | 31/2/45/16 · 93.94/65.96/77.50 | 29/2/45/18 · 93.55/61.70/74.36 | 29/2/45/18 · 93.55/61.70/74.36 |
| KoLLA | high-recall | 33/2/45/14 · 94.29/70.21/80.49 | 31/2/45/16 · 93.94/65.96/77.50 | 31/2/45/16 · 93.94/65.96/77.50 |

- [고정 KSL](2026-12-11-ksl-independent-natural-errors.md)은 양성 202건, 같은 원문 음성 202건이다.
  지정사 앞 core 4건만 고정 보정했다. 교정문은 Fuzzy 두 정책에서 196건, 보정 후 200건을 찾았다.
  원문 표적 겹침은 118→124건이다. 전체 범위는 112/134→118/140으로 정밀도 83.58→84.29%다.
  [위치별 검토](assets/2026-12-11-ksl-range-review.tsv)를 적용하면 다른 유효 위치 7개,
  core 2개를 합해 121→127개가 유효하다. 부분 10개, 복합어 모호성 2개와 확정 오탐 1개가 남았다.
  음성 대조 FP 0개와 별개다.
- [KoLLA v2](https://zenodo.org/records/15287129)의 [별도 표본](../../tools/morph-compare/recovery/recall_reserve.py)은
  1,418행 중 두 교정자가 합의한 한 자모 철자 변경을 기준으로 뽑은 47문장이다.
  원문당 한 표적과 같은 품사의 대조 질의를 검색 전에 고정했다. 교정은 해당 어절에만 적용했다.
  문자·숫자만 남긴 NFC 원문이 KSL 전 split 또는 기존 KoLLA 41개 레코드와 같은 경우는 0건이다.
  [기존 CSV 매핑](2026-12-11-kolla-document-holdout.md)에서 12자 이상 일치한 29건은 기존 문서 묶음과 겹치며
  나머지 18건의 묶음과 저자 독립성은 확인할 수 없다. 한 자모 오류에 편중된 문장 단위 표본이다.
  1271의 `제일이라고`에 지정한 부사 질의는 품사·범위 해석의 한계가 있다. 검토 보정은 0건이다.
  두 정책 모두 1221의 `적합하다`, 1335의 `정하다` 대조 질의에 오탐이 있었다.
  표적 어절 밖의 위치까지 포함한 원문 정밀도는 29/34→31/36이다.
- canonical과 query-matrix는 test의 명시 품사 검토 3건과 25건을 적용했다.
  제외 행을 빼고 계약상 양·음성 전환을 반영했다. contract-positive인 기존 음성에는 별도 어절 정답이 없어
  해당 문서의 일치를 인정했다. 그 밖의 세트는 검토 0건으로 raw와 보정이 같다.
  두벌식 독립 표본은 양성만 있으므로 정상 문서 오탐률을 추정할 수 없다.

## 최초 누락과 회수

[표적별 추적](assets/2026-12-13-fuzzy-recall.tsv)은 기존 Fuzzy가 놓친 KSL 90개와 KoLLA 18개 전체다.
교정 후에도 계약 또는 어절 경계가 다른 경우와 원문에서 더 짧은 범위가 있는 경우를 분리했다.
나머지는 원문 경쟁만 풀었을 때 전체 범위가 생기는지 대조하고 실제 앵커, 편집 창, 분석 입력과
검증 이벤트를 조회했다. 원문 경로 다섯 자리는 차례로 용언·어미, 검증한 조사 결합, 조사 생략을
허용한 체언, 명시 지정사, 축약 지정사에 대한 ConstraintResolver의 결과다. 0은 해당 경로에서
근거를 찾지 못한 경우다. 기록한 단계는 표적 안의 여러 제안에서 관측한 집합이다.

| KSL 최초 분류 | 기존 누락 | 추가 회수 | 남은 근거 |
| --- | ---: | ---: | --- |
| 원문 경쟁 | 57 | 5 | 일반 명사와 다른 품사를 가를 구문 및 어휘 경계 |
| 표적 앵커 부재 | 7 | 0 | 비공통 어간에서 조사·어미 경계와 결합한 단서 |
| 편집 미제안 | 10 | 0 | 음절 누락·삽입과 어간 내부 복합 편집 |
| 검증 전 차단 | 1 | 0 | 쉬다 활용과 쉽다의 구별 |
| 형태·편집 근거 | 6 | 1 | 어간과 조사·어미 사이의 이동, 불규칙과 보조 용언 |
| 교정 어절 범위 | 4 | 0 | 지정사 앞 core 유지 |
| 원문의 짧은 범위 | 4 | 0 | 표준 분석과 복구 어절의 구별 |
| 교정 계약 누락 | 1 | 0 | 인용 부사의 범위 |

고정 KSL에서 질의 실패, 복구 계획 부재, 독립적인 비용·자원 초과, 좌표 변환만으로 생긴
최초 누락은 확인되지 않았다. 편집 미제안에는 비용상 생성하지 않는 조합도 포함된다.
KoLLA는 경쟁 17건 중 2건을 회수했다. 나머지 한 건은 `바보다고`에서 인용 지정사 편집을
지지하지 못했다. [추가 자료](assets/2026-12-13-recall-auxiliary.tsv)는 Robust 500행,
KSL train/dev/reserve 75행, 자모 10행과 KoLLA pilot 32행의 기존 어절 누락 138건이다.
표적에 걸친 짧은 분석 63건, 경쟁 28건, 검증 전 6건, 제안 부재 10건, 편집 지지 17건,
형태 경로 14건을 구분했다. 이 중 Robust의 `덥었습니다`를 회수했다. 원천 품사만 있는
표본은 정답 교정문을 추정하지 않았다.

## 검증한 경로

- `신팔을·파타를·가울에는·피료를`은 원문 체언에 고유 명사 등재가 있고 일반 명사 등재가 없으며
  교정 일반 명사와 같은 조사 규칙을 끝까지 통과한다. 양쪽의 명사 분석을 구별하고
  교정문 전체와 core가 일치해야 한다. 원문 용언과 지정사 근거를 검사한다.
  실제 인명으로 사용한 `신팔을 만났다`도 `신발`로 반환하므로 이름을 찾는 문서에는 오탐 위험이 있다.
- `그레서`는 KSL 2건, KoLLA 1건에서 양쪽 모두 접속 부사이고 ㅐ·ㅔ만 다르다.
  두 대안은 각각 `alternative.proper-name-particle`과 `alternative.conjunctive-vowel`을
  편집 규칙과 함께 기록한다. 표준 결과가 같은 범위에 있으면 그대로 둔다.
- `만둘습니다`는 어간 앞부분을 보존하고 마지막 중성 변경과 ㄹ 탈락·ㅂ 결합을
  비용 2로 검증한다. 단음절 어간은 모음 변경을 허용하지 않는다. `살습니다`는 비용 1이다.
  교정 core `만듭`에 대응하는 원문은 `만둘습`이다. NFC 바이트로 편집 55..61,
  교정 어절 내 3..6, 원문 core 52..61, token 52..67이다.
- `덥었습니다`처럼 어간을 남긴 규칙형 과거는 사전의 BToWo/BToWa에서만
  `웠/왔`을 만들고 실제 활용과 core를 재검증한다. 일반 성분 격자에서 어간과 어미가
  연결돼도 해당 표제어의 불규칙 활용 여부는 별도로 확인한다. `굽다`처럼 정상 형태가
  겹치면 표준 결과가 우선한다. ㅂ 불규칙 99개 × 두 과거 표지에서 전체 일치 178→198,
  ㄹ 받침 68개의 격식체에서 31→68이었다. 정상 과거·격식체 167개와 규칙 ㅂ
  대조 2개는 모두 일치했다. 합성 대조의 기준은 전체 일치이며 편집 방향을 유일하게
  결정할 수 없는 동형어가 있다.
- `라벨이다다`는 명시 지정사의 어미 끝을 한 번 줄인 뒤 지정사와 앞 체언을 검증한다.
  일치는 `라벨`, 편집은 `다다`, 교정문은 `라벨이다`다. Exact의 어절 끝 조건은 유지한다.
  Markdown `만**둘습**니다`는 token 세 조각, core 두 조각이며 원문 편집은 5..11이다.
  Rust와 Native에서 UTF-8, Node와 WASM에서 보조 평면 문자 뒤의 NFC·NFD UTF-16을 확인했다.
  Precise는 기존 구문 검증을 거친다. 단일 복구는 전체 문서를 후보로 받아 앵커 누락에 의한
  문서 제외를 막는다. 프로그램·앵커·메모리 제한을 구분하며 메모리 초과 시 기존 계획과 한도
  진단을 반환한다.

## 대안 비교

표적 앵커가 없던 7개에서 교정 어절 끝의 조사·어미(에, 으로써, 는, 니까)를 분리하고
남은 부분의 단서 하나 이상이 있는지를 비교했다. KAIST test의 한글 연속 구간 24,651개에서
같은 조건을 만족한 구간 수는 질의별 최소–최대다. 이 표는 후보 수만 측정한다.

| 단서 | 오류 통과 | 일반 원문 후보 |
| --- | ---: | ---: |
| 초성 | 7 | 8,851–19,175 |
| 중성 | 5 | 10,311–20,315 |
| 종성 | 3 | 0–9,478 |
| 연속 NFD 자모 두 개 | 4 | 674–8,322 |
| 내부 음절 | 0 | 2–1,531 |
| 같은 조사·어미 끝 | 5 | 0–1,886 |
| 두벌식 키 길이 차이 1 이내 | 6 | 3,214–9,336 |

초성이나 키 길이만으로는 일반 어절도 많이 통과한다. 어미와 결합한 관측형 앵커를
질의에서 만들고 정규화·편집은 일치한 창에 한정했다. `필가자→필자가`는 내부 전치로
체언이 두 조각이 된다. 현재 Markdown 투영은 표현 기호를 제외하며 문법 성분의 순서 이동을
표현하지 못한다. `음아겡·한구겡`은 받침 이동과 조사 편집의 경계가 모호하다.
`빔밥도`의 음절 누락과 합성어 경쟁, 띄어쓰기와 활용의 동시 편집, 높임 표지 교체는
정상 어절과 구분할 근거가 부족하다.

원문 경쟁 전면 해제는 KSL 171개와 표적 밖 27개를 반환했다. 비용 1의 두 음절 이상 부사에
한정해도 122개와 표적 밖 22개를 반환하며 두 실험 모두 향상·도시·지급·재일·현제 대조 5개가
모두 오탐이었다. 채택한 정책은 이 다섯 대조에서 오탐이 없었다.
관형형과 주격만으로 의존 명사 편집을 허용하면 `본 점이`와 `본 적이`가 바뀌었다.
조사 앞 체언 전치와 두 자모 교체는 경쟁을 보존했을 때 추가 적중이 없었다.
`힘드웁니다`와 `잘르고·불르는`은 기존 경로와 겹쳐 별도 규칙을 추가하지 않았다.

## 추가 자료와 비용

[일반 원문 42개](2026-12-13-original-domains.md)에서 질의 125개를 확인했다.
[기술 교정](../../tools/morph-compare/recovery/natural-corrections-2.tsv)은 한 줄과 전체 문서를 분리했다.
다음 표는 원문 범위 TP/FP/TN/FN · P/R/F1(%)다. 각 칸은 검토 0건으로 raw와 보정이 같다.

| 자료 | Smart | Fuzzy | Fuzzy Recall |
| --- | --- | --- | --- |
| 일반 원문 | 83/1/42/2 · 98.81/97.65/98.22 | 84/1/42/1 · 98.82/98.82/98.82 | 84/1/42/1 · 98.82/98.82/98.82 |
| 학습자 6개 | 2/0/6/4 · 100/33.33/50 | 2/0/6/4 · 100/33.33/50 | 2/0/6/4 · 100/33.33/50 |
| 기술 교정 줄 | 3/0/0/12 · 100/20/33.33 | 14/2/0/1 · 87.50/93.33/90.32 | 15/2/0/0 · 88.24/100/93.75 |
| 기술 문서 | 22/0/0/4 · 100/84.62/91.67 | 25/8/0/1 · 75.76/96.15/84.75 | 26/8/0/0 · 76.47/100/86.67 |
| 주석 | 7/1/0/3 · 87.50/70/77.78 | 10/3/0/0 · 76.92/100/86.96 | 10/3/0/0 · 76.92/100/86.96 |

학습자 표본의 `예쁘`는 관형형 누락, `무도`는 관형사 분절과 모음 교체,
`옆/주변`과 `검토하고/지적하다`는 어휘 선택 차이가 남는다.
[KoLLA 문서 묶음 9건](2026-12-11-kolla-document-holdout.md)의 원문과 음성은
Smart 0/0/9/9 · —/0/0, 두 복구 정책 각각 8/0/9/1 · 100/88.89/94.12였다.
교정문은 모두 9/0/9/0 · 100/100/100이다. 명사 3개를 core로 보정해도 같다.
1066의 `타/다`는 원문 경쟁만 해제하면 회수되며 한 음절 부사의 근거가 부족하다.
두벌식 2,610개에서 전체 어절은 2,218→2,219개다. 추가 1건은 `지화철까지→지하철까지`다.

### 다른 원문의 누락

위키백과 세 편과 [Pro Git](2026-12-03-dubeolsik-key-recovery.md),
[React](2026-12-03-repeated-particle-recovery.md), [Rust 책](2026-12-03-repeated-ending-key-recovery.md)의
교정 전 줄을 검사했다. technical은 es-toolkit, frontend-fundamentals, slash와
[Vue·React](2026-12-12-git-corrections-reserve.md)에서 고정한 15개 원문이다.
Git 변경 전후 줄의 해시와 명시 품사 질의를 사용하고 표적 core 5건을 따로 집계했다.
paired는 기존 합성 대조 27행이다. 표는 어절 단위 TP/FP/TN/FN · P/R/F1(%)다.

| 원문 | 정책 | 검토 | raw | 계약 |
| --- | --- | ---: | --- | --- |
| wiki | off | 0 | 0/0/3/3 · —/0.00/0.00 | 0/0/3/3 · —/0.00/0.00 |
| wiki | 두 복구 정책 각각 | 0 | 2/0/3/1 · 100.00/66.67/80.00 | 2/0/3/1 · 100.00/66.67/80.00 |
| progit | off | 0 | 0/0/0/7 · —/0.00/0.00 | 0/0/0/7 · —/0.00/0.00 |
| progit | 두 복구 정책 각각 | 0 | 7/0/0/0 · 100.00/100.00/100.00 | 7/0/0/0 · 100.00/100.00/100.00 |
| react | off | 0 | 0/0/0/12 · —/0.00/0.00 | 0/0/0/12 · —/0.00/0.00 |
| react | 두 복구 정책 각각 | 0 | 6/0/0/6 · 100.00/50.00/66.67 | 6/0/0/6 · 100.00/50.00/66.67 |
| book | off | 0 | 0/0/0/11 · —/0.00/0.00 | 0/0/0/11 · —/0.00/0.00 |
| book | 두 복구 정책 각각 | 0 | 6/0/0/5 · 100.00/54.55/70.59 | 6/0/0/5 · 100.00/54.55/70.59 |
| technical | off | 5 | 0/0/15/15 · —/0.00/0.00 | 2/0/15/13 · 100.00/13.33/23.53 |
| technical | 두 복구 정책 각각 | 5 | 6/0/15/9 · 100.00/40.00/57.14 | 8/0/15/7 · 100.00/53.33/69.57 |
| paired | off | 0 | 9/0/9/9 · 100.00/50.00/66.67 | 9/0/9/9 · 100.00/50.00/66.67 |
| paired | 두 복구 정책 각각 | 0 | 18/0/9/0 · 100.00/100.00/100.00 | 18/0/9/0 · 100.00/100.00/100.00 |

이 원문들에서 두 복구 정책의 반환은 같았다.

- 원문 경쟁을 해제하면 `애용은·지행·송신자가·서용하면·번수를·그래도·메세지를`을 찾는다.
  실제 명사, 활용형, 부사를 원문 그대로 사용했을 때와 구별할 근거가 필요하다.
- `찿복되었다·지막부터·입니다`는 앵커가 있으나 두 자모 이상 변경, 첫 음절 누락,
  용언 교체를 설명할 편집이 없다. 조사 질의 `로`와 원문 `인`은 표적 앵커가 없다.
- `추가되더라고도·인기인는·반응형값이`는 편집이 해당 연결 어미 또는 복합어 분석을
  지지하지 못했다. `있돋록`은 교정문 `있도록`에서도 지정한 동사 분석이 성립하지 않았다.
- `서로다른·이유압니다·함수에요·않을때·Prop은은·구조화 되어`는 성분 경계와
  전체 어절 범위가 다르다. 표준 범위를 임의로 확장하지 않았다.

표의 비교를 포함해 19개 입력 묶음 7,938행에서 기준과 후보의 기존 Fuzzy가 반환한
범위·core·복구 근거·진단은 같았다. 새 정책에서는 10행에 위치가 하나씩 더 생겼고
계획 한도, 창 거절, 문맥 창 거절 및 공백 자료 누락은 0건이었다. 자료 간 중복이
있어 이 합계를 독립 표본 수로 사용할 수 없다.

### 새 프로세스와 후보 밀도

Apple M1 Max arm64, 32 GiB, macOS 26.6.2, rustc 1.97.0, Node 26.15.0, Python 3.15.3.
예열 1회 후 5회 중앙값/최소/최대다. 비교별 baseline은 기존 Fuzzy이고 candidate는
두 번째 열의 정책이다. KSL 원문·교정 404행과 두벌식 2,610행을 각각 교대 실행했다.
컴파일 p95는 전체 지연에 포함된다.

| 입력 | 비교 | 실행 | 초기화 ms | 건/s | p95 ms | peak RSS B | 컴파일 p95 ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| trace/targets | exploratory | baseline | 62.50/62.01/64.63 | 7792/7659/8038 | 0.4840/0.4496/0.4922 | 69287936/69156864/69566464 | 0.4242/0.4079/0.4531 |
| trace/targets | exploratory | candidate | 63.36/62.89/65.47 | 7957/7634/8073 | 0.4570/0.4554/0.4854 | 69517312/69206016/69599232 | 0.4184/0.4038/0.4204 |
| trace/targets | high-recall | baseline | 63.01/62.60/63.34 | 7800/7785/7883 | 0.4595/0.4435/0.4870 | 69271552/69173248/69599232 | 0.4158/0.4093/0.4682 |
| trace/targets | high-recall | candidate | 62.62/62.14/63.44 | 7882/7700/8094 | 0.4742/0.4605/0.5079 | 69287936/69091328/69861376 | 0.4100/0.4045/0.4239 |
| ind | exploratory | baseline | 62.91/62.70/64.42 | 6309/6241/6359 | 0.4533/0.4246/0.4708 | 83869696/83738624/83902464 | 0.3213/0.3199/0.3246 |
| ind | exploratory | candidate | 62.86/62.09/102.85 | 6291/3723/6394 | 0.4407/0.4187/0.9876 | 83804160/83623936/84148224 | 0.3192/0.3145/0.5767 |
| ind | high-recall | baseline | 62.37/62.05/63.01 | 6334/6152/6372 | 0.4486/0.4323/0.4544 | 83787776/83771392/83935232 | 0.3208/0.3187/0.3252 |
| ind | high-recall | candidate | 62.40/61.85/63.08 | 6365/6339/6400 | 0.4415/0.4257/0.4446 | 83918848/83623936/84000768 | 0.3155/0.3154/0.3183 |

기존 Fuzzy 처리량은 KSL +2.12%, 두벌식 −0.29%, 새 정책은 +1.05%, +0.49%였다.
새 정책의 KSL p95는 +3.20%다. 두벌식 기존 Fuzzy의 한 회는 3,723건/s까지 하락했다.
KSL에서 계획 앵커/프로그램은 50,308/69,094→50,478/69,264,
후보 적중/검증은 1,778/281→1,779/287이다. 두벌식은 각각
361,105/512,331→361,607/512,833과 9,773/10,329→9,773/10,330이다.
기본·보강 용언 903행에서 만든 [질의](assets/release-recovery.rs) 1,515개는
두 정책 모두 상태 Complete, 최대 앵커/프로그램 2,824/2,067→2,826/2,068이다.

`쇼핑배를`을 1·8·64·512회 반복해 전체 core와 token을 검사했다.
512회에서 두 정책 모두 앵커 1,024회와 검증 시도 1,024회 중 1,020회가 검증 재사용이다.
컴파일을 뺀 형태 검색 시간은 1.3899/1.3547/1.5267→1.3630/1.3423/1.4305 ms
(토큰당 중앙값 2.71→2.66 µs), 구문 검증 포함 시 10.0190/9.8892/10.2429→9.9965/9.8824/10.1052 ms다.
후보 탐색과 형태 검증은 호출 수를 분리했다. 각 단계의 독립 CPU 시간은 측정하지 않았다.

### 고정 릴리스 비교

v2.0.0(`90f3e9eddd128d8988fc5d6e4c8312522baec91c`)와 후보를 같은 KSL 404행으로 비교했다.
원문 전체 어절은 v2.0.0 Fuzzy에서 raw 109/0/202/93 · 100/53.96/70.10,
지정사 4건 검토 후 111/0/202/91 · 100/54.95/70.93이다. 전체 반환은 131건이었다.
새 정책의 처리량은 당시 릴리스 대비 +2.30%, p95는 +0.63%다.

| 실행 | 초기화 ms | 건/s | p95 ms | peak RSS B | 컴파일 p95 ms |
| --- | --- | --- | --- | --- | --- |
| v2.0.0 | 64.08/63.12/64.43 | 7361/7222/7458 | 0.4952/0.4659/0.5286 | 69713920/69566464/69844992 | 0.4342/0.4289/0.4719 |
| 후보 | 64.27/63.46/64.93 | 7530/7286/7591 | 0.4983/0.4614/0.5138 | 69746688/69648384/69910528 | 0.4218/0.4161/0.4677 |

`npm pack @kfind/kfind@2.0.0`의 assets와 후보 자료의 사전과 보강 용언은 동일하다.
성분 자료는 `cmp -l`에서 53번째 바이트인 패키지 버전만 다르다. v2.0.0 파일의
SHA-256은 `fb094e7244de83f88f76c1fa9e58491866048bb9d91c1ec6e1663c5c1e5bf1e4`다.
양쪽 로더가 상대 버전을 거절하므로 각 패키지의 헤더와 동일한 내용의 자료로 비교했다.
아래 빌드 순서에서 과거 빌드 경로는 `target/release20`, 리소스는 그 아래 `data`다.

```sh
scripts/benchmark-run.sh run --name recall-release -- node docs/benchmarks/assets/recovery-throughput.mjs target/release20/release/morph-benchmark-runner target/release/morph-benchmark-runner target/trace/targets.jsonl target/release20/data high-recall target/resources
```

### 대용량 Native CLI

KAIST test 문장을 반복하고 MiB마다 `신발을 신팔을`을 넣었다. 단일 스레드 raw JSON,
`n:신발` 한 질의다. 기존 Fuzzy는 모든 출력 행의 해시가 기준과 같았다.
추가 위치는 블록마다 core 10..16, token 10..19로 확인했다.
같은 행에 일치가 늘어서 행 수는 같다. 수치는 중앙값/최소/최대다.

| MiB와 실행 | 첫 행 ms | 전체 ms | peak RSS B | 행 수 |
| --- | --- | --- | --- | --- |
| 1024 target/base/release/kfind --fuzzy | 50.67/49.76/51.85 | 4549.22/4391.98/4627.07 | 68403200/68321280/68534272 | 29696 |
| 1024 target/release/kfind --fuzzy | 52.22/49.95/54.06 | 4551.79/4418.22/4642.97 | 68304896/68239360/68452352 | 29696 |
| 1024 target/release/kfind --fuzzy-recall | 51.85/51.21/52.28 | 4600.85/4399.39/4671.25 | 68386816/68321280/68648960 | 29696 |
| 100 target/base/release/kfind --fuzzy | 49.71/49.16/51.27 | 476.85/474.67/482.91 | 68288512/68255744/68452352 | 2900 |
| 100 target/release/kfind --fuzzy | 50.40/49.66/50.56 | 474.52/469.85/480.13 | 68304896/68255744/68452352 | 2900 |
| 100 target/release/kfind --fuzzy-recall | 50.19/49.71/50.69 | 474.74/473.64/483.52 | 68452352/68337664/68599808 | 2900 |

전체 시간 중앙값은 기존 Fuzzy에서 −0.49%/+0.06%, 새 정책에서 −0.44%/+1.13%다.
1 GiB 새 정책의 첫 행은 +2.33%다. 지정사와 ㅂ 과거를 더하기 전 `e2f5ead2e`에서는
1 GiB 5,051.65→5,436.48 ms(+7.62%, 후보 4,612.86–7,120.46 ms)였다.
동일한 기기에서도 편차가 커 작은 차이의 방향은 확정하기 어렵다. 다른 질의, 장문 한 줄,
Markdown과 WASM의 대용량 성능은 이 결과로 추정할 수 없다.

## v2.1.0 버전 반영 후 기준선

`77fc870197e7c7eaaaaffcdb401c14c939da7302`의 검색 소스는 위 기준과 같다.
새로 생성한 성분 파일(SHA-256 `814fbc730d18c196ca32a4010309cf7012de75061a06ce31d5491b82bb76e1f4`)은
후보가 사용한 자료와 51·53번째 버전 바이트만 다르다. 이 기준에서도 기존 Fuzzy의
7,938행 전체 범위·근거·진단과 대용량 출력 해시가 후보의 기존 정책과 일치했다.
동일한 예열·표본 수로 기준선의 전용 리소스를 사용했다. 처리량 중앙값은 KSL에서
기존 정책 +0.75%, 새 정책 +1.44%, 두벌식에서 각각 +0.70%, +2.05%다.
새 정책 KSL의 p95는 −4.23%, 1 GiB 총 시간은 −0.25%로 측정 범위가 겹친다.

| 입력 | 비교 | 실행 | 초기화 ms | 건/s | p95 ms | peak RSS B | 컴파일 p95 ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| trace/targets | exploratory | baseline | 61.81/61.22/62.34 | 7770/7732/7951 | 0.4632/0.4464/0.4962 | 69451776/69353472/69664768 | 0.4207/0.4124/0.4400 |
| trace/targets | exploratory | candidate | 61.66/61.30/62.08 | 7828/7763/8165 | 0.4600/0.4520/0.4829 | 69386240/68943872/69910528 | 0.4163/0.4070/0.4352 |
| trace/targets | high-recall | baseline | 61.46/61.11/61.88 | 7925/7843/8039 | 0.4723/0.4525/0.5041 | 69091328/69009408/69353472 | 0.4191/0.4106/0.4473 |
| trace/targets | high-recall | candidate | 61.46/61.16/61.93 | 8039/7822/8063 | 0.4523/0.4487/0.4772 | 69419008/69222400/69599232 | 0.4118/0.4104/0.4242 |
| ind | exploratory | baseline | 61.62/61.35/64.07 | 6286/6051/6337 | 0.4540/0.4385/0.4737 | 83804160/83542016/84099072 | 0.3243/0.3210/0.3426 |
| ind | exploratory | candidate | 61.89/61.59/62.77 | 6330/6315/6348 | 0.4431/0.4274/0.4485 | 83722240/83492864/84049920 | 0.3189/0.3169/0.3194 |
| ind | high-recall | baseline | 62.76/61.58/63.31 | 6145/5257/6360 | 0.4586/0.4276/0.5170 | 83804160/83755008/84049920 | 0.3285/0.3208/0.3315 |
| ind | high-recall | candidate | 61.94/61.88/63.16 | 6271/6118/6364 | 0.4453/0.4317/0.4686 | 83968000/83623936/84066304 | 0.3225/0.3175/0.3249 |

| MiB와 실행 | 첫 행 ms | 전체 ms | peak RSS B | 행 수 |
| --- | --- | --- | --- | --- |
| 1024 target/base21/release/kfind --fuzzy | 50.66/49.39/52.23 | 4412.36/4383.97/4571.83 | 68370432/68239360/68485120 | 29696 |
| 1024 target/release/kfind --fuzzy | 50.26/49.88/52.78 | 4404.71/4373.34/4464.52 | 68304896/68255744/68386816 | 29696 |
| 1024 target/release/kfind --fuzzy-recall | 50.60/50.03/52.24 | 4401.40/4392.35/4445.34 | 68435968/68337664/68534272 | 29696 |
| 100 target/base21/release/kfind --fuzzy | 49.35/48.97/50.38 | 476.55/475.65/476.69 | 68272128/68255744/68435968 | 2900 |
| 100 target/release/kfind --fuzzy | 49.89/48.96/51.38 | 474.86/470.25/480.10 | 68321280/68239360/68354048 | 2900 |
| 100 target/release/kfind --fuzzy-recall | 49.85/49.31/50.80 | 473.13/471.94/479.55 | 68583424/68354048/68616192 | 2900 |

기준 빌드의 `CARGO_TARGET_DIR`은 `$PWD/target/base21`이다. 위와 같은 자료 이름으로
`scripts/build-component-resource.sh target/resources21`의 결과와 사전·보강 용언을 준비한다.

```sh
for m in exploratory high-recall; do for i in target/trace/targets target/ind;do
scripts/benchmark-run.sh run --name recall-21 -- node $assets/recovery-throughput.mjs "$b" "$c" "$i.jsonl" target/resources21 $m target/resources >"$i.$m.perf21";done; done
scripts/benchmark-run.sh run --name large-21 -- node $assets/recall-large.mjs target/base21/release/kfind target/release/kfind target/resources target/benchmark/corpora/ko_kaist-ud-test.conllu target/large.txt target/resources21 >target/large21.jsonl
```

## 재현

[고정 자료와 생성 순서](2026-12-11-ksl-independent-natural-errors.md#재현),
[두벌식](2026-12-03-dubeolsik-key-recovery.md), [기술 교정](2026-12-03-independent-orthography-pilot.md)을 사용한다.
두 revision에서 각각 `CARGO_TARGET_DIR`을 기준은 `$PWD/target/base`, 후보는
`$PWD/target`으로 두고 빌드한다. `target/resources`의 lexicon.bin, predicates.enriched.tsv,
morphology-component-compact.kfc 순서로 SHA-256은 아래와 같다.

```text
83dbefd455b04d9e8a00e059f34711ec6e31cfb9dcf4f48a72f27c12654a94d0
c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03
73bc5c8312e2b61b931db9c23f0f0fe64dfa128ac849930d828521d637f5b77f
```

KSL 추적, KoLLA 별도 원문·교정, 두벌식, KAIST test의 SHA-256이다.

```text
c180f81c27245220a978ef3df1bf83c6259f814dbeddfbd2498d99fe2c9b4a83
2a26c8f663c66aa164c56520f5376fe0dfaf45be75c156f7fa949d2f28c26d58
e1dbc6017617117273bcfc2700fa5c93bd6dda319a097af1fd4da4406bf30b58
c4e932679402c0ddb5837e78ee84db5b3920cd0950e2a3570685ba0337b63ae1
fd94dc89afb01d1f7f340a46d567e0f27ae6903a70d7b6f650b49f7427f83b97
```

```sh
cargo build --release --locked --manifest-path tools/morph-compare/runner/Cargo.toml --bin morph-benchmark-runner
cargo build --release --locked -p kfind-cli --bin kfind --features robust,contextual-evidence
export KFIND_FULL_POS_LEXICON=$PWD/target/resources/lexicon.bin
export KFIND_ENRICHED_PREDICATES=$PWD/target/resources/predicates.enriched.tsv
export KFIND_COMPONENT_RESOURCE=$PWD/target/resources/morphology-component-compact.kfc
b=target/base/release/morph-benchmark-runner
c=target/release/morph-benchmark-runner
k=tools/morph-compare/recovery
f=target/benchmark/fixtures
assets=docs/benchmarks/assets
python3 $k/ksl_independent_natural_errors.py target/ksl $f target/kolla.m2 --scan target/base/release/kfind target/resources --policy fuzzy --policy smart >target/base.jsonl
python3 $k/ksl_recovery_trace.py target/ksl $f target/kolla.m2 $b target/resources target/trace --cli-observations target/base.jsonl
node $assets/recovery-policy.mjs $b target/resources target/trace
for v in original corrected; do
  python3 $k/ksl_workflow_fixture.py target/ksl $f target/kolla.m2 "$v" >"target/$v.jsonl"
  python3 $k/recall_reserve.py target/ksl target/kolla.m2 "$v" >"target/reserve-$v.jsonl"
done
python3 $k/dubeolsik_cases.py --libhangul "$PWD/target/libhangul.dylib" --seeds $k/dubeolsik-independent-2.tsv --output target/ind.jsonl
for i in target/original target/corrected target/reserve-original target/reserve-corrected target/ind $f/canonical $f/robust $f/query-matrix; do
  $b robustness full-pos exploratory "$i.jsonl" "$i.reference.json"
  for m in off exploratory high-recall; do
    $c robustness full-pos "$m" "$i.jsonl" "$i.$m.json"
  done
done
for v in score documents comment-documents; do
  node $k/natural-corrections-2.mjs target/release/kfind target/resources "$v" --fuzzy-recall
done
node $k/original-domains.mjs | node $k/independent-standard-morphology.mjs target/release/kfind target/resources - --fuzzy-recall | node $k/score-original-domains.mjs
for mode in exploratory high-recall; do
 for i in target/trace/targets target/ind; do scripts/benchmark-run.sh run --name recall-perf -- node $assets/recovery-throughput.mjs "$b" "$c" "$i.jsonl" target/resources $mode > "$i.$mode.perf"; done
 scripts/benchmark-run.sh run --name recall-density -- node $assets/recovery-density.mjs $c target/resources $mode >target/$mode.density
done
scripts/benchmark-run.sh run --name recall-large -- node $assets/recall-large.mjs target/base/release/kfind target/release/kfind target/resources target/benchmark/corpora/ko_kaist-ud-test.conllu target/large.txt >target/large.jsonl
```
