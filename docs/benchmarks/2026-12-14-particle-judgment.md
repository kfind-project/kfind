# 조사 생성과 구조 분석의 판정 일치

기준 4006885d77a0f63826b93cbba6a5c2baff25200c와 후보
8473220ff3deed09d229fe6a94a3fefafc9199f6을 비교했다.
[형태 판정 과제](../decisions/2026-12-13-post-release.md) 중 조사 경로를 다룬다.

## 판단 경로

| 계열 | 생성과 원문 검증 | 근거와 판단 범위 |
| --- | --- | --- |
| 불규칙·ㄹ 탈락 | Lexicons → generate_predicate_branches → alternation의 ending_base, present_adnominal → PredicateContinuation | predicates.tsv와 alternations.toml의 어간·품사·교체 조건으로 anchor를 만든다. 같은 어간의 복수 품사와 교체 경로를 Origin별로 유지한다. |
| 높임·시제·연결·의문·인용 | compile_productive → ContinuationState → verify_simple_continuation과 report | endings.toml의 ID, Suffix와 실제 후속 문자열의 소모 길이로 경로를 완성한다. 높임 의문형 표와 종결 그룹은 기존 정의를 쓴다. |
| 관형형·명사형·보조용언 | predicate → candidate_execution → trailing, structure/paths/predicate | 어미 뒤 조사 및 인접 용언의 결합을 검증한다. 어휘 내부, 합성어 성분, 독립 명사·용언 분석은 component의 분절과 결합 범위가 다르다. |
| 지정사·생략 | compile_nominal_contractions → copula → verify_copula_surface_after_nominal | 체언 끝과 후속 어미를 대조한다. 어절 전체 명사·수식어와 지정사 경합에는 resolver의 품사 및 문맥 증거를 쓴다. |
| 조사·연쇄 | particles.tsv → ParticleMorphology → DirectParticleHost, 체언 → NominalParticleChain → ParticleVerifier | TSV의 이형태 묶음은 데이터 검증이 TOML과 대조한다. 생성한 질의와 lexical, probes, selection, local_syntax가 같은 46개 규칙에서 복수·첫 전이 전용 상태를 분리한 65개 표면형과 전이를 공유한다. |
| 경쟁·정밀 분석 | accepts_structural → StructuralCache → ConstraintResolver → selection, contextual_evidence | 같은 위치의 명사·부사·관형사 및 용언 경로는 지지하는 pattern과 Whole·SourceComponent·RuntimeComponent를 보존한다. 격자 비용과 다른 경로의 성립만으로 조사 위반을 결정할 수 없다. |
| 복구 | robust/plan → changed_coda_particle → 교정 후보 재검증 | 교정 체언과 원문 조사 조합의 모든 해석이 위반할 때 원문 받침을 허용한 규칙으로 교정한다. 원문 편집 범위와 표준 후보의 Origin은 각각 원래 좌표에 투영한다. |

기존 구조 검증기의 별도 표에는 에다가/에다, 치고, 이든/든, 이든지/든지,
이란/란이 빠졌고 로→의 등 전이도 달랐다. 질의 분석기마다 만들던 그래프와
구조 분석용 수기 표를 내장 RuleSet의 프로세스당 한 번의 컴파일로 합쳤다.
불변 배열만 Arc로 공유한다. 사용자별 어휘와 명시적으로 전달한 그래프,
원문별 판정은 이 전역 자료에 포함하지 않는다. StructuralCache의 어절 범위,
지정사·파생 여부별 창과 원문·투영의 좌표 구분은 유지했다.

Judgment는 개별 받침 조건, 같은 표기의 분석 집합, 구조 경로의 유일성에 적용한다.
단일 조사에서 Satisfied는 허용하는 분석이 하나 이상 있다는 뜻이다.
반환한 반복자는 같은 표기의 다른 분석도 보존한다. Violated는 전부 위반한 경우다.
원문에서 core 끝부터 consumed 끝까지가 조사 근거이며 해당 체언 경로에만 적용한다.
복수·축약·긴 꼬리는 분절을 유보한다. 발음을 알 수 없는 영숫자는 Smart 직접 조사
검색에서 허용하고 체언 연쇄 확정에는 받침 조건의 적극적 증거가 필요하다.
Exact와 Broad의 경계 정책은 그대로다. 구조 경로를 하나로 결정하지 못해도
RecallFirst는 지지된 복수 분석을 허용한다. 자료 누락, 창·그래프 한도,
범위 부족, 규칙 미지원, 문맥 부족과 선택 경로 부재를 구분한다.

