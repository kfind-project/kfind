# 국소 자모 편집과 지정사 앞 체언 복구

기준 `f7a54478fdf00c05ca6b104698a58f973dde08dd`와 후보를 Apple M1 Max, macOS
26.6.2, Rust 1.97.0에서 `contextual-evidence` Native release로 빌드했습니다.
[통합 감사의 리소스](2026-12-11-integrated-stability-audit.md#대용량과-산출물)를 사용했습니다.
후보 바이너리의 SHA-256은 `1270b16ea78f9ca5d6e3b1c17b34cce758fbb6c8be87426125cc0ca5560bb603`입니다.

## 독립 두벌식 대조

고정 fixture의 SHA-256은 `c4e932679402c0ddb5837e78ee84db5b3920cd0950e2a3570685ba0337b63ae1`입니다.
오타 2,610건과 표준 표현 12건을 원문 token 범위로 비교했습니다. 계약 검토는 0건입니다.

| 정책과 빌드 | Raw·계약 TP/FP/TN/FN | Raw·계약 P/R/F1 % |
| --- | ---: | ---: |
| Smart·Precise, 두 빌드 | 15/486/0/2,595 | 2.99/0.57/0.96 |
| Fuzzy·Fuzzy+Precise, 기준 | 2,187/488/0/423 | 81.76/83.79/82.76 |
| Fuzzy·Fuzzy+Precise, 후보 | 2,190/488/0/420 | 81.78/83.91/82.83 |
| 표준 표현, 모든 정책 | 12/0/0/0 | 100/100/100 |

추가 반환은 `계약섫부터` 17–32, `풀어내싿면` 24–39, `메마르비다` 38–53 바이트였습니다.
각 범위가 고정 정답과 일치했습니다. 오류 2,610건을 분모로 한 표적 후보 재현율은
83.79%에서 83.91%로 올랐습니다.
[달라진 전체 범위](assets/2026-12-11-local-jamo-return-changes.jsonl)

## 기존 자연 오류

KSL 20건, KSL 21건, KoLLA 9건의 기존 정답을 사용했습니다. Fuzzy와 Fuzzy+Precise의
전체 어절 수치는 같았으며, 계약 검토는 0건입니다.

| 표본 | 두 빌드 Raw·계약 TP/FP/TN/FN | Raw·계약 P/R/F1 % |
| --- | ---: | ---: |
| KSL 20건 | 15/0/20/5 | 100/75.00/85.71 |
| KSL 21건 | 14/0/21/7 | 100/66.67/80.00 |
| KoLLA 9건 | 8/0/9/1 | 100/88.89/94.12 |

KSL 21건에서 `n:콘서트`는 `고서트이어서`의 43–52바이트, `n:긍정적`은
`금정적이고`의 40–49바이트를 새로 반환했습니다. 두 범위는 교정문에서 표준 명사
질의가 선택하는 체언에 대응합니다. 원래 평가의 전체 어절은 각각 43–61, 40–55
바이트이므로 표의 FN은 유지합니다. `과유불금이라는`의 명사 부분은 두 빌드에서 반환했습니다.

`고서트`는 다른 음절을 앵커로 찾은 뒤 초성과 종성 한 곳씩을 교정합니다. `금정적`은
교정한 체언의 표준 일치와 뒤따르는 지정사 활용을 함께 검증합니다. KSL의 `아프트`와
`주면의`는 원문 사전 분석이 남고, `제는`은 교정할 한 음절의 고정 앵커가 부족합니다.
`햐는냐에`는 어간과 어미에 나뉜 수정이 필요합니다. KoLLA의 `adv:다` 질의에서
`타`도 고정할 표준 음절이 없습니다.

## 복구 처리량

기존 두벌식 fixture에서 `morph-benchmark-runner robustness full-pos exploratory`를
fresh process로 실행했습니다. 빌드별로 1회 예열한 뒤 5회 교대 실행했습니다.
각 셀은 중앙값 [최소, 최대]입니다.

| 항목 | 기준 | 후보 |
| --- | ---: | ---: |
| 초기화 ms | 73.01 [65.80, 84.93] | 69.13 [65.73, 70.87] |
| 초당 사례 | 5,989.80 [2,610.25, 6,755.64] | 5,578.54 [4,212.12, 6,157.97] |
| p95 ms | 0.426 [0.386, 1.158] | 0.536 [0.456, 0.607] |
| 최대 RSS MiB | 77.80 [77.73, 78.11] | 78.17 [78.09, 78.22] |

후보는 두 자모 분석과 형태 검증을 추가합니다. 이 표본에서 초당 사례 중앙값이
6.9% 줄었고, 관측 범위가 겹칩니다.
[복구 시간 원시 관측](assets/2026-12-11-local-jamo-recovery-throughput.json)

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
node tools/morph-compare/recovery/score-dubeolsik-independent-2.mjs KFIND RESOURCE_DIR FIXTURE
node docs/benchmarks/assets/natural-ksl-p2-holdout.mjs KFIND RESOURCE_DIR KSL_TEST FIXTURE_DIR
```
