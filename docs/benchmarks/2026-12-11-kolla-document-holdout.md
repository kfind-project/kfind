# KoLLA 문서 묶음 자연 오류 대조

[KoLLA v2.0](https://zenodo.org/records/15287129)의 두 교정자가 같은 표적으로 합의한
한 자모 철자 오류를 사용했습니다. `.m2`의 1,418개 레코드에서 철자 수정 합의 448개,
한 어절의 한 자모 변경 222개를 확인했습니다. 배포 CSV의 원문으로 문서 묶음 `set`
26개를 확인하고 이전 KoLLA fixture와 겹치는 묶음을 제외했습니다. KSL r2.18의
train·dev·test 및 이전 KoLLA 예제와 정규화한 원문도 대조했습니다. 문장 일치와 묶음
매핑을 확인한 나머지에서 묶음별 한 건씩 9개를 선정했습니다. 이 자료로 확인할 수
있는 분리 단위는 문장과 문서 묶음입니다.

질의, 대조 질의, 원래 표적 및 core 경계를 커밋 `1602633c`에서 고정했습니다.
각 원문과 교정문에서 정답 byte 범위를 비교했습니다. 품사 계약은 명사 세 건의
core와 나머지 여섯 건의 token입니다. Raw 점수는 전체 표적 어절을 사용합니다.
대조 질의의 반환을 FP로, 양성 질의의 별도 반환은 표적 밖 범위로 셉니다.
[고정 사례](../../tools/morph-compare/recovery/kolla-document-holdout.tsv)

## 검색 결과

기준 `733e0746bfb505650a79d592af35d14affcfc264`과 긴 문형 후보
`735314f1`은 108개 실행의 모든 core·token 범위를 동일하게 반환했습니다.
고정 경계와 전체 범위 점수는 같은 수치를 기록했고 계약 보정 검토는 0건입니다.
전체 교정문은 네 정책에서 TP/FP/TN/FN 9/0/9/0, precision·recall·F1 100%입니다.
[정답과 반환 바이트 범위](assets/2026-12-11-kolla-document-holdout.jsonl)

| 구분 | 정책 | Raw·계약 TP/FP/TN/FN | Raw·계약 P/R/F1 % |
| --- | --- | ---: | ---: |
| 전체 | Smart·Precise | 0/0/9/9 | —/0/0 |
| 전체 | Fuzzy·Fuzzy+Precise | 8/0/9/1 | 100/88.89/94.12 |
| 명사 | Smart·Precise | 0/0/3/3 | —/0/0 |
| 명사 | Fuzzy·Fuzzy+Precise | 3/0/3/0 | 100/100/100 |
| 부사 | Smart·Precise | 0/0/5/5 | —/0/0 |
| 부사 | Fuzzy·Fuzzy+Precise | 4/0/5/1 | 100/80.00/88.89 |
| 용언 | Smart·Precise | 0/0/1/1 | —/0/0 |
| 용언 | Fuzzy·Fuzzy+Precise | 1/0/1/0 | 100/100/100 |

원문 Fuzzy에서 빠진 표적은 `adv:다`의 `타`입니다. 모든 원문, 교정문 및 대조
질의의 표적 밖 반환은 0개였습니다. 이 소규모 표본은 한국어 학습자의 문서 묶음을
대상으로 합니다.

## 재현

KoLLA의 M2와 FB·FI·HB·HI CSV를 내려받아 CSV를 `kolla-FB.csv` 형식으로 둡니다.
스크립트가 원문 체크섬, 묶음 소속, KSL 원문 중복, 두 교정자 합의와 고정한 표적을
검사합니다. Native release를 `contextual-evidence`로 빌드하고 통합 감사와 같은
리소스를 사용합니다. 원시 기록 SHA-256은 `9f5c08dfcb4044b7b9f74291b5adb7c31abe37d2204362c0f5f31a6f8cc344b8`입니다.

```sh
python3 tools/morph-compare/recovery/kolla_document_holdout.py \
  KFIND RESOURCE_DIR KOLLA.m2 KOLLA_CSV_DIR KSL_R2_18_DIR
```