## 정확성

generated_particle_paths_reach_the_structural_verifier에서 학교·책·길 ×
65개 표면형 × 뒤 조사 65개 또는 빈 꼬리 12,870건의 접두사 성공 범위와
규칙 경로 차이가 1,230건에서 0건이 됐다. 중복 문자열과 성립하지 않는
조합을 포함한다. 직접 조사 검사는 든·든지·란·로의 양·음성 쌍을 NFC와 NFD로
검색해 전체 core, token과 출처를 확인한다. 구조 검사는 바다·길·나무·꽃 뒤의
단일 조사와 광장에다가는·연필에다의 부사격을 확인한다.

상세 검색 55건의 원문 범위, fragment, 출처, 규칙과 검증 상태가 일치했다.
Precise 5건에서 학교든지·학교치고는·학교에다가는, 책이든·책이란·책이든지,
길이든·길이란, Markdown 학교에다가에 명사 또는 부사격 분석 12개가 추가됐다.
학교란의 기존 지정사·명사 경합은 두 질의에서 순서가 달라졌다.
전체 dump SHA-256은 기준 2071458638e5651fac07236b8eba9fd3e1185739f79ae9583fb013c02c8de1ab,
후보 47e50978a3db313b5b7045f71bd60606ab31f953c9aafa552ad592aad969c5ad다.
verify-gold의 기존 검토표를 적용한 926건과 걷다·걸다 스트레스가 통과했다.
전체 출력 SHA-256은 양쪽 1274d30cac005125396a95790bf3009b5a2c245d60efe3e8a050ac6208567abb다.

기존 홀드아웃 82문장의 NFC·NFD 집계는 양쪽이 같다. 검토 보정 0건으로
아래 각 행의 raw와 contract-adjusted 값이 같다. 순서는 TP/FP/FN/TN과
precision/recall/F1이다. uncertain은 세 집합에서 각각 두 관측을 제외했다.
Kaist는 후보 집합 평가라 TN을 정의하지 않는다.

| 자료 | 혼동 행렬 | 지표(%) |
| --- | --- | --- |
| standard-syntax | 24/0/0/12 | 100/100/100 |
| local-structure | 28/0/2/16 | 100/93.33/96.55 |
| local-structure-role | 12/0/0/14 | 100/100/100 |
| Kaist 관계 | 116/24/8/— | 82.86/93.55/87.88 |
| Kaist 역할 | 284/380/12/— | 42.77/95.95/59.17 |

