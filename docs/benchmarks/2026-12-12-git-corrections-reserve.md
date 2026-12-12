# 한국어 기술 문서의 실제 교정과 무품사 검색

Vue·React 한국어 문서의 공개 교정에서 문서 6개, 교정 직전 행의 Git blame 작성자 6명,
교정 커밋 작성자 6명의 사례를 선정했습니다. Vue 문서 2개와 React 문서 4개이며,
Markdown 본문 5줄과 코드 예제 주석 1줄을 사용했습니다. 교정 기록은 2023년 12월부터
2026년 6월 사이에 있습니다. 철자 변경 3건, 띄어쓰기 2건, 조사 중복 1건입니다.
[Vue 문서 라이선스](https://github.com/vuejs-translations/docs-ko/blob/67d4ee79f666f0393cd82eb53883600c3177821e/LICENSE) ·
[React 문서 라이선스](https://github.com/reactjs/ko.react.dev/blob/715e3c022152f446fc072cb02dd4d7d339bd765d/LICENSE-DOCS.md)

기존 React 교정 평가 두 곳의 고유 문서 11개와 이번 React 문서의 중복은 0개입니다.
KSL r2.18과 KoLLA v2의 원문 18,784개와 NFC 정규화 후 문자·숫자만 남긴 전체 줄을
대조해 중복 0개를 확인했습니다. 같은 문장 안에서 지목한 교정 범위와 양성·음성 질의를
`041d8b1b848de7eeb002042c0c369b3b77874ab5`에 먼저 고정했습니다. 두 원천의 전체 저자나
개발에 쓰인 형태 계열과의 분리 여부는 이 표본으로 확인할 수 없습니다.
[기존 Git 교정](2026-12-04-natural-git-evaluation.md) ·
[기존 조사 중복 교정](2026-12-03-repeated-particle-recovery.md) ·
[고정 정답과 출처](../../tools/morph-compare/recovery/git-corrections-reserve.jsonl)

## 정확한 범위

양성 질의 6개와 음성 대조 6개를 원문·교정문 각각에 적용했습니다. 같은 질의를 무품사와
명시 품사로 실행했습니다. Raw는 지정한 token 범위입니다. 계약 지표는 지정한 core 또는
token 범위에 붙임 보조용언의 범위 검토 1건을 반영합니다. 표적 밖의 반환 범위는 FP로,
결과가 없는 음성 질의·원문 쌍은 TN으로 계산합니다. 칸은 TP/FP/TN/FN과 P/R/F1(%)입니다.

| 질의 · 입력 · 정책 | Raw | 계약 |
| --- | --- | --- |
| 무품사 · 원문 · Smart 또는 Precise | 0/0/6/6 · —/0/0 | 0/0/6/6 · —/0/0 |
| 무품사 · 원문 · Fuzzy 또는 Fuzzy+Precise | 2/1/6/4 · 66.67/33.33/44.44 | 3/0/6/3 · 100/50/66.67 |
| 무품사 · 교정문 · 네 정책 각각 | 5/0/6/1 · 100/83.33/90.91 | 5/0/6/1 · 100/83.33/90.91 |
| 명시 품사 · 원문 · Smart 또는 Precise | 0/2/6/6 · 0/0/0 | 1/1/6/5 · 50/16.67/25 |
| 명시 품사 · 원문 · Fuzzy 또는 Fuzzy+Precise | 2/3/6/4 · 40/33.33/36.36 | 4/1/6/2 · 80/66.67/72.73 |
| 명시 품사 · 교정문 · 네 정책 각각 | 5/1/6/1 · 83.33/83.33/83.33 | 6/0/6/0 · 100/100/100 |

192회 중 186회가 실행을 완료했습니다. 무품사 `는`의 Fuzzy, Precise, Fuzzy+Precise는
원문과 교정문 각각에서 형태 질의 atom을 요구하는 진단과 코드 2를 반환했습니다. 이 6회는
사용자 질의 기준의 FN에 포함했습니다. 실행 중 검증 한도에 도달한 경우는 0회입니다.
음성 대조의 반환은 96회 모두 0개였습니다. Fuzzy에서 양성 원문에 한 범위라도 있는 경우는
명시 품사 5/6, 무품사 3/6이었습니다. 교정문은 각각 6/6과 5/6입니다.
[좌표·출처·진단 원시 기록](assets/2026-12-12-git-corrections-reserve.jsonl)

## 잔여 반환 범위

- `컴포는트는`과 `끔직할`은 두 질의 유형의 Fuzzy에서 고정한 전체 범위를 회수했습니다.
- `메세지를`은 `메시지`로 찾을 수 없었으며, 교정한 `메시지를`은 두 질의 유형에서
  core `100..109`, token `100..112`로 적중했습니다.
- `않을때` 안의 `때`는 `n:때`로 이미 적중합니다. 명시 품사의 반환은 core `94..97`과
  짧은 token `94..97`입니다. 무품사 `때`는 띄어쓰기를 교정한 줄에서 적중합니다.
- `Prop은은`에서 `j:는`은 마지막 `은`의 `17..20`, 교정문은 `14..17`을 반환했습니다.
  원문의 고정 범위는 중복된 두 음절을 모두 포함한 `14..20`입니다.
- `구조화 되어있다면`에서 Fuzzy는 core `12..25`, token `12..37`을 반환했습니다.
  고정한 token은 뒤 보조형 앞까지인 `12..28`입니다. 형태 사양은 결합이 확인된 붙임
  보조용언을 token에 포함하므로 `react-thinking` 원문의 계약 token을 `12..37`로 봅니다.
  이 검토 전의 Fuzzy 원문 계약 TP/FP/TN/FN은 무품사 2/1/6/4, 명시 품사 3/2/6/3입니다.
  [붙임 보조용언의 반환 범위](../../specs/matching.md)

## 후속 평가에서의 사용

`메세지를`의 원문 경쟁 차단과 `않을때`의 공백 삽입 후보 생성 실패를 후속 설계·실험에
사용했습니다. 이 보고서의 6문서는 결과를 보기 전에 고정한 관측으로 보존하고, 후속 정책
평가에서는 설계 참고군으로 분류합니다. 후속 정책의 최종 독립 평가에는 별도 문서를 사용해야
합니다. [원문 경쟁 차단](2026-12-12-external-natural-errors.md#기술-문서의-원문-경쟁-사례) ·
[공백 복구 후보 생성 조사](2026-12-12-fuzzy-spacing-adnominal-investigation.md)

## 재현

Apple M1 Max arm64, macOS 26.6.2(25G83), Rust 1.97.0, Node.js 26.11.1을 사용했습니다.
Native의 기준 Git revision은 `90f3e9eddd128d8988fc5d6e4c8312522baec91c`이며, 바이너리
SHA-256은 `de7bf2339291c55ba55bd80f28f4f8ac8e9b894cec55af9bed011fef059101c5`입니다.
Full POS, Compact component, 보강 용언, 문형 자료의 SHA-256은
[통합 감사의 산출물](2026-12-11-integrated-stability-audit.md#대용량과-산출물)과 같습니다.
고정 정답 SHA-256은 `06869ec29d038f29d2579588f8c4a77c89fccd2e366f7525626a59022ea45a58`,
원시 관측은 `4568840e657b44cacb2d59fa918f264a1b458d2a06bd7c746abc5f3ab1c720d5`입니다.
각 조합을 한 번 실행했고 시간과 메모리는 측정하지 않았습니다.

```sh
cargo build --release --locked --features contextual-evidence --bin kfind
git clone --filter=blob:none --no-checkout https://github.com/vuejs-translations/docs-ko VUE_CHECKOUT
git clone --filter=blob:none --no-checkout https://github.com/reactjs/ko.react.dev REACT_CHECKOUT
scripts/benchmark-run.sh run --name git-corrections-reserve -- \
  node tools/morph-compare/recovery/git-corrections-reserve.mjs \
  VUE_CHECKOUT REACT_CHECKOUT target/release/kfind RESOURCE_DIR
```
