# 직접 조사 질의의 표기 경계

기준 `f7a54478fdf00c05ca6b104698a58f973dde08dd`와 후보를 Apple M1 Max,
macOS 26.6.2와 Rust 1.97.0에서 `contextual-evidence` Native release로 비교했습니다.
[통합 감사의 리소스](2026-12-11-integrated-stability-audit.md#대용량과-산출물)를 사용했습니다.
명시적 조사 질의의 Smart 검증은 한글 음절이면 받침을 확인합니다. 발음이 표기로
확정되지 않는 표현은 붙여 쓴 이형태를 반환합니다. 짝이 맞는 괄호나 인용 부호 뒤에서는
안쪽 끝말을 확인합니다.

## 원문 범위

고정한 15개 문장을 NFC·NFD, Raw·Auto·Text, Full POS·내장 사전으로
대조했습니다. 180회 실행에서 UTF-8 core와 token 범위를 모두 비교했습니다.
각 양성 범위와 추가 반환을 한 건씩 계산하고, 정답 없는 문장에 반환도 없으면
TN으로 계산했습니다. 계약 검토는 0건입니다.
[정답과 반환 원시 관측](assets/2026-12-11-direct-particle-written-hosts.jsonl)

| 빌드 | Raw·계약 TP/FP/TN/FN | Raw·계약 P/R/F1 % |
| --- | ---: | ---: |
| 기준 | 60/24/12/192 | 71.43/23.81/35.71 |
| 후보 | 252/24/12/0 | 91.30/100/95.45 |

`API는`, `3은`, `100을`, `v2가`, `12.5kg에`, `C++은`과 인용된 영문 표현 뒤 조사가
반환됐습니다. 한글 이형태 오류, 공백으로 떨어진 조사와 식별자 내부의 우연한 일치는
반환에서 제외됐습니다. 남은 24개 추가 범위는 각 환경의 `또는`과 `하지만` 내부입니다.
두 사례를 다루려면 접속 표현과 조사 결합을 구분하는 국소 문법 근거가 필요합니다.

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
node docs/benchmarks/assets/direct-particle-written-hosts.mjs BASELINE CANDIDATE RESOURCE_DIR
cargo test --locked -p kfind-matcher --test query_plan
```