local-structure 명령은 양쪽 모두 [그린 작은 그림을](2026-12-03-release-20-search-stability.md#국소-구조-홀드아웃)의
관형 관계 두 건에서 실패했다. 작은의 명사+보조사 경쟁이 유효해 관계가 미확정이다.
신규 오탐·누락은 관측되지 않았다. 자연 원문은 기존 Kaist 표본을 사용했다.

## 비용

macOS arm64, rustc 1.97.0, release, Compact
814fbc730d18c196ca32a4010309cf7012de75061a06ce31d5491b82bb76e1f4,
전체 품사 83dbefd455b04d9e8a00e059f34711ec6e31cfb9dcf4f48a72f27c12654a94d0.
각각 별도 프로세스로 기준과 후보를 교대해 예열 한 번 후 다섯 번 측정한
중앙값(최소~최대)이다. p95는 입력별 반복 평균의 오름차순 0 기반 ⌊0.95N⌋번째다.

| 항목 | 기준 | 후보 |
| --- | ---: | ---: |
| 엔진 초기화 µs | 13987 (13794~14083) | 14006 (13899~14105) |
| 55건 질의 컴파일 합 ns | 3906127 (3811918~3922499) | 3970998 (3931840~4106955) |
| 상세 검색 건/s | 48260 (47972~48801) | 48351 (47705~48945) |
| 검색 p95 ns | 63505 (62746~63792) | 65136 (64185~66812) |
| 검색 peak RSS B | 66764800 (66469888~66912256) | 66945024 (66764800~67043328) |
| 검증기 단독 최초 초기화 µs | 28 (27~30) | 2616 (2591~2629) |
| verify_prefix 건/s | 4495626 (4489653~4506571) | 4474357 (4468341~4478998) |
| verify_prefix p95 ns | 343 (343~344) | 288 (287~288) |
| 단독 peak RSS B | 1802240 (1785856~1818624) | 5341184 (5324800~5390336) |
| CLI B | 15064096 | 15026208 |
| wasm32 기본 빌드 B | 4857569 | 4841339 |

내부 검증기만 처음 만드는 프로세스는 내장 규칙 전체의 파싱 비용을 부담한다.
제품 엔진은 질의에 필요한 동일 RuleSet을 공유한다. 측정한 엔진에서 초기화 +0.14%,
컴파일 +1.66%, 처리량 +0.19%, p95 +2.57%, RSS +0.27%다. 상세 분석이 늘었고
p95가 악화됐다. CLI는 −0.25%, WASM은 −0.33%다.

별도 계측 빌드에서 dump 한 번의 함수 진입을 집계했다. 프로그램 3,200개,
질의별 고유 anchor 합 2,946개, 후보 검증 575회, 구조 판정 92회, prepare와
extract 각각 68회(창 적중 0), 그래프 68회, 격자 build_local_nodes와
auxiliary_splits 0회다. common_prefix_positions 874→853, has_exact_fine_pos 161,
has_exact_sequence 163, has_exact_nominal_surface 14, verify_simple_continuation
354→366, verify_prefix_for_host 226, longest_match 411→353, nominal_initial_rule 16→18,
accepts_direct_particle 66, accepts_nominal_copula_ending 80, normalized_token 268→250,
ending_boundary_violation 243, normalize_window 17회다. 직접 조사의 두 표 순회를
하나로 합치고, 받침 부적합 시 구조 조회와 꼬리를 모두 소비한 뒤의 탐색을 생략했다.
normalized_token은 범위 요청 수이며 NFC 변환 횟수와 다르다. Raw와 투영 간
동일 후보의 중복률, 실행되지 않은 격자와 보조용언 분할의 비용은 미측정이다.

## 재현

[검색 실행기](assets/particle-paths.rs)를 두 revision의 crates/kfind/examples/particle_paths.rs에
두고 [단독 실행기](assets/particle-micro.rs)는 같은 파일을 사용한다.
검색은 11개 입력 × Smart·Fuzzy·Precise·Exact·Broad를 각각 300회,
단독 검증은 195개 입력을 각각 10,000회 실행한다.

```sh
scripts/build-component-resource.sh
scripts/build-full-pos.sh
cargo build --release -p kfind-cli
cargo build --release -p kfind-wasm --target wasm32-unknown-unknown
cargo build --release --all-features -p kfind --example particle_paths
cargo build --release -p kfind-morph
rustc --edition 2024 -O -L dependency=target/release/deps --extern kfind_morph=target/release/libkfind_morph.rlib docs/benchmarks/assets/particle-micro.rs -o target/micro
/usr/bin/time -l target/micro
/usr/bin/time -l target/release/examples/particle_paths
target/release/examples/particle_paths dump | shasum -a 256
cargo test --release -p kfind-morph -p kfind-query -p kfind-matcher -p kfind --lib --all-features
cargo build --release -p kfind-testkit --bin verify-gold --bin verify-local-structure --bin verify-local-syntax
component=target/component-resource/morphology-component-compact.kfc
target/release/verify-gold data/generated/full-pos/lexicon.bin "$component" --reviewed-differences docs/benchmarks/2026-12-01-competition-proof-residual.tsv
target/release/verify-local-syntax "$component" tools/morph-compare/standard-syntax-holdout.tsv
for split in holdout role-holdout kaist-holdout; do
  target/release/verify-local-structure "$component" "tools/morph-compare/local-structure-$split.tsv"
done
```
