# 2026-12-17 안정판 대비 검색 결과와 플랫폼 교차 검증

[최초 감사](2026-12-17-release-readiness.md)와 [통합 전 기록](2026-12-17-integrated-release.md)의
판정 시점을 구분한다. 기준 R은 공개 v2.3.0, M은 혼합 표기 수정 직전, B는
51aef19ee8bb4de618a0f5c29331e3e3d2641769다. B는 최초 감사의 A에 점검 문서만 더했다.
[정확성 수정 #1780](https://github.com/kfind-project/kfind/pull/1780)의
[머지 큐](https://github.com/kfind-project/kfind/actions/runs/50040227777)와
[Pages](https://github.com/kfind-project/kfind/actions/runs/50041224999)의 실행 SHA는
I `234f8cfc5865f88b6db67b5ba971ec30b745bb1b`이고 트리는
`2ae900d070592e4201f86ab9c7b6ca60b08feda4`다. 사전 헤더 진단, 문서 CLI,
DB 중단·재개와 직접 조회 시간 제한 수정이 포함된다. 설치한 npm의 search.js를
트리와 대조하고 test-policy.mjs 및 test-policy-errors.mjs를 엄격한 거부 처리로 실행했다.
세 DB의 중단 후 마지막 검증 ID 1과 재개 결과는 통합 전의 동일 코드 실행 기록을 참조한다.

## SQLite 병렬 조회

초기 원시값 `managed-reverse.jsonl`의 예열 뒤 21회에서 R 57.390833ms와 I와
제품 코드가 같은 L 84.482958ms를 대조했다. 증가율은 47.21%다.
M 57.828792ms에서 혼합 표기를 지원하는 A 83.925667ms 사이에 증가했다.
[색인 변경 #1783](https://github.com/kfind-project/kfind/pull/1783)은
같은 OR 안에서 더 짧은 접두사로 이미 조회하는 행의 중복 검색어를 줄였다.
색인 형식 1과 4,096문서, 584,236바이트의 DB SHA-256
`6644971dde7eab6e01b2342832947d4041a6ecdc2c0b401c3325971a952595f6`은 같다.

같은 v:걷다 질의를 32회 실행한 별도 교대 실험이다. 각 스레드가 읽기 전용 연결을
하나씩 열고 동시에 시작한다. 파일 캐시를 유지하고 새 프로세스에서 연결을 다시 만든다.
예열 1회 후 21회의 전체 완료 시간 중앙값(ms)이다. 각 행은 모두 28,800개를 반환했다.

| 스레드 | R | I | 후보 | 후보/R | 후보/I |
|---|---:|---:|---:|---:|---:|
| 1 | 74.346 | 89.990 | 73.688 | −0.89% | −18.12% |
| 2 | 61.543 | 80.453 | 58.624 | −4.74% | −27.13% |
| 4 | 74.920 | 114.209 | 59.481 | −20.61% | −47.92% |

두 성능 변경을 함께 적용한 보조 실험은 동일 스냅샷에서 1·2·4·8스레드로 총 32회와
스레드당 8회를 각각 실행한다. 혼합 조건은 걷다·걸었·조사 이·괄호 OR 복합 질의를
스레드별로 시작점을 바꿔 순환한다. 14개 색인 조건에서 R 대비 −10.16~+4.61%,
I 대비 −41.02~−5.98%다. 같은 질의 4스레드 32회의 R·I·후보는 각각
84.15·119.59·78.29ms이고 후보의 범위는 61.71~96.00ms다. 전체 스캔은
35.94·41.72·39.46ms로 R 대비 9.79% 느리다. 전 조건을 한 프로세스에서 실행한
CPU 시간은 4.68·5.84·4.72초, 최대 RSS 중앙값은 20,725,760·22,511,616·21,823,488바이트다.
RSS는 R 대비 5.30% 높고 I 대비 3.06% 낮다. 연결별 할당량은 분리하지 못했다.

FTS5 가상 테이블 MATCH 후 정수 기본키로 본문을 읽는다. 단일 조회의 R·I·후보
검색어는 49·82·44개다. 후보 ID 수집 0.612·0.939·0.543ms, 본문 복사를 포함한
조인 0.908·1.244·0.834ms, 수집한 원문의 검증 1.175·1.266·1.236ms다.
모두 885문서 126,291바이트를 검증하고 900개를 반환했다. 조인은 ID 수집과 중복되는
별도 실행이다. I의 4스레드 표본에서 SQLite 메모리 할당·해제 중 뮤텍스 대기를
관측했다. 대기 표본 수로 전체 지연의 원인별 비율을 추정하지 않았다.

## 대용량 출력과 좌표

Apple M1 Max, macOS 26.6.2, Rust 1.97 release, 스레드 하나와 공통 자료를 사용했다.
전역 측정 잠금을 잡고 새 프로세스로 예열 1회 후 100 MiB는 21회, 1 GiB는 5회
R·I·후보의 실행 순서를 교대했다. 표의 단위는 전체 벽시계 시간의 중앙값(ms)이다.
고정 입력은 KAIST 시험 문장의 대한민국을 국가로 바꾼 뒤 1 MiB마다 질의 행을
0개, 1개 또는 32개씩 넣고 남는 부분을 공백과 줄바꿈으로 채웠다. 혼합 표기는
대한과 민국을 각각 NFC와 NFD로 쓴다. 밀집 구간은 각 블록의 맨 앞이다.
표기·경로·밀도를 함께 바꾼 보조 실험이므로 각 행 안에서만 비교한다.

| 크기와 출력 | 표기·경로 | R | I | 후보 | 후보/R | 후보/I |
|---|---|---:|---:|---:|---:|---:|
| 1 GiB count | NFC Raw stdin 무적중 | 362.57 | 362.18 | 361.87 | −0.19% | −0.08% |
| 1 GiB JSON | NFC Raw stdin 무적중 | 1390.48 | 1477.74 | 432.33 | −68.91% | −70.74% |
| 1 GiB JSON | NFD Text 파일 희소 | 1350.63 | 1366.67 | 767.40 | −43.18% | −43.85% |
| 1 GiB JSON | 혼합 Auto 파일 밀집 | 1437.02 | 1499.47 | 720.98 | −49.83% | −51.92% |

`large-proof.py`가 블록 내 위치로 행 번호와 절대 바이트 위치를 계산하고 기대 레코드를
직렬화했다. 두 크기, 세 입력, count와 JSON, 세 빌드의 36개 기대 SHA-256이 매번
출력과 일치했다. 1 GiB에서 0·1,024·32,768행이며 양성 행마다 정확히 한 범위다.
혼합 JSON은 14,277,714바이트에서 14,965,842바이트로 늘었다. 차이는 범위마다 추가된
`"fine_pos":"literal",` 21바이트다. 종료 코드는 무적중 1과 적중 0이며 부분 반환은 없다.

[검색 변경 #1784](https://github.com/kfind-project/kfind/pull/1784)의 원래 KAIST
1 GiB 리터럴 시험에서 R·I·후보는 Raw 파일 무적중 1367.13·1488.89·438.47ms,
Text stdin 무적중 1368.95·1488.34·438.29ms, Auto stdin 대한민국
1432.59·1551.52·711.79ms다. 후보의 최솟값~최댓값은 각각 436.69~448.02,
437.10~445.60, 710.98~719.29ms다. 완결 행 묶음에서 리터럴이 없을 때 행별 탐색을
줄이고 개행 위치로 행 번호를 계산한다. 양성 JSON의 첫 바이트는 NFD 7.71ms와
혼합 7.66ms로 R 대비 각각 −0.04%, −0.50%다.

단일 1 GiB 검색은 후보가 표본 수집 전에 끝나 같은 파일을 양쪽에 네 번 지정했다.
macOS sample의 1초간 1ms 간격 관측에서 matches_grouped가 스택 맨 위에 있던
횟수는 I 486, 후보 226이었다. 후보에서는 UTF-8 검증 159회와 파일 읽기 137회도
관측했다. 이는 정해진 시간 동안의 표본으로, 바이트당 비용과 구별한다.

별도 Smart 혼합 1,000행은 같은 반환에서 52.17·55.12·54.79ms다. R 대비
5.02% 느려 2.62ms가 남았다. 자모를 한 번씩 조합하는 변경은 같은 입력에서 I 대비
0.59%를 줄였다. 혼합 표기를 건너뛰면 기존 누락이 돌아온다. 0행에서 1,000행으로
회복한 입력은 47.89·73.94·73.33ms로 구별한다.

## npm과 브라우저

Node에서 공개 패키지 R과 로컬 tarball I·후보를 따로 설치했다. 자동 자원 선택,
v:걷다와 길을 걸었다. 한 문장을 사용했다. 새 프로세스에서 모듈 로딩부터 첫 결과까지
예열 1회 후 21회 교대 측정했다. 첫 결과는 각각 238.55·134.77·135.69ms로
후보가 R보다 43.12% 빠르고 I보다 0.68% 느리다. 후보 범위는 134.61~140.44ms다.
질의 준비는 195.11·85.90·86.74ms로 줄었다. 준비 후 첫 호출 자체는
16.86·19.74·19.77ms로 늘었다. 같은 질의 1,000회는 32.01·32.18·32.29ms다.
최대 RSS 중앙값은 234.59·249.70·249.25MiB로 R 대비 6.25% 증가했다.
후보 tarball 15,196,472바이트의 SHA-256은
`ef5921d4f8126965f8f5e815711a0713d1294c5000c9bed72d0e46318aef6317`이다.

기본 WASM은 R 4,043,407, I 4,476,081, 후보 4,425,358바이트다.
R 대비 코드 영역이 249,329바이트, 데이터 영역이 131,057바이트 늘었다.
브라우저 전송은 1,392,651·1,524,576·1,520,370바이트다. 로딩 중앙값은
12.4·13.4·13.3ms, 컴파일은 3.0·3.3·3.3ms다. 초기 전송량과 RSS 증가는
브라우저와 메모리 제약이 있는 소비자의 비용으로 남는다.

## Smart 결과 계약

[검색 사양](../../specs/matching.md)의 원문 좌표, 활용 접속과 성분 경계를
[기존 판정](2026-12-17-smart-6000.md)에 연결했다. 동일 3,363질의의 R 138,216범위와
후보 132,517범위를 원문 행, 대안 번호, token과 core의 UTF-8 시작·끝으로 비교했다.
공통 130,479범위는 순서와 절대 위치가 같다. 두 쪽 모두 별도 대안 번호, 중복 좌표,
부분 반환은 0건이다. 293질의는 범위가 달라졌고 891질의는 세부 정보만 달라졌다.

- 419개 교체 모두 token 시작점과 core가 같고 끝이 늘었다. 발언 22350행의 가다
  [161,170)은 넘어가셔서는의 보조사까지 [161,173)으로 확장됐다. 이 한 곳과
  격식체 뒤 만·마는 184개, 과거 뒤 잖아·잖아요 159개, 했다잖아요의 인용 축약
  2개와 합성 용언 73개를 원문과 반환 경로로 대조했다.
- 1,619개 추가 중 1,618개는 같은 위치의 채택된 프로그램을 추적했다.
  사전 210행의 닫다는 달아 [13,19)에서 후행 나다까지 [13,25)로 확장된다.
  나가다·나오다·나서다의 합성 성분과 따라서의 서다처럼 다른 해석과 겹치는
  반환을 포함한다. 이 수치는 정확도 개선 건수와 구별한다.
- 7,318개 삭제 중 6,798개는 같은 위치와 길이에서 경쟁 제약 위반 증거가 있다.
  하나의 범위에서 두 프로그램 이상이 탈락할 수 있다. 기술 서술 55행의 두 가지에서
  가지 [31,37)는 수량 표현 안의 연결형 제약에 해당한다.
- 나머지 520개는 같은 길이로 생성된 뒤 배제된 338개와 해당 길이의 후보가
  생성되지 않은 182개다. 위치별 어절을 추출해 가까운의 까, 메서드의 서,
  제기되다의 제기되, 파생어 수삽하다의 하다 등 어절 내부 경계와 동사 현재형
  접속을 구분했다. 크다고와 크구나는 동사 크다에 요구되는 큰다고와 크는구나의
  접속 조건을 충족하지 않는다. 경쟁 제약 추적과 독립 문법 판정은 구분한다.

별도 판정 원장의 삭제 7,318개는 기존 판정 409개, 규칙 대조 6,549개,
원문별 판독 360개다. 마지막 360개는 자료·질의·원문 해시·구간으로 식별한 17개
근거 묶음의 ID를 대조했다. 예를 들어 메시를 메다의 높임으로 분석하면 선어말 어미
뒤에 필수 어미가 없다. 돌려받다의 돌려를 돌다의 의도 연결형으로 분석하면 후행
용언이 요구하는 연결형과 맞지 않는다. 물고기에서는 연결 어미 고에 명사형 기를
직접 붙일 수 없다. 이 분류는 현재 자료의 계약 검수이며 독립 평가의 정답은 유지한다.

공통 범위 전부에 fine_pos가 추가됐다. 이 중 3,753개에서 분석 근거 수도 바뀌었다.
3,697개에 7,307개 근거가 붙었으며 그중 7,266개는 structural.compound-verb다.
56개에서 104개 근거가 사라져도 같은 좌표의 다른 근거는 남았다.

[단독 질의 결정](../decisions/2026-12-17-smart-predicate-boundaries.md)의
사전 576·600, 발언 1967 및 복합 질의 보호는 `scripts/check-smart-boundaries.mjs`로 확인한다.
단독 질의 실수요 변화 또는 새 구조 손실이 재검토 조건이다.
[예비 평가](2026-12-17-integrated-release.md)의 12문서 자체 검수와 동결 정답을 유지하며
독립 주석·불일치 조정과 도메인 확대는 출시 후 과제다.

## 출시 전 판정

**조건부 가능**. 필수 검증 10건을 해소했다. 원격에서 확인한 출시 차단 결함은 0건이다.
제안 버전은 2.4.0이다.
원문 결과와 패키지 호환성은 아래 범위에서 통과했다. 성능은 대용량 리터럴과
병렬 색인 조회의 목표를 충족했다. 동일 적중 혼합 Smart의 약 2.6ms 추가 비용과
기본 WASM 전송량, 반복 실행 메모리 증가는 유지할 기능과 함께 수용을 권고한다.
게시 절차는 비게시 단계까지 검증했다. 실제 버전 변경과 게시 전에는 해당 버전의
산출물 이름과 해시를 다시 고정한다.

| ID | 플랫폼과 검사 | 실행 근거 |
|---|---|---|
| REL-01 | Linux x64 문서 | [설치 실행](https://github.com/kfind-project/kfind/actions/runs/50044618704/job/154275326483) |
| REL-02 | Linux arm64 문서 | [설치 실행](https://github.com/kfind-project/kfind/actions/runs/50044618704/job/154275326471) |
| REL-03 | Windows x64 문서 | [설치 실행](https://github.com/kfind-project/kfind/actions/runs/50044618704/job/154275326395) |
| REL-04 | macOS x64 문서 | [설치 실행](https://github.com/kfind-project/kfind/actions/runs/50044618704/job/154275326477) |
| REL-05 | Linux x64 SDK·wheel | [C와 Python](https://github.com/kfind-project/kfind/actions/runs/50043254840/job/154272092616) |
| REL-06 | Linux arm64 SDK·wheel | [C와 Python](https://github.com/kfind-project/kfind/actions/runs/50043254840/job/154272092463) |
| REL-07 | Windows x64 SDK·wheel | [C와 Python](https://github.com/kfind-project/kfind/actions/runs/50043254840/job/154272092525) |
| REL-08 | macOS x64 SDK·wheel | [C와 Python](https://github.com/kfind-project/kfind/actions/runs/50043254840/job/154272092476) |
| REL-09 | 9,356개 결과 변경 | [원문 좌표와 판정 경로](https://github.com/kfind-project/kfind/pull/1785), 위 계약 대조 |
| REL-10 | 제품 트리 필수 검사 4개 | [PR](https://github.com/kfind-project/kfind/actions/runs/50043233604), [머지 큐](https://github.com/kfind-project/kfind/actions/runs/50044565819) |

문서 검사는 `python3 tools/release/documents.py`, SDK는 `python tools/release/check_native.py sdk`,
wheel은 Python 3.10·3.15에서 `python tools/release/check_native.py`로 실행한다.
Linux는 3.11~3.14도 검사한다. C 소비자 링크와 실행, Python import·검색,
CLI와 자원 검사 후 [산출물 수집](https://github.com/kfind-project/kfind/actions/runs/50043254840/job/154280052407)에서
다섯 대상의 체크섬과 wheel 메타데이터를 대조한다.
필수 검사는 Format and lint, Test (ubuntu-24.04), Site lint, Rust 1.97이다.
머지 그룹이 생략하는 Windows·npm·사이트 빌드 등은 PR에서 실행했다.
검증 도구를 더한 [머지 그룹](https://github.com/kfind-project/kfind/actions/runs/50045653958)
`0a74fd0dc93ec4ac4598e9ecddf9c2b137bea626`도 통과했다. 트리는
`3db87686f071d5f8243db9968a5bb4c1c88100fd`다. 제품 코드와 빌드 입력은 같다.
통합 후 문서 변경은 문서 전용 검사를 적용한다.

## 실행 트리와 재현 자료

성능 후보의 제품 트리는 [머지 그룹](https://github.com/kfind-project/kfind/actions/runs/50044565819)
`566034b2c5108eb422c7e49108cbb17451a03cb1`의
`bd6bda26ac6f38ce9ffce163081f21772cf18c28`이다.
검색·npm 빌드와 [비게시 SDK](https://github.com/kfind-project/kfind/actions/runs/50043254840)는
`078657c21338b7757ccd0fbc7c40a684e2274293`이다. 두 커밋의 차이는 SQLite
플래너와 계측 예제, 문서 패키지 검사와 워크플로 네 파일이다.
SDK와 wheel에는 SQLite 크레이트가 들어가지 않는다.
[문서 설치 검사](https://github.com/kfind-project/kfind/actions/runs/50044618704)는
머지 그룹 SHA에서 통과했다. [주 CLI 연동](https://github.com/kfind-project/kfind/actions/runs/50040020862)과
[일반 출력·JSON](https://github.com/kfind-project/kfind/actions/runs/50041402190) 검사를 합쳐
다섯 플랫폼에서 PDF·DOCX·HWPX의 정상·무적중, PDF 손상, HWPX 손상과 상한 오류를 확인했다.
Windows는 파일명 제약에 따라 제어 문자를 본문에 넣고 Unix에서는 파일명에도 넣는다.

최초 감사 원문은 로컬에 둔다. 재현 묶음에서 `actual.jsonl`은 SQLite 최종 비교,
`scale.jsonl`은 접두사를 인코딩 전에 줄인 별도 실험이다. 후보는 F, 정확성 통합은 I다.
`follow/cli.jsonl`과 `follow/sql.jsonl`의 C는 I, B는 A다. I와 L의 제품 코드,
A와 B의 제품 코드는 각각 같다. H는 현행 관리 색인과 같은 형식의 측정 자료가 없다.
기본 모드 H 비교와 배포 채널, 복구 절차는 [통합 전 기록](2026-12-17-integrated-release.md)을 참조한다.

```sh
scripts/benchmark-run.sh status --json
scripts/benchmark-run.sh doctor
scripts/benchmark-run.sh run --name final-scale -- python3 target/scale.py FIR
scripts/benchmark-run.sh run --name supplemental-large -- python3 target/large.py
python3 target/large-proof.py
scripts/benchmark-run.sh run --name final-npm -- node target/profile-final.mjs
python3 target/metadata.py target/perf-cli
python3 target/origins.py
python3 target/extensions.py
python3 target/crosscheck.py
python3 target/rates.py
```
