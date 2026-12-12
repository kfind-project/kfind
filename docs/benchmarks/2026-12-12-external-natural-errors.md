# 한국어 학습자 원문의 외부 검색 비교

기존 KSL r2.18의 표적 202건을 원문과 교정문에서 각각 평가했습니다. 표적과 같은
문장에 별도의 음성 질의를 적용해 판본당 404개 질의·문장 쌍을 사용했습니다. 이
표본은 이전 복구 원인 조사에 사용한 회귀 자료입니다. 원래 표적 어절과 품사는
기존 정답을 사용했습니다. 각 판본의 반환은 동일한 UTF-8 원문 좌표로 비교합니다.
[원천·작성자 분리와 정답](2026-12-11-ksl-independent-natural-errors.md)

양성 쌍에서는 지정한 어절과 겹치는 반환이 질의 적중입니다. 전체 어절이 같은
좌표로 반환된 경우를 별도로 집계합니다. 음성 쌍에서 반환한 경우는 FP입니다.
공통 질의 적중 지표의 계약 검토는 0건이며 Raw와 계약 결과가 같습니다.
kfind CLI의 개별 core와 token 계약은 [릴리스 대조](2026-12-11-release-readiness-2.0.0.md)에
기록되어 있습니다.

Native Smart는 명시 품사와 무품사, Fuzzy는 명시 품사로 실행했습니다. Kiwi,
MeCab-ko와 Lindera는 원문 기본 분석의 표제어와 품사를 사용했고 Nori는 질의
토큰의 합집합을 검색했습니다. 외부 분석기는 각 도구의 기본 설정으로 실행했습니다.
[외부 실행기의 계약](../../tools/morph-compare/workflows/README.md#비교-범위)

## 원문과 교정문의 범위

Raw와 계약 칸은 TP/FP/TN/FN 및 P/R/F1(%)입니다. 정확 어절의 분모는 양성 202건입니다.
14개 구성에서 프로세스 84회가 성공했고 반환의 회차 차이와 검증 미완료는 0건입니다.

| 입력 · 경로 | Raw = 계약 | 정확 어절 |
| --- | --- | ---: |
| 원문 · Native Smart 명시 품사 | 10/0/202/192 · 100/4.95/9.43 | 2/202 |
| 원문 · Native Smart 무품사 | 12/0/202/190 · 100/5.94/11.21 | 3/202 |
| 원문 · Native Fuzzy 명시 품사 | 115/0/202/87 · 100/56.93/72.56 | 109/202 |
| 원문 · Kiwi 0.25.1 | 22/0/202/180 · 100/10.89/19.64 | 1/202 |
| 원문 · MeCab-ko 1.0.3 | 20/0/202/182 · 100/9.90/18.02 | 1/202 |
| 원문 · Lindera 7.4.2 | 20/0/202/182 · 100/9.90/18.02 | 1/202 |
| 원문 · Nori 10.6.1 | 40/0/202/162 · 100/19.80/33.06 | 0/202 |
| 교정문 · Native Smart 명시 품사 | 200/0/202/2 · 100/99.01/99.50 | 195/202 |
| 교정문 · Native Smart 무품사 | 202/0/202/0 · 100/100/100 | 196/202 |
| 교정문 · Native Fuzzy 명시 품사 | 201/0/202/1 · 100/99.50/99.75 | 196/202 |
| 교정문 · Kiwi 0.25.1 | 166/0/202/36 · 100/82.18/90.22 | 41/202 |
| 교정문 · MeCab-ko 1.0.3 | 147/0/202/55 · 100/72.77/84.24 | 48/202 |
| 교정문 · Lindera 7.4.2 | 142/0/202/60 · 100/70.30/82.56 | 47/202 |
| 교정문 · Nori 10.6.1 | 166/0/202/36 · 100/82.18/90.22 | 20/202 |

Native Fuzzy는 원문에서 고정 표적 어절 109개를 포함해 총 131개 범위를 반환했습니다.
Nori는 원문 40개의 표적과 겹치는 반환을 냈고, 지정한 전체 어절의 적중은 0개였습니다.
정확 어절 점수에는 토큰화와 원문 범위 정의의 차이가 함께 반영됩니다. 음성 질의는
같은 문장에 배정한 별도 어휘 대조군으로, 양성 문서의 전체 추가 위치에 대한 언어학적
판정을 제공하지 않습니다. [범위 점수와 관측 해시](assets/2026-12-12-external-natural-errors.jsonl)

## 기술 문서의 원문 경쟁 사례

별도의 [Git 교정 표본](2026-12-12-git-corrections-reserve.md)에서 `n:메시지`는
`메세지를`에 두 앵커를 찾았습니다. `hangul-typo.replace-jamo`가 `100..112` 창의
`103..106` 편집을 제안했고 `AttestedSourceCompetition`에서 차단됐습니다. 원문 경쟁만
해제한 진단 실행은 `100..112`를 반환했고, 교정 창의 경쟁만 해제했을 때 반환은 0개였습니다.
기존 KSL에서 원문 경쟁을 전부 해제한 실험의 신규 반환에는 정상 원문의 오복구가
있었습니다. 이 사례에서 관측한 차단 단계와 정답 범위를 보존했습니다.
[KSL 원문 경쟁의 품질 대조](2026-12-11-standard-recovery-structured-final.md#정책별-복구-품질)

## 재현 명령

제품 기준은 `90f3e9eddd128d8988fc5d6e4c8312522baec91c`입니다. Native 실행기는
Rust 1.97.0으로 빌드한 `search-workload`이며 SHA-256은
`dd2eab384702f78351870428fcef01af54adf315be585191c451f8845833d890`입니다.
Apple M1 Max arm64, macOS 26.6.2, Python 3.13.16과 OpenJDK 24.0.2에서
설정별 새 프로세스로 예열 1회 후 5회 교대 실행했습니다. 리소스는
[통합 감사의 산출물](2026-12-11-integrated-stability-audit.md#대용량과-산출물)과 같습니다.

고정 원천을 준비한 다음 두 판본을 생성합니다. 원문 fixture의 SHA-256은
`3b43d8292f0a72f4480e039ca87946cb24ceefd8a5e9c0bd173436fff3c5ab37`,
교정문은 `98de26e084371a773ce19dd760618fb9e59e0fa608bcb7bcb78eaef35679ae6d`입니다.

```sh
for version in original corrected; do
  python3 tools/morph-compare/recovery/ksl_workflow_fixture.py \
    "$KSL_DIR" "$FIXTURES" "$KOLLA_M2" "$version" > "$WORK/ksl-$version.jsonl"
done

export KFIND_BENCH_PRODUCT_REVISION=90f3e9eddd128d8988fc5d6e4c8312522baec91c
export KFIND_FULL_POS_LEXICON="$RESOURCES/lexicon.bin"
export KFIND_COMPONENT_RESOURCE="$RESOURCES/morphology-component-compact.kfc"
export KFIND_ENRICHED_PREDICATES="$RESOURCES/predicates.enriched.tsv"

scripts/benchmark-run.sh run --name external-ksl -- \
  "$WORK/venv/bin/python" tools/morph-compare/workflows/run.py \
  --output "$WORK/external-ksl" --runs 5 --repeat 1 \
  --backend native-inflection-smart --backend native-smart-untagged --backend native-exploratory \
  --backend kiwi-scan --backend mecab-ko-scan --backend lindera-scan --backend nori-lucene \
  --native target/release/search-workload --nori "$NORI_DIR" --lindera "$LINDERA" \
  --fixture "ksl-original=$WORK/ksl-original.jsonl" \
  --fixture "ksl-corrected=$WORK/ksl-corrected.jsonl"
```
