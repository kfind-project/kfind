# 한국어 GSD의 주격·목적격 관계

[Universal Dependencies Korean GSD](https://github.com/UniversalDependencies/UD_Korean-GSD)의
훈련 자료를 사용했다. 원자료는 CC BY-SA 4.0이며 Git blob
`4f5613abfa92e52f6224c39d4d7fcb20699ee386`으로 고정했다. 검수용 변환 자료를
전달할 때도 출처와 변경 내용, 같은 이용 조건을 표시한다. 형태 규칙 개발에 사용한
자료다. 이번 평가의 독립 검수와 계약 보정은 각각 0건이다.

## 표본과 지표

두 음절 이상의 일반 명사에 주격 또는 목적격 조사가 붙고 원 주석이 각각
nsubj, obj인 어절을 선택했다. 같은 문장 뒤쪽의 VV 또는 NNG+XSV 계열 동사에
종결·연결·관형 어미가 붙은 어절과 짝지었다. 원 주석의 지배소와 같은 쌍을 양성,
나머지를 음성으로 놓았다. 표본은 1,246문장 4,230쌍이다. 정답 포함 SHA-256은
`42916dc560f0f3c670ee6896f588f28ea530efe1973a2f6737058c711c30a87c`이다.

가능 모드로 한 번 검색해 질의 대상 두 어절을 포함하는 정확한 UTF-8 시작·끝을 검사했다.
확인 행은 그중 Satisfied만 집계했다. 정책별로 다른 경로를 선택할 수 있으므로
Confirmed를 따로 실행한 수치와 차이가 날 수 있다. 모든 행의 raw와 contract-adjusted가 같다.

| 범위와 판단 | 집계 | TP/FP/TN/FN | Precision/Recall/F1 (%) |
| --- | --- | --- | --- |
| 주어 확인 | raw 및 contract-adjusted | 302/23/917/120 | 92.92/71.56/80.86 |
| 목적어 확인 | raw 및 contract-adjusted | 891/52/1744/181 | 94.49/83.12/88.44 |
| 합계 확인 | raw 및 contract-adjusted | 1193/75/2661/301 | 94.09/79.85/86.39 |
| 주어 가능 | raw 및 contract-adjusted | 390/361/579/32 | 51.93/92.42/66.50 |
| 목적어 가능 | raw 및 contract-adjusted | 1025/774/1022/47 | 56.98/95.62/71.40 |
| 합계 가능 | raw 및 contract-adjusted | 1415/1135/1601/79 | 55.49/94.71/69.98 |

미판정은 주어 426건과 목적어 856건이다. 이 중 분석 창·그래프·자료 한계로 표시된
결과는 각각 73건과 182건이다. 양성에서 미판정을 포함할 때 222건을 더 유지한다.
나머지 양성 79건은 해당 범위가 반환되지 않았다.

확인 결과가 원 주석과 다른 75개 구간을 자체 점검했다. 중간 서술어 뒤에서 주어가 바뀌는
경우, 목적어를 공유할 수 있는 병렬절, 사동·상태 변화 표현의 지배소 차이가 섞여 있다.
원 주석 하나로 가능한 해석 전체를 결정하기 어려워 원래 오탐을 유지했다.

## 재현

엔진은 6a6c33d94, 평가기는 b94928daa, 환경은 macOS 26.6.2 arm64,
Rust 1.97.0, Node 26.15.0이다. [명시적 관계](2026-12-14-explicit-relations.md)의
release 실행 파일을 v23-relations에, 배포 사전을 kfind-v23에 준비했다.

```sh
gh api repos/UniversalDependencies/UD_Korean-GSD/git/blobs/4f5613abfa92e52f6224c39d4d7fcb20699ee386 -H 'Accept: application/vnd.github.raw+json' | node docs/benchmarks/assets/gsd-dependencies.mjs evaluate ../v23-relations/target/release/kfind-contextual-evidence ../kfind-v23/target/full-pos-resource/lexicon.bin ../kfind-v23/target/component-resource/morphology-component-compact.kfc data/frames/krdict.kfpf
gh api repos/UniversalDependencies/UD_Korean-GSD/git/blobs/4f5613abfa92e52f6224c39d4d7fcb20699ee386 -H 'Accept: application/vnd.github.raw+json' | node docs/benchmarks/assets/gsd-dependencies.mjs blind
```

`blind`는 식별자·원문·질의·관계·대상 범위와 빈 검토자·판정·근거·합의 필드를 출력한다.
`evaluate`를 `review`로 바꾸면 주석과 다른 확인 결과의 원문을 함께 출력한다.
