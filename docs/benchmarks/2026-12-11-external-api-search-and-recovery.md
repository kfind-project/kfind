# 공개 API 저장소의 검색과 실제 교정

성능은 기준 `2fd53537`과 구조 후보 `140bbe6a`, 복구는 같은 기준과
`ea5c7bdd`를 비교했습니다. Native release와 리소스는
[구조 검색 대조](2026-12-11-structured-third-pass.md)와 동일합니다.

## TypeScript 소스와 한국어 API 문서

MIT 라이선스의 [es-toolkit 저장소](https://github.com/toss/es-toolkit/tree/0c2a18579dc6a0410a05c2192d6b17331a5d237c)
에서 `src`의 TypeScript 1,571개(3,222,533바이트), `docs/ko`의
Markdown 685개(1,302,721바이트)를 Git archive로 추출했습니다.
새 CLI 프로세스로 예열 1회 후 5회 교대했습니다. 이 수치는 예열된 파일
캐시에서의 첫 질의 전 과정으로, 초기화, 경로 순회, 읽기, 검색, 출력을
포함합니다. 상세 해시와 종료 상태는 모든 모드와 스레드 수에서 일치했습니다.

| 입력·질의 | Auto 상세 출력 줄 | 1스레드 중앙값 ms | 4스레드 중앙값 ms |
| --- | ---: | ---: | ---: |
| Markdown · `v:직렬화하다` | 18 | 82.18→81.24 | 65.04→64.83 |
| Markdown · `n:배열` | 1,947 | 124.61→120.28 | 80.15→79.64 |
| TypeScript · `lit:JSON.stringify` | 4 | 64.20→64.07 | 54.47→54.74 |
| TypeScript · `lit:undefined` | 2,372 | 64.81→65.49 | 54.00→54.35 |

TypeScript의 Literal 두 질의는 원문을 탐색합니다. Markdown 두 질의는
한국어 형태 검색과 표시 텍스트 해석을 포함합니다.
[입력 체크섬과 세 모드의 개별 실행](assets/2026-12-11-external-api-throughput.jsonl)

## 독립 교정 표본과 범위

실제 Git 교정 이력에서 서로 다른 문서 4개, 원문 작성자 4명, 교정 작성자
4명의 사례를 사용했습니다. 원문 작성자는 교정 직전 행의 Git blame으로
확인했습니다. KSL·KoLLA 원문 18,784개를 정규화하여 대조한 결과 중복은
0건이었습니다. 정답 위치, 질의와 UTF-8 체크섬은 `5820e123`에 먼저
고정했습니다. 3개는 API 설명, 1개는 문서의 실제 코드 예제 주석입니다.
문서 본문은 출처 저장소의 판본에서 읽습니다.
[교정 이력 1](https://github.com/toss/es-toolkit/commit/100fe97ddbeec0729ebaf4f426b42406d242308e) ·
[교정 이력 2](https://github.com/toss/es-toolkit/commit/a08c9fed9b0f803a3b0e0025fa75dd41196da967) ·
[교정 이력 3](https://github.com/toss/es-toolkit/commit/b70649d0d3d04c98b84181819a1d29afe71eb49a) ·
[교정 이력 4](https://github.com/toss/es-toolkit/commit/07ca421d0a533e6b26e8ac78e7138ed0f00ad038)

| 정책·입력, 두 빌드 공통 | Raw·계약 TP/FP/TN/FN | Raw·계약 P/R/F1 % |
| --- | ---: | ---: |
| Smart 원문 | 1/0/4/3 | 100/25/40 |
| Fuzzy 원문 | 3/0/4/1 | 100/75/85.71 |
| Smart·Fuzzy 교정문 | 4/0/4/0 | 100/100/100 |

계약 검토는 0건입니다. 양성 질의의 표적 밖 반환은 0개였습니다.
`함수에요`는 계약의 core인 `함수`로 표준 검색에서도 적중합니다.
`지막부터`는 Fuzzy 누락이며 교정문의 `마지막부터`는 적중합니다.
이 표본의 Fuzzy 정확 재현율은 두 빌드에서 같습니다.
[고정 정답](../../tools/morph-compare/recovery/es-toolkit-natural-errors.jsonl) ·
[전체 반환](assets/2026-12-11-es-toolkit-natural-errors.jsonl)

## 기존 독립 평가와 요청 사례

기존 작성자 분리 KSL 21건의 315개 실행에서 표시 범위와 진단이 일치했습니다.
Fuzzy와 Fuzzy+Precise의 원문 Raw·계약 TP/FP/TN/FN은 14/0/21/7,
P/R/F1은 100/66.67/80.00%입니다. 교정문은 18/0/21/3과
100/85.71/92.31%입니다. 계약 검토는 0건입니다.

`제는`, `아프트`, `주면의`와 KoLLA의 `adv:다`에 대한 `타`는 후보
모두 표적 앵커와 교정 편집을 찾았습니다. 네 건 모두 원문 어휘 경쟁에서
차단됐습니다. 원문 경쟁만 해제하면 네 건을 전부 회수하고, 교정 창의
경쟁만 해제하면 적중은 0건입니다. `제`나 `타`처럼 같은 형태가
다른 실제 어휘로 쓰이므로 문맥 없이 원문 경쟁을 제거하면 반환 계약이
넓어집니다.
[요청 사례의 단계와 범위](assets/2026-12-11-natural-recovery-focal-competing.json)

## 재현

```sh
KFIND_BENCH_ROOTS=docs/ko KFIND_BENCH_EXTENSIONS=md KFIND_BENCH_QUERIES=v:직렬화하다,n:배열 \
  node docs/benchmarks/assets/structured-repository.mjs BASE CANDIDATE RESOURCES CHECKOUT
KFIND_BENCH_ROOTS=src KFIND_BENCH_EXTENSIONS=ts KFIND_BENCH_QUERIES=lit:JSON.stringify,lit:undefined \
  node docs/benchmarks/assets/structured-repository.mjs BASE CANDIDATE RESOURCES CHECKOUT
node tools/morph-compare/recovery/es-toolkit-natural-errors.mjs KFIND RESOURCES CHECKOUT
```
