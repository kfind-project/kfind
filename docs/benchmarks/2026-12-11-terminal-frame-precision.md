# 긴 문형의 목적격 검증

기준은 `733e0746bfb505650a79d592af35d14affcfc264`입니다. Apple M1 Max arm64의
Native release 빌드에서 [통합 감사의 리소스](2026-12-11-integrated-stability-audit.md#대용량과-산출물)와
같은 문형 리소스를 사용했습니다.

## 문장 길이별 반환

원래 문장 25·79·124·140·165스칼라를 NFC·NFD로 전달했습니다. Precise와
Fuzzy+Precise 각각에서 동사·형용사 질의를 실행해 총 40회를 비교했습니다.
[바이트 범위와 진단 원시 관측](assets/2026-12-11-terminal-frame-precision.jsonl)

| 길이 | 실행 수 | 기준 검증 제한 | 후보 검증 제한 |
| --- | ---: | ---: | ---: |
| 25·79·124스칼라 | 24 | 0 | 0 |
| 140·165스칼라 | 16 | 16 | 0 |

완료한 동사 질의의 core는 `특정했`, token은 `특정했다`입니다. 형용사 질의에서는
목적격 근거를 보존하는 동사 경로가 확인되어 기존 문형 규칙에 따라 형용사 후보를
제외했습니다. 세 짧은 문장의 범위와 진단은 일치했습니다.

문장의 끝에 있는 서술어가 128스칼라 창을 넘으면, 기존 형태 관계가 넘어가지 않는 쉼표
뒤의 구간에서 목적격 근거를 검사합니다. 국소 격자는 같은 노드 한도를 적용합니다.
쉼표가 없거나, 끝 서술어가 아니거나, 목적격 관계가 성립하지 않는 대조군은 기존
검증 제한을 반환했습니다. 문장 전체의 구조 진단을 요청하는 전문가 관측은 기존 창을
사용합니다.

## 밀집 복합 질의

8 MiB의 단일 줄에 마침표 없이 같은 어절을 반복한 원문에서 Raw
`n:사용자 v:검증하다`를 Precise로 실행했습니다. 예열 뒤 5회 교대 측정에서
기준과 후보는 모두 `verification-limit`을 5회 기록했습니다. 끝 서술어의 위치를
확정할 수 있는 마침표나 독립 문장 경계가 해당 반복 구간에 없었습니다.
후보가 반환한 atom 범위는 233,016개이고, 전체 상세 JSON 279,427,211바이트의
해시는 두 실행에서 같았습니다. [반복 실행과 해시](assets/2026-12-11-terminal-frame-dense.json)

전체 시간 중앙값 [최솟값, 최댓값]은 기준 12,488.95 [12,385.46, 13,018.80] ms,
후보 12,700.19 [12,591.59, 12,791.83] ms였습니다. 최대 RSS 중앙값은
84.98 → 84.77 MiB였습니다.

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
node docs/benchmarks/assets/terminal-frame-precision.mjs BASELINE CANDIDATE RESOURCE_DIR
scripts/benchmark-run.sh run --name terminal-clause-dense-precise -- \
  node docs/benchmarks/assets/dense-precision-json.mjs BASELINE CANDIDATE RESOURCE_DIR enumerate
```
