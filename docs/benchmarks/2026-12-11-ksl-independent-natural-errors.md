# KSL 독립 자연 오류 202건

[UD Korean-KSL r2.18](https://github.com/UniversalDependencies/UD_Korean-KSL/tree/r2.18)의
학습자 작문을 사용했습니다. 원문의 `Typo=Yes` 표시에서 문맥의 교정 표기와 질의 품사를
검토한 뒤 필자당 한 문장과 한 어절을 선정했습니다. Train 195건과 dev 7건이며,
모두 다른 필자 묶음입니다. 해당 코퍼스는 [CC BY-SA 4.0](https://universaldependencies.org/treebanks/ko_ksl/index.html)입니다.
이전 KSL 회귀·보류 표본 및 고정 fixture와 필자·정규화 문장을, 기존 KoLLA 평가와
정규화 문장을 대조했습니다. 이번 평가에서는 같은 문장과 같은 필자의 반복을 제거했습니다.

검색 실행 전에 `aaeb6b5099a947c6c4fcc1bbbaa51d68431f5092`에서 표적, 교정문,
양성·음성 질의와 범위를 고정했습니다. 명사 99건, 부사 26건, 동사 37건, 형용사
32건, 대명사 5건, 관형사 2건, 수사 1건입니다. 각 문장에 해당 품사의 별도 어휘를
음성 질의로 배정했습니다. 이 음성군은 비슷한 형태의 경쟁 어휘를 전수 주석한 자료보다
범위가 좁습니다.
[고정 표적](../../tools/morph-compare/recovery/ksl-independent-natural-errors.tsv)

원본 범위는 표적 어절 전체입니다. 지정사가 붙은 명사에서 체언을 검색하는 4건은
고정한 체언 core도 비교했습니다. 음성 질의에 반환이 있으면 FP로 계산하고, 양성
질의의 표적 밖 추가 범위는 별도로 집계했습니다.

## 원문에서의 정확한 범위

기준 `f7a54478fdf00c05ca6b104698a58f973dde08dd`와 후보 `5f9c3143`의
Native release에서 [통합 감사의 리소스](2026-12-11-integrated-stability-audit.md#대용량과-산출물)를
사용했습니다. Raw 입력 모드의 개별 문장 질의를 비교했습니다.

| 정책·빌드 | Raw TP/FP/TN/FN | Raw P/R/F1 % | 계약 TP/FP/TN/FN | 계약 P/R/F1 % |
| --- | ---: | ---: | ---: | ---: |
| Smart·Precise, 두 빌드 | 2/0/202/200 | 100/0.99/1.96 | 4/0/202/198 | 100/1.98/3.88 |
| Fuzzy·Fuzzy+Precise, 기준 | 94/1/201/108 | 98.95/46.53/63.30 | 96/1/201/106 | 98.97/47.52/64.21 |
| Fuzzy·Fuzzy+Precise, 후보 | 99/1/201/103 | 99.00/49.01/65.56 | 101/1/201/101 | 99.02/50.00/66.45 |

원문의 Fuzzy는 기존 전체 범위를 유지하면서 5개를 더 찾았습니다. Fuzzy 양성 질의의
표적 밖 범위는 두 빌드에서 Raw 22개, 계약 20개였습니다. 음성 오탐 1건은 두 빌드에
공통입니다. 범위와 음성 질의를 합친 지표는 한국어 학습자 작문에서의 측정입니다.

## 교정문 대조

교정문에서는 두 빌드의 반환 범위가 일치했습니다. 원문과 교정문의 차이는 복구 경로에서
회수할 수 있는 범위를 판단하는 근거입니다.

| 정책 | Raw TP/FP/TN/FN | Raw P/R/F1 % | 계약 TP/FP/TN/FN | 계약 P/R/F1 % |
| --- | ---: | ---: | ---: | ---: |
| Smart·Precise | 195/0/202/7 | 100/96.53/98.24 | 199/0/202/3 | 100/98.51/99.25 |
| Fuzzy·Fuzzy+Precise | 196/1/201/6 | 99.49/97.03/98.25 | 200/1/201/2 | 99.50/99.01/99.26 |

## 재현

[원천 고정 fixture](2026-12-11-integrated-stability-audit.md#고정-품질-기준선)와
[KoLLA v2](2026-12-11-kolla-document-holdout.md#재현)의 M2를 준비합니다.
각 실행은 원문, 교정문과 음성 대조군 202개씩을 네 정책으로 실행해 2,424줄을 기록합니다.
고정 TSV의 SHA-256은 `70446f3a7f5958b2f8c0a383652aa260a7dcabde8f5e57eab5f06706dff7ac46`입니다.

```sh
python3 tools/morph-compare/recovery/ksl_independent_natural_errors.py \
  KSL_R2_18_DIR FIXTURE_DIR KOLLA.m2 --scan KFIND RESOURCE_DIR
```
