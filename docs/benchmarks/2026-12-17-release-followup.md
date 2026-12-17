# 2026-12-17 kfind 2.4.0 출시 전 재검증

**조건부 가능.** 병렬 색인, Raw, NFD와 직전 main 대비 자연문·Node의 제안 목표를 충족했다.
혼합 동일 적중은 안정판 대비 +4.69~5.02%다. 추가 정확성 검사와 연관된 이 비용과
기본 WASM의 전송량 증가를 출시 전에 수용할지 결정해야 한다.
제품 변경은 F에 반영됐다. 버전 변경·태그·패키지 게시는 별도 출시 절차에 속한다.

| 원장 | 원격 결과 |
|---|---|
| 최초 5건 | DOC-01~04와 SEARCH-01을 모두 해소했다. [교차 검증](2026-12-17-release-crosscheck.md)의 REL-01~04와 REL-09에 대응한다. REL-09의 9,356건에는 별도 추가 1,619건도 포함된다. |
| 추가 5건 | REL-05~08 native 네 플랫폼과 REL-10 [필수 CI](https://github.com/kfind-project/kfind/actions/runs/50044565819)를 통과했다. 양쪽 macOS arm64는 대조군이다. |
| 결함 | DB-01·DB-02·SQL-01·DOC-OUTPUT 해결. 확인된 원격 차단 결함 0건, 남은 필수 미검증 0건이다. |
| 비용 판단 | 혼합 동일 적중, 기본 WASM 전송량과 단일 이다 조회의 비용을 별도로 제시한다. |

## 검사 대상

[최초 감사](2026-12-17-release-readiness.md)의 원본 109개와 [통합 점검](2026-12-17-integrated-release.md)의
78개 파일을 각각 체크섬으로 확인했다. 두 보고서의 당시 판정은 보존한다.

| 표기 | 커밋 | 용도 |
|---|---|---|
| R | `ebdaac7c04e8c34efe00f1c8d8e8952405f969f7` | v2.3.0 |
| M | `1df092ecfe60a3c4d94a66d0d65e5896e43484e4` | #1778 직전 |
| B | `fb2fd7380b8a646703ec07908e69d48db9015a1f` | 최초 감사 |
| I | `234f8cfc5865f88b6db67b5ba971ec30b745bb1b` | #1780, 로컬 411f6966d 대비 두 감사 문서만 변경 |
| F | `566034b2c5108eb422c7e49108cbb17451a03cb1` | #1784, 트리 `bd6bda26ac6f38ce9ffce163081f21772cf18c28` |

[최초 기록 #1779](https://github.com/kfind-project/kfind/pull/1779)는 0eb8fd5d3의 내용을 포함한다.
[정확성 #1780](https://github.com/kfind-project/kfind/pull/1780)과 F 사이의 변경은
[문서 설치 #1781](https://github.com/kfind-project/kfind/pull/1781),
[출력 검증 #1782](https://github.com/kfind-project/kfind/pull/1782),
[SQLite #1783](https://github.com/kfind-project/kfind/pull/1783),
[검색 #1784](https://github.com/kfind-project/kfind/pull/1784)다.
F에서 다시 빌드한 CLI의 SHA-256은 078657c21에서 측정한 실행 파일과 같은
`13451ee76178edadd5a046c442aaecbf9328c7d8b6ad2e08b6e4a892f6978bb7`이다.
검색·매처는 078657c21, SQLite는 c0cb8fbb9와 각각 트리가 같다.

F와 이 보고서 사이의 [검수 도구 #1785](https://github.com/kfind-project/kfind/pull/1785),
[교차 검증 #1786](https://github.com/kfind-project/kfind/pull/1786) 및 이 보고서의 변경 파일 전체는 다음과 같다.
검사한 제품 코드·사전·빌드 설정·패키징 절차는 그대로다.

- `docs/benchmarks/2026-12-17-release-crosscheck.md`
- `docs/benchmarks/2026-12-17-release-followup.md`
- `scripts/benchmark-release-search.py`
- `tools/morph-compare/predicates/grammar/release_ledger.py`
- `tools/morph-compare/predicates/grammar/release_readings.jsonl`
- `tools/morph-compare/predicates/grammar/release_review.py`
- `tools/morph-compare/predicates/grammar/test_release_review.py`

## SEARCH-01 반환 차이

[검수 도구 #1785](https://github.com/kfind-project/kfind/pull/1785)는 출처, 문서·부분, 원문 해시,
Smart 질의, 행·대안, token과 core의 전후 UTF-8 좌표를 연결한다. R의 138,216범위 중
130,479범위가 유지됐다. 같은 시작점에서 옛 범위와 새 범위가 각각 하나이면 교체로 센다.
삭제 7,318건, 교체 419건, 별도 추가 1,619건이다. 293개 질의에 범위 차이가 있다.
일대다·다대일·복수 대안, 중복 키, 누락 키, 사유 누락은 모두 0건이다.
F에서 3,363개 질의의 JSON을 B의 질의별 SHA-256과 대조한 결과 차이는 0건이다.
132,517범위, 349,981개 origin, 부분 반환 0건이다.

| 구분 | 기존 개별 판정 | 신규 판독 | 규칙 검증 | 근거 부족 | 합계 |
|---|---:|---:|---:|---:|---:|
| 정당한 오탐 제거 | 409 | 360 | 6,549 | 0 | 7,318 |
| 정당한 범위 교정 | 8 | 0 | 411 | 0 | 419 |
| 합계 | 417 | 360 | 6,960 | 0 | 7,737 |

- 과거 삭제 81,346건과 동일 키 0건, 표본 밖 2,261곳과 2,261건, 별도 3,782곳과 3,781건이 연결됐다.
  위치 일치만으로 판정을 가져오지 않았다. 6,000행 중 419건은 키가 같고, 이 중 경로·core·기대 범위와
  판정 상태까지 맞는 417건을 재사용했다.
- 삭제 규칙은 정확한 시작·끝의 후보가 모두 배제되고 같은 제약과 원문 증거가 있는 6,445건,
  동사 인용·감탄형 및 연결 어미 접속 104건이다. 같은 위치의 다른 분석을 일괄 배제하지 않는다.
  예를 들어 수량 표현 뒤 단위 명사가 필요한 곳에서 동사 연결형을 읽은 경우와,
  동사 현재 인용형에 필요한 -ㄴ다/-는다가 없는 경우를 분리했다.
- 신규 판독 360건은 어근 인용, 불규칙 활용, 종결 어미 뒤의 연결, 명사 내부 경계 등
  17가지 근거로 묶어 개별 ID에 고정했다. 이 중 문어 99건, 사전 127건, 발언 134건이다.
  내세우지의 세우를 세다의 하오체로 읽으면
  종결 어미 뒤에 -지가 직접 붙는다. 원문이 바뀌면 해시가 달라진다.
- 교체는 모두 시작점과 핵심 범위를 보존했다. 규칙 411건은 합성 용언 73, 양보 보조사 178,
  과거형 뒤 종결부 158, 인용형 뒤 종결부 2건이다. 프로그램이 채택된 뒤 종결부를
  늘린 경우는 채택된 옛 경로와 실제 새 반환을 함께 대조했다.
- 이 검수 범위에서 정상 손실·잘못된 교체·비교기 오류는 각각 0건이다. 복구한 범위는 없다.
  판정은 기존 문법 계약에 따른 자체 검토이며 규칙 검증에는 엔진의 후보 제약 기록을 사용했다.
  독립 평가와 구분한다. 단독 질의에서 기존에 허용된 성분의 자격과 반환 끝의 교정도 구분했다.
  [판정 유보와 재개 조건](../decisions/2026-12-17-smart-predicate-boundaries.md)에 따라
  하다·되다 35건과 나다·날다·알다 각 1건을 유지한다. 417/455는 과거 확정 오류 해결률이다.

원문 포함 결과는 로컬 `output/follow/final-review.jsonl`에 있다.
SHA-256은 `781cbf90458913fc719d0475c15dc9da5000cfe68c1f5e35d1548d165bc3adcc`다.
고정 비교 입력 `diff.jsonl`은 `74c55d63454c025fe5fcc9f63e86e700d434f29313a4f79f8bb090159c267942`다.
원래 감사의 상대 경로를 유지해야 JSON 안의 파일명도 일치한다.

## 회귀 검사와 결함

| 대상 | F 결과 |
|---|---|
| 정상 범위 | 정상 3,177건과 재판정 311건의 token 일치. 6,000행 원장 SHA-256이 B와 동일 |
| 합성·활용 | 합성 710/710, 선행 활용 4,548/4,548, 외부 양성 82/82, 뒤 용언 오귀속 0/8,500 |
| 전체어 | 원점수 9,832/9,835. 기존 높임 범위 3건을 분리한 계약 9,832/9,832 |
| 표기 | 732/732. 양성 366/366, 음성 오반환 0/366, 혼합 양성 좌표 122/122, 세부 좌표 576개. 입력·EOF 조합 8,784건 |
| Smart | 길을 걸었다와 돈을 걸었다의 v:걷다는 모두 [7,16), 돈을 걸다는 0건. 합성 성분 유지 |
| Rust | 매처·검색·SQLite 416건, 고정 gold 926건과 걷다·걸다 부하 검사. 기존 기록 차이 보존 |
| Node·WASM | 227쌍 1,640질의 1,465범위. JS 52건, Markdown 420분할, 표기 732건, 65개 바이트 분할, 배치·문서, 설치본과 Vite 검사 통과 |

DB-01은 행 중간에 중지했는데 완료 키가 그 행을 지나 재개할 때 누락되는 문제다.
DB-02는 동기 emit이 거부·취소된 직후 추가 호출되는 문제다.
설치본의 `test-policy.mjs`와 `test-policy-errors.mjs`로 세 DB의 중지·재개와 오류 전파를 검사했다.
SQL-01은 0시간 예산과 빈 조회·NULL에서 시간 만료가 완료로 보이던 문제다.
직접 조회와 전체 스캔 대조, 중단·갱신 테스트를 통과했다.
통합 점검의 DOC-01 결함은 여기서 DOC-OUTPUT으로 구분한다.
일반 출력의 제어 문자, JSON 좌표와 손상 입력 진단, 대형 사전 헤더를 포함한다.
F가 main에 들어간 뒤 문서 CLI 10건·SQLite 18건·C API 1건을 재실행하고,
로컬 npm 압축본을 빈 디렉터리에 오프라인 설치해 두 정책 검사를 엄격한 거부 처리로 재실행했다.
모두 통과했다. DB의 원격 드라이버와 서버 스냅샷에 대한 보장 범위는 통합 점검과 같다.

## 성능

Apple M1 Max 10코어, 32 GiB, macOS 26.6.2 arm64, Rust 1.97.0 locked release.
전역 benchmark 잠금 안에서 예열 1회 뒤 빌드 순서를 교대했다. 표는 21회 중앙값(ms)이며
1 GiB는 5회다. CLI는 스레드 1개와 공통 사전을 사용했다. 원시값의 I는 C로 표기된다.
최초 감사 수치는 그때의 표본으로 보존했다.

### SQLite

M에서 B로 바뀔 때 혼합 표기용 FTS5 대안이 늘었다. 동일 OR 안에서 짧은 접두사가 이미
포함하는 조회만 줄였다. AND와 하위 그룹을 보존한다. 단일 변수 실험과 혼합 질의,
스레드당 8회 결과는 [교차 검증](2026-12-17-release-crosscheck.md#sqlite-병렬-조회)에 있다.
아래는 F 머지 후 새 프로세스에서 같은 총량으로 조회한 결과다.

| 4,096문서, 32회 | R | B | I | F 중앙값 [최소, 최대] | F/R | F/I |
|---|---:|---:|---:|---:|---:|---:|
| 색인 1스레드 | 69.905 | 84.082 | 83.907 | 71.437 [70.827, 75.340] | +2.19% | −14.86% |
| 색인 2스레드 | 61.914 | 83.248 | 83.170 | 61.401 [52.261, 69.652] | −0.83% | −26.17% |
| 색인 4스레드 | 67.809 | 113.957 | 107.836 | 60.666 [51.688, 71.475] | −10.53% | −43.74% |
| 스캔 1스레드 | 106.571 | 111.554 | 111.483 | 112.613 [112.090, 119.080] | +5.67% | +1.01% |
| 스캔 2스레드 | 58.895 | 61.600 | 61.427 | 62.246 [61.140, 69.504] | +5.69% | +1.33% |
| 스캔 4스레드 | 32.183 | 34.172 | 33.035 | 33.410 [32.670, 35.007] | +3.81% | +1.13% |

기본 4스레드는 연결 4개로 각각 8번 검색한다. 준비된 `v:걷다`를 공유하고 읽기 전용 연결과
스레드 생성은 시작 장벽 앞에 둔다. 작업 분배는 균등하며 결과는 콜백으로 받아 개수만 합산한다.
전역 정렬 단계는 없다. SQLite 3.54.1, 색인 형식 1, 584,236바이트다.
88개 DB의 SHA-256은 모두 `6644971dde7eab6e01b2342832947d4041a6ecdc2c0b401c3325971a952595f6`이며
매회 28,800범위다. 별도 읽기 전용 검사에서 각 스레드의 문서 ID·범위·질의 원자 순서를 스캔과 대조했다.
세 동시성 수준의 출력을 차례로 합친 SHA-256은 네 빌드 모두
`bf0b75241c554ea772c81356d38a29a41264a4fd43e05d27cbd5a0a58b85021e`다.

색인 구축은 I 373.613→F 371.462ms다. 준비된 단일 걷다 조회는 1.847→1.751ms,
걸었은 0.228→0.227ms, 희소 리터럴은 양쪽 0.032ms다. R·I·F 순으로 검색어 49·82·44개,
후보 ID 수집 0.612·0.939·0.543ms, 본문 조인 포함 0.908·1.244·0.834ms,
원문 검증 1.175·1.266·1.236ms다. 항상 885개 후보에서 900범위다.
실행 계획은 가상 테이블 MATCH 뒤 정수 기본키 조인이다. 별도 계측에서 F의 4개 연결 준비
0.737ms, 스레드 생성과 준비 2.538ms였다. 색인과 스캔을 연속 실행할 때 SQLite의 동시 할당
고점은 시작 직전 대비 1,424개, 2,074,144바이트 증가했다. 이 값은 한 번의 진단이다.
OS 파일 캐시를 유지하므로 물리 디스크의 완전한 cold 읽기 비용까지 추정하지 않는다.

재측정에서 기본 4스레드 색인 조회는 R 66.655, B 107.368, I 106.249, F 60.963ms로
R 대비 −8.54%다. 별도 단일 질의에서는 조사 이가 5.288→5.686ms(+7.53%),
이다가 33.322→35.490ms(+6.50%)다. I 대비로는 각각 +0.64%, +3.80%다.
이다는 스캔도 I 33.296→F 34.802ms(+4.52%)로 증가해 색인 대안 수만으로 설명할 수 없다.
단일 질의 비용은 32회 병렬 조회의 +5% 제안선과 구분한다.
다시 I·색인 변경만 적용한 c0cb8fbb9·F 순으로 21회 교대하니 이다의 색인 조회는
33.095·33.460·34.407ms, 스캔은 32.204·32.849·33.775ms다.
걷다 색인은 1.768·1.699·1.698ms다. 이다의 추가 비용은 공통 원문 처리 구간까지 나타나며
개별 함수의 기여는 분리하지 못했다. 이다를 반복 조회하는 사용처에서는 약 1.3ms의
추가 비용을 따로 판단해야 한다.

### 대용량과 정규화

| 입력 | R | M | B | I | F | F/R | F/I |
|---|---:|---:|---:|---:|---:|---:|---:|
| 100 MiB Raw 파일 무적중 | 140.810 | — | 152.070 | 152.402 | 50.191 | −64.36% | −67.07% |
| 1 GiB Raw 파일 무적중 | 1,367.131 | — | 1,484.766 | 1,488.889 | 438.471 | −67.93% | −70.55% |
| 1 GiB Text stdin 무적중 | 1,368.952 | — | 1,479.918 | 1,488.341 | 438.294 | −67.98% | −70.55% |
| 1 GiB Auto stdin 대한민국 | 1,432.585 | — | 1,553.748 | 1,551.516 | 711.793 | −50.31% | −54.12% |
| NFD | 55.241 | 55.935 | 57.459 | 57.283 | 56.326 | +1.97% | −1.67% |
| 혼합 동일 적중 | 52.171 | 52.311 | 55.369 | 55.116 | 54.790 | +5.02% | −0.59% |
| NFC | 52.033 | 52.045 | 52.276 | 52.121 | 52.218 | +0.36% | +0.19% |
| ASCII Literal | 7.516 | 7.500 | 7.491 | 7.641 | 7.726 | +2.80% | +1.12% |
| 자연문 JSON | 75.864 | 77.308 | 77.558 | 77.364 | 77.570 | +2.25% | +0.27% |
| 합성 동일 적중 | — | 113.489 | — | 113.754 | 113.921 | — | +0.15% |

완결 행 묶음에 리터럴이 없으면 행별 검색을 생략하고 대기 문맥을 확정한다. 빈번한 행 시작점 계산은
개행 위치를 사용한다. Raw 1 GiB의 F 범위는 436.688~448.016ms, RSS 중앙값은 I 10.250→F 10.359 MiB다.
무적중에는 첫 출력이 없다. Auto의 첫 바이트는 7.309→7.295ms, 출력은 895,762바이트다.
별도 계측 빌드로 ASCII·NFC·NFD·혼합, MiB당 0·1·32행 적중, 파일·stdin과 세 모드를
두 크기에서 조합한 144건의 동일 조건 출력이 일치했다. 100 MiB는 1,600회,
1 GiB는 16,384회 읽었다. 리터럴에서 정규화·역매핑 버퍼 할당은 0회다.
이 교차 검사는 작업량과 출력 검증이며 시간 표는 위의 개별 조건을 사용한다.

한글 자모로 시작하는 한글 토큰은 음절 단위로 합성하고, 정규화된 접두사까지 원문을 한 번 따라간다.
1,000행의 NFC·NFD·혼합에서 토큰 정규화 함수 진입은 15,992·11,003·15,993회,
접두사 복원은 0·1,000·1,997회다. 혼합에서만 추가 블록 조합 1,000회와
역매핑 벡터 최초 할당·증설 1,996회가 남는다. 동일 적중 혼합은 재측정에서도
R 52.527, I 55.342, F 55.070(54.805~55.712)으로 R 대비 +4.84%다.
NFD는 56.848→58.131(+2.26%)이다. 동시 빌드가 있었던 재현 도구 점검 표본은
`repeat.jsonl`에 분리했다. 혼합은 제안선 +3%를 넘었다. 혼합 탐색을 생략하면
뜯으니의 적중이 사라진다. 신규 반환 비용과 동일 반환 비용을 구분하고
혼합 입력의 추가 비용을 수용할지 결정해야 한다. 합성은 과거 0→3,000범위의
+105.47%와 같은 입력을 M·I·F에서 비교했다. 별도 macOS arm64 배포 구성에서는 R과
2.4.0 격리 사본의 첫 검색 48.583→48.673ms, 밀집 53.970→54.240ms,
자연문 79.017→80.753ms(+2.20%)다. 각 버전의 사전을 사용했다.
머지 후 공통 사전으로 재측정한 NFD는 R 57.439→F 58.432ms(+1.73%),
혼합은 R 54.157→F 56.700ms(+4.69%)다.

### WASM과 npm

Node 26.15.0에서 새 프로세스마다 기본 패키지를 가져와 `v:걷다`를 준비하고 한 문장을 검색했다.
반복 details는 공통 사전과 준비된 질의로 측정했다. B와 I의 WASM은 SHA-256이 같다.
Chromium은 빈 페이지에서 캐시 없는 로컬 HTTP gzip 응답을 읽고 모듈을 컴파일했다.

| 항목 | R | B | I | F |
|---|---:|---:|---:|---:|
| WASM 바이트 | 4,043,407 | 4,476,081 | 4,476,081 | 4,425,358 |
| 코드 섹션 | 3,288,424 | 3,537,529 | 3,537,529 | 3,537,753 |
| 데이터 섹션 | 745,062 | 927,071 | 927,071 | 876,119 |
| JS 바인딩 | 35,630 | 42,709 | 42,709 | 42,709 |
| gzip 본문 | 1,392,351 | 1,524,276 | 1,524,276 | 1,520,070 |
| 브라우저 전송 | 1,392,651 | 1,524,576 | 1,524,576 | 1,520,370 |
| 로드 / 컴파일 | 12.4 / 3.0 | 13.4 / 3.3 | 13.4 / 3.3 | 13.3 / 3.3 |
| Node 초기화 / 준비 | 19.909 / 194.999 | 20.061 / 85.994 | 20.061 / 85.945 | 20.043 / 86.139 |
| import부터 첫 반환 | 238.637 | 134.867 | 134.943 | 134.936 |
| 준비 후 첫 검색 | 16.876 | 19.762 | 19.748 | 19.685 |
| 반복 1,000회 | 32.041 | 32.124 | 32.040 | 32.224 |
| details 3,000회 | 310.769 | 301.777 | 302.634 | 294.446 |
| 직렬화 / 파싱 | 10.566 / 32.766 | 12.325 / 36.890 | 12.306 / 36.455 | 12.320 / 36.427 |

F의 npm 압축본은 15,196,472바이트로 R 16,253,451바이트보다 작다.
WASM gzip은 R보다 127,719바이트 크고 I보다 4,206바이트 작다. 데이터 섹션 감소가
모두 전송량 감소로 이어지지는 않는다. 이전 문자열 풀 실험의 압축 이득이 작아 추가로 적용하지 않았다.
첫 반환은 R 대비 43.46% 빨라졌다. 준비 후 첫 호출과 3,017→3,583바이트의 결과 변환은 더 비싸다.
F의 첫 반환은 134.490~140.028ms, details는 289.426~305.330ms다.
227쌍 처리량은 R 4,664.68→F 4,434.83건/초이며 반환 수도 1,249→1,465로 다르다.
동일 반환 교대 비교는 I 4,414.32→F 4,430.13건/초다.
I 대비 반복 1,000회 +0.57%, details −2.71%로 제안한 2% 악화 범위 안이다.
브라우저 전송 증가와 Node 시작 이득을 함께 고려해 현재 압축 크기를 수용하는 방안을 권고한다.

## 패키지와 게시 조건

### 문서 CLI

F의 [main 실행](https://github.com/kfind-project/kfind/actions/runs/50046102086)에서
`cargo build --locked --release -p kfind-documents -p kfind-cli --bin kfind-documents --bin kfind`와
`python3 tools/release/documents.py`를 실행했다. 별도 경로에 압축을 풀고 주 CLI를 복사해
PATH와 HOME, 사전·임시 디렉터리를 격리했다. 공백과 한글이 있는 경로에서 각 설치본의
`kfind --documents --json --literal 평가 FILE`은 HWPX·DOCX·PDF에서 각각 1건과 종료 0,
미적중 질의는 각각 0건과 종료 1을 반환했다. HWPX에 `--isolate --max-extract-bytes 1`을
적용하면 Limit, 손상 PDF에 `--isolate`를 적용하면 오류로 종료 2였다. 40/40건에서
예상 결과와 일치하고 임시 잔여 파일은 없었다. 일반 출력·count·JSON 좌표도 통과했다.

| ID | OS·CPU와 설치 로그 | 압축 바이트 | tar 항목·실행 모드 | 압축본 SHA-256 |
|---|---|---:|---|---|
| DOC-01 | [Ubuntu 24.04 x64](https://github.com/kfind-project/kfind/actions/runs/50046102086/job/154280436475) | 4,553,705 | 294 / 0755 | `b05e969ce0fb4130bdfd173a18372315c7cb75f0417a69cc3a0de002ed3dd16d` |
| DOC-02 | [Ubuntu 24.04 arm64](https://github.com/kfind-project/kfind/actions/runs/50046102086/job/154280437065) | 4,515,473 | 294 / 0755 | `e1d70c3c7d2db31a835ed0e61ddb56a3e3edd62b8fa55449df19b949bb4fe66a` |
| DOC-03 | [Windows Server 2025 x64](https://github.com/kfind-project/kfind/actions/runs/50046102086/job/154280436978) | 3,869,759 | 296 / 0777 | `8230596794d42c5a841b6ea89179741de680d1f997ce704037061f535ed93be7` |
| DOC-04 | [macOS 15.8.3 Intel](https://github.com/kfind-project/kfind/actions/runs/50046102086/job/154280437056) | 4,244,379 | 294 / 0755 | `a325dc05a88c965ead150b538b79228dc0676b5816e01eafe525cd4260dd8387` |
| 대조군 | [macOS 15.8.3 arm64](https://github.com/kfind-project/kfind/actions/runs/50046102086/job/154280437328) | 4,053,434 | 294 / 0755 | `c3a1405bdba382f2a108fa03f346d238eac3f9a92c21aae84625df117af70749` |

모든 로그의 커밋·트리가 F와 같다. 내려받은 압축본 5개의 SHA-256을 이 실행의 로그와
체크섬 파일에 대조했다. 교차 검증 보고서에 수록한 별도 실행의 압축본과 구분한다.

### C SDK와 Python

[Native SDK main 실행](https://github.com/kfind-project/kfind/actions/runs/50046091175)은
F에서 버전과 리소스를 읽고 타깃별로 보정한 wheel로 SDK를 구성한다.
각 로그에는 C·C++ 실행, 설치한 Python 패키지와 CLI, Python 3.10·3.15 검사가 있다.
Linux에서는 3.11~3.14도 검사한다.

| 구분 | 설치 실행 |
|---|---|
| REL-05 | [Linux x64](https://github.com/kfind-project/kfind/actions/runs/50046091175/job/154281135035) |
| REL-06 | [Linux arm64](https://github.com/kfind-project/kfind/actions/runs/50046091175/job/154281135097) |
| REL-07 | [Windows x64](https://github.com/kfind-project/kfind/actions/runs/50046091175/job/154281135234) |
| REL-08 | [macOS Intel](https://github.com/kfind-project/kfind/actions/runs/50046091175/job/154281135139) |
| 대조군 | [macOS arm64](https://github.com/kfind-project/kfind/actions/runs/50046091175/job/154281135026) |

[수집 작업](https://github.com/kfind-project/kfind/actions/runs/50046091175/job/154289199076)에서
생성한 두 manifest의 내용과 F의 SHA를 확인했다. manifest SHA-256은
`3234bb6b8fa89f9611827e4d7d1e23daf3eb49afef012b97957d93bceda425c6`이다.
SDK 5개와 wheel 5개를 내려받아 크기·체크섬을 다시 대조했다. 릴리스 도구 테스트 25건과
실제 wheel을 사용한 오프라인 복구 검사를 통과했다. PyPI 응답을 모의해 빈 경우 5개,
2개가 있으면 3개, 모두 같으면 0개를 선택했다. 해시 충돌은 ValueError,
다른 태그 SHA는 원격 요청 전에 AssertionError로 거절했다.

F의 `git archive`를 두 디렉터리에 따로 풀고 각 사본에서 `release.py set-version`,
`scripts/build-component-resource.sh --refresh-checksum target/component`,
`build_native.py`, wheel 빌드와 delocate, `sdk.py dist`, `check_native.py sdk`,
`check_native.py`, `twine check --strict`를 실행했다. macOS arm64에서 C11·C++17과
Python 설치·실행을 확인했다. 2.3.0 성분 자료를 넣은 최초 RC 검사는 엔진 초기화 시
버전 불일치로 코드 4를 반환했다. 새 버전으로 만든 자료로 재검증한 결과는 아래와 같다.

| 사본 | native | wheel | PyPI 조건 | 성분 SHA-256 |
|---|---|---|---|---|
| 2.4.0-rc.1 | 활성 | 2.4.0rc1 | 제외 | `f4b54712b4af7e716bd2b71474efc563fb42d1d0936977f2775e0e08076b725f` |
| 2.4.0 | 활성 | 2.4.0 | 대상 | `aebe26a38d3287d45d4cbc9dc172cccaa46f323fedf2942867f5b9ab470e9d54` |

로컬 wheel의 SHA-256은 RC `51755b4f6f073cdeef066ca5f6278fa2aad0baaecf1a6af47c73a2d8e4606fc3`,
안정판 `e25ac01cd55c88237a75538677cbf2fee04a2bf4137bdad49b640af62921ae68`이다.
SDK는 각각 `b90591f5dcf99128afb95d8d5f2c85f1dc1ac642a7d8517b065f78f41d7276d1`,
`c19b04e6f42d0e7f6d54b77edce4ad0593869e26ce6e68fc7728a41859de0354`다.
원격 비게시 검사는 F의 저장소 버전 2.3.0으로 패키징한다. 실제 출시 때는 해당 태그의
버전과 성분 해시로 모든 플랫폼을 빌드하고 그 manifest를 사용한다.

## 릴리스 노트 초안

한글 완성형과 분해형이 섞인 입력의 검색과 어미 범위를 개선하고, 합성·보조 용언의
분석 근거를 제공한다. 긴 파일의 리터럴 무적중 검색에서 반복 탐색을 줄인다.
SQLite는 중복 색인 조회를 줄이고 NULL·빈 결과에서도 시간 예산을 확인한다.
DB 검색 중지 후 마지막 완료 문서의 다음 행부터 재개한다. 처리 도중 중지한 행은 다시 읽는다.
문서 CLI는 일반 출력의 제어 문자를 이스케이프하고 JSON 원문 좌표를 보존한다.
Python 패키지와 C SDK를 추가한다. CLI·문서 확장·성분 리소스는 같은 버전을 사용한다.

## 재현 환경

동일 저장소의 별도 worktree를 사용한다. `R M B I F`는 표의 각 release CLI 경로,
`D`는 고정 사전 디렉터리, `T`는 고정 질의와 원문이 있는 smart-6000의 target,
`A`는 최초 감사 입력, `O`는 비공개 출력 디렉터리다. 검수 자료는 원문을 포함한다.
CLI 출력에 기록되는 경로까지 재현하려면 원래 위치에서 `T=../../target/smart-6000/target`을 쓴다.
Python 3의 기본 모드에서 검증한다. 패키지 및 성능 검사는 Node 26.15.0, wasm-pack 0.15.0,
Rust 1.97.0과 같은 사전 파일을 사용한다.

```sh
G=tools/morph-compare/predicates/grammar
cargo build --locked --release -p kfind-cli --bin kfind
cargo build --locked --release -p kfind-cli --features structured-profile --example candidate_trace
python3 "$G/test_release_review.py"
python3 "$G/release_ledger.py" "$T" "$HISTORY" "$STRICT" "$OUTSIDE" "$A/diff.jsonl" "$R" "$F" > "$O/ledger.jsonl"
python3 "$G/release_review.py" "$O/ledger.jsonl" target/release/examples/candidate_trace "$T/pred-data" > "$O/final-review.jsonl"
node scripts/check-smart-boundaries.mjs "$F" "$D"
cargo test --locked --release -p kfind-sqlite --features bundled -p kfind-matcher -p kfind-search
cargo build --locked --release -p kfind-sqlite --features bundled --example managed_measure
scripts/benchmark-run.sh run --name indexed -- target/release/examples/managed_measure "$NEW_DB" --scale
scripts/benchmark-run.sh run --name cli -- python3 scripts/benchmark-release-search.py "$KAIST" "$D" "$R" "$M" "$B" "$I" "$F"
scripts/benchmark-run.sh run --name steady -- node "$G/steady.mjs" "$D" "$R_NPM" "$B_NPM" "$I_NPM" "$F_NPM"
python3 -m unittest discover -s tools/release
```

`HISTORY`는 loss.tsv가 있는 path-review, `STRICT`와 `OUTSIDE`는 B의
strict/ledger.jsonl과 review/outside.jsonl이다. `NEW_DB`는 실행마다 새 파일명이다.
`KAIST`는 ko_kaist-ud-test.conllu이며 SHA-256은
`fd94dc89afb01d1f7f340a46d567e0f27ae6903a70d7b6f650b49f7427f83b97`이다.
1 GiB 입력의 SHA-256은 `f0e40d4efd530286359e92fe7b216c17319bc8c8ee4b292dc207d8c966303851`이다.
문어·사전·발언 순으로 hold.txt SHA-256은 다음과 같다.

- `b89983b459c358d082a55fed9c433f91cc36f487a0d80f36ebe190e1772a8cdc`
- `8057187532e9b0185b9164f5114b89b4502bd76a9acdac8e63894f49947daa9a`
- `da47ce03e4cf427f8c0a47583684733dead900053bd78ce4bd3de572e61d6dc9`

F 머지 후 재생한 원장 SHA-256은 머지 전과 같은
`fe6769a98b808a38c5bee0a5c4e323ec8175cd1dd55cb9cc441c42f7d3d5f04c`다.
교체 중 기존 판정을 그대로 가져오지 않은 발언 15552행은 줄다의 주셨에 잖아요가,
13938행은 하다의 했에 잖아요가 붙었다. 단독 질의 유보는 계속 적용한다.

## 원시값과 확인 범위

로컬 `output/kfind-2.4.0-followup.tar.gz`에는 검증용 SHA256SUMS와 다음 자료를 보관한다.
57개 파일을 다시 읽어 검증한 묶음의 SHA-256은
`ac11709206d68e6e4f88403d0ae6cf093c24e03ba6c071ff2674fa5f877ed762`다.
원문이 포함된 판정 전후의 전체 JSONL과 바이너리는 별도 로컬 경로에 둔다.

| 자료 | 내용 |
|---|---|
| decisions.jsonl | 문서 내 행과 식별자, 원문 해시, 전후 좌표, 질의와 판정 근거 |
| sql-final.jsonl, sql-confirm.jsonl, isolate.jsonl, proof.log | 구축·조회·CPU, 재측정, 색인 변경 분리, 스캔과 동시 조회 순서·할당 대조 |
| cli.jsonl, again.jsonl, quiet.jsonl, counters.jsonl | 입력 해시, 첫 바이트·총시간·RSS, 재측정과 별도 계측 |
| delivery.jsonl, web.jsonl, start.jsonl, steady.jsonl | 버전별 사전 적용 CLI, Chromium, 첫 호출, 준비된 JS 검색 |
| throughput.log, throughput2.log | R·F와 I·F의 227쌍 처리량 |
| doc-hashes.txt, native-manifest.json, native-hashes.txt, native-recovery.log | 원격 압축본 대조 및 복구 결과 |

원시값의 CLI·SQLite는 `i=0`이 예열이고 정상 표본 중 큰 값도 유지했다.
단일 SQLite 질의는 실행별 첫 순회를 빼고 8회씩 비교했다. CLI RSS는 macOS의
`wait4` 최대 상주 바이트, 시간은 최초 출력과 프로세스 종료까지의 나노초다.
별도 계측은 정상 빌드 시간에 포함하지 않았다. 성능 원본과 판정 자료는 공개 저장소에 포함하지 않는다.
