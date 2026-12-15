# Native CLI 성분 사전 검증 비용

기준은 6ac42131e5b8c5bdcf043f7cad660e0bc817a4d6, 병렬 검증은
a58e1ff8be8002f966bc6afc71889be361e578fe, 도움말·회귀 포함 후보는
c0becf0219cd1b14b99d0331d96de290fd4b2184다. Apple M1 Max 32 GiB,
macOS 26.6.2 arm64, Rust 1.97.0, Python 3.13.18, Node 26.15.0을 사용했다.

## 설치 자료와 실행 조건

2.3.0 KFC는 37,321,433바이트다. SHA-256은 다음과 같다.

| 자료 | SHA-256 |
|---|---|
| KFC | `22da7fe51932b6173df3eb6392e100d81168fe60c20dda741ff58c99f681b3e1` |
| 전체 품사 | `83dbefd455b04d9e8a00e059f34711ec6e31cfb9dcf4f48a72f27c12654a94d0` |
| 보강 용언 | `c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03` |
| 문형 | `3416d1f17761dc0d8a5c8215dc0890257553b73abcefbd5af3959173f13b4e83` |
| [반복 원문](assets/embedded-predicates/cost.txt) | `cf88a31aa54962d8dafd5a06b48c4f2fdb8f08b7740b095ffcb3b207a4e9f1c8` |

보고서가 있는 checkout에서 아래 명령으로 준비한다. 사전과 실행 파일은 별도 경로에 둔다.

```bash
set -euo pipefail
p=$PWD/docs/benchmarks/assets/component-startup
mkdir -p target
git worktree add --detach target/kfc-clean 6ac42131e
build=(cargo build --locked --release -p kfind-cli --features robust,contextual-evidence)
(cd target/kfc-clean && "${build[@]}")
cp target/kfc-clean/target/release/kfind target/kfc-base
"${build[@]}"
scripts/build-component-resource.sh
scripts/build-full-pos.sh
d=$PWD/target/p12-data
mkdir "$d"
ln -s "$PWD"/target/component-resource/morphology-component-compact.kfc "$d/"
ln -s "$PWD"/target/full-pos-resource/lexicon.bin "$d/"
ln -s "$PWD"/data/enriched/predicates.tsv "$d/predicates.enriched.tsv"
ln -s "$PWD"/data/frames/krdict.kfpf "$d/"
bins=(target/kfc-base target/release/kfind)
python3.13 -B "$p/check.py" "${bins[@]}" "$d"
scripts/benchmark-run.sh run --name component-startup -- python3.13 "$p/measure.py" "${bins[@]}" "$d"
```

## 단발 실행

[측정기](assets/component-startup/measure.py)는 같은 경로의 같은 파일을
`--threads 1 --no-pager --json --data-dir DIR -- QUERY PATH`로 읽는다.
OS 파일 캐시가 따뜻한 상태에서 새 프로세스 한 쌍 예열 후 12쌍의 순서를 교대했다.
최초 완전한 JSON 행, 프로세스 종료, wait4 사용자·시스템 CPU 합계는 ms,
최대 RSS는 MiB다. [원시 관측값](assets/component-startup/observations.jsonl)의
`stats`는 기준·후보별 위 네 항목의 중앙값·최소·최대다. `null`은 출력 없음이다.
출력은 한 쌍 안에서 경로까지 바이트 단위로 비교했다. 임시 경로를 포함한 SHA는 실행마다 달라진다.

| 조건 | 첫 행 기준→후보 | 종료 기준→후보 | 종료 변화 | CPU 기준→후보 | RSS 기준→후보 |
|---|---:|---:|---:|---:|---:|
| Embedded Broad 두 행 | 23.343→23.345 | 24.393→24.376 | −0.07% | 34.878→34.822 | 46.188→46.180 |
| 같은 명령 미적중 | — | 24.463→24.424 | −0.16% | 34.933→34.762 | 45.734→45.773 |
| 같은 명령 빈 자료 경로 | 6.953→6.945 | 7.343→7.345 | +0.03% | 6.132→6.106 | 10.430→10.445 |
| Minimal Broad | 6.954→6.923 | 7.345→7.313 | −0.44% | 6.102→6.066 | 10.438→10.438 |
| 기본 Smart | 47.001→47.018 | 48.473→48.458 | −0.03% | 58.678→58.537 | 64.375→64.445 |
| Standard Smart | 65.805→55.367 | 67.249→56.824 | −15.50% | 77.398→77.944 | 64.430→64.414 |
| Full Smart | 65.606→55.218 | 67.062→56.648 | −15.53% | 77.269→77.773 | 64.414→64.430 |
| Standard Broad 보조 용언 128행 | 66.734→56.305 | 68.799→58.390 | −15.13% | 79.418→79.963 | 64.992→64.922 |

23개 조건 중 나머지 20개의 종료 중앙값 변화는 ±0.75% 이내다.
1 MiB 미적중은 37.523→37.801ms, 300개 미적중 파일은 30.955→30.971ms였다.
`없는 과일은 없다. ` 128회는 25.325→25.375ms, `봐줬다.` 128행은 25.552→25.465ms였다.
보조 용언을 2,048개 채움 행의 앞·중간·끝에 둔 후보는 27.188·26.922·27.687ms였다.
입력 재순회와 앵커·원문 변환 변경이 없어 1 GiB Auto 실험은 적용하지 않았다.

## 적재와 조회

아래 패치는 각각 기준과 후보의 별도 계측 빌드용이다. 출력 비용을 시간 비교에서 분리했다.

```bash
for pair in 6ac42131e:trace c0becf021:candidate; do
  name=${pair#*:}
  dir=target/probe-$name
  git worktree add --detach "$dir" "${pair%:*}"
  (cd "$dir" && git apply "$p/$name.patch" && "${build[@]}")
  python3.13 -B "$p/trace.py" "$dir/target/release/kfind" "$d"
done
```

`없다`의 atom 0은 Any, 내장 형용사, 고급 기능 꺼짐이다. 62개 중 0부터 센
38·39번 `PredicateContinuation::AOrEo`가 붙여 쓴 보조 용언 확장을 허용해 Optional이다.
두 행에서 앵커 적중 6회, 후보 판정 3회, 확장 진입과 조회 각 0회였다.
설치 여부에 따라 58개 앵커의 내용과 투영 여부가 같았다. 프로그램이 8개를 넘어
정확 토큰 그래프는 빈 상태다. `보다` 94개 앵커도 같고 두 질의의 WASM 후보 계획도 일치했다.
`나`, `이다`, `n:것`은 사전 유무에 따라 앵커가 달랐다.
Smart `v:있다`의 가능성 주어와 `j:는`의 조사 앞말 검사는 같은 앵커로도 결과가 달랐다.
`API는 응답한다.`의 `j:는`은 품사 조회 1회 후 결과가 같았다.

| 후보 | KFC 열기·논리 바이트 | 품사·분석 참조 조회 | 반환 |
|---|---:|---:|---|
| Embedded Broad 두 행·미적중 각각 | 1 · 37,321,433 | 0 · 0 | 없다·없는 또는 0건 |
| 빈 경로·Minimal Broad·Exact·Literal·인용 각각 | 0 · 0 | 0 · 0 | Literal·인용은 없다만 일치 |
| Broad 보다 / 봐줬다. | 1 · 37,321,433 | 3 · 0 | token 0..9, 빈 경로 0..3 |
| Embedded Smart 이다 / 친구이다. | 1 · 37,321,433 | 11 · 1 | token 6..12 |
| Standard Smart 두 행 | 1 · 37,321,433 | 20 · 12 | 보강 용언 출처 |

`봐 줬다`는 경계에서, `봐사과`는 뒤 형태 검사에서 걸러졌다.
`봐줬다`의 첫 조회는 계측 실행의 CLI 질의 처리 시작 후 23.926ms였다.
품사 조회 입력은 봐·줬다·다, prefix 그룹 번호는 367355·631070·223996이었다.
전체 경로에는 연결형·경쟁 명사·고유명사·전체 어절 판정도 있다.
300개 파일에서 스레드 1·4 모두 열기 1회, 품사 조회 900회, 확장 300회였다.
미적중 300개는 열기 1회, 조회 0회였다. 바이트는 애플리케이션이 읽은 양이다.

기준 단일 관측에서 경로 탐색 17.75µs, 열기 23µs, 메타데이터와 예약 6.92µs,
읽기 4.793ms였다. 예약 용량과 읽기 후 용량·길이는 37,321,433이며 Box 변환까지 주소가 같았다.
스키마 5에는 명사 역할 섹션이 없다. 헤더 2.5µs, 문자열 20µs를 포함한 구조 검사
5.61ms와 섹션 해시 10.95ms가 겹쳤다. 품사 보조 정보 102µs, 디코딩 전체 11.13ms,
resolver 42ns, 그래프 준비 291ns였다. Standard의 별도 파일 검사는 17.43ms였다.
동일 버퍼에서 이 검사를 내부 검사와 겹치고 배포 해시 오류를 우선했다.
병렬화는 CPU 사용량과 상주량을 줄이지 않았다. 힙 할당기 실제 점유량과 현재 RSS는 분리하지 않았다.

macOS에서 버퍼를 0으로 채워 네 구간을 위치 지정 읽기로 채운 실험은
종료 24.519→23.893ms, CPU 35.500→39.012ms, RSS 46.219→46.320MiB로 기각했다.
단순 활용도 설치 자료의 손상 검출을 위해 검색 전에 전체를 읽는다.
가벼운 resolver 지연, 매핑, 별도 인덱스와 분할 형식은 채택하지 않았다.
현재 검증은 모든 섹션에 접근하며 부분 인덱스로 생략할 수 없다. 매핑은 외부 변경·잘림 후
검증한 내용과 조회 내용의 일치도 보장해야 한다. 반복 검색은 기존 다중 파일·준비된 매처로 측정했다.

## 오류와 결과 동등성

[비교기](assets/component-startup/check.py)는 설치·누락과 결함 8종을 적중·미적중,
일반·JSON·질의 설명으로 조합했다. 420쌍의 stdout·stderr와 종료 코드가 동일했다.
결함은 빈 파일, 헤더, 마지막 바이트, 128 MiB 초과, 버전, 스키마, 원천 해시, 읽기 권한이다.
성공은 적중 0·미적중 1, 오류는 모두 출력 전 stderr와 종료 코드 2다.

| 조건 | 정상 | 누락 | 결함 8종 각각 |
|---|---|---|---|
| Embedded Broad 없다 | 성공 | 성공 | 오류 |
| Embedded Smart 이다 | 성공 | 오류 | 오류 |
| Standard·Full Broad 없다 | 성공 | 오류 | 오류 |
| Minimal Broad 없다·Literal | 성공 | 성공 | 성공 |
| Minimal Smart 이다 | 오류 | 오류 | 오류 |

명시한 빈 경로에서는 Homebrew에 파일이 있어도 열기 0회였다. 자동 탐색에서는
이 장비의 Homebrew 1.1.0 파일(37,103,813바이트)을 찾아 버전 오류로 종료했다.
XDG에 같은 버전을 설치한 대조는 성공했다. 명시한 경로, 환경 디렉터리, 자동 탐색 순서를 확인했다.
18개 질의 × 5개 구성 × 2개 출력, 사용자 사전 교체·고급 검색·관계·옵션 충돌,
NFC·NFD·CRLF·Markdown·주석과 경로 정렬 1·4스레드도 같은 출력이었다.
신규 없다·뽑다·쏟다·씹다·씻다와 기존 걷다·먹다·보다의 기본형과 활용형은
Embedded Broad·Minimal Broad·기본 Smart 각각 10/10, 6/6이었다.

Rust와 문서 CLI는 준비된 계획의 요구를 따르고 WASM은 미적재 자료를 호스트에 요청한다.
DOCX의 `평가가 마감되었다.`는 `n:평가`로 1건, 영역 UTF-8 core 0..6이었다.
Chrome 159.0.8154.59에서 모듈 초기화 후 Minimal은 자료 요청 0회,
Standard는 전체 품사·보강 용언·성분 각각 1회였다. `😀 없는 과일`의 UTF-16 범위는
NFC 3..5, NFD 3..9였고 Markdown 5..7, 주석 6..8이었다. 네 입력 모두 후보 계획에 포함됐다.
Worker와 동기 검색의 `😀 봐줬다. 봐 줬다.` 상세 결과와 완료 상태가 일치했다.

## 작업 재생

[기존 실행 절차](2026-12-15-operation-rounds.md)의 `--operations`와
`--verify-operations`를 양쪽 실행 파일로 각각 실행했다. A는 후보와 짝지은 rg,
B는 원래 명령, C는 별도 checkout의 재생기에 [명령 변경](assets/component-startup/minimal.patch)만 적용한
Minimal Broad다. [회차별 합계와 입력 해시](assets/component-startup/rounds.jsonl)는
예열 1회를 제외한 5회다. 도구·사본 포함 경과 시간은 회차별 합계의 중앙값(ms)이다.
KFC는 각 과제의 첫 명령을 같은 원문과 사용자 사전으로 계측 빌드에서 재생해 합산했다.

| 과제·조건 | 위치 | 전체 범위 | 비대상 행 | 재시도 | 도구·전체 | KFC 횟수·바이트 |
|---|---:|---:|---:|---:|---:|---:|
| 기존 A | 174 | 157 | 48 | 0 | 211.81·334.75 | 0·0 |
| 기존 B 기준 | 174 | 165 | 29 | 5 | 399.84·522.28 | 7·261250031 |
| 기존 B 후보 | 174 | 165 | 29 | 5 | 398.83·520.88 | 7·261250031 |
| 기존 C | 174 | 163 | 29 | 5 | 278.56·403.92 | 0·0 |
| 신규 A | 34 | 7 | 84 | 0 | 212.77·336.86 | 0·0 |
| 신규 B 기준 | 34 | 26 | 82 | 6 | 464.25·588.55 | 9·335892897 |
| 신규 B 후보 | 34 | 26 | 82 | 6 | 448.90·574.45 | 9·335892897 |
| 신규 C | 34 | 26 | 82 | 6 | 286.84·409.05 | 0·0 |

신규 엄격 편집은 각 조건 30/30이다. 기존 과제에는 이 지표를 적용하지 않는다.
H5는 B 기준·후보·C 모두 한 번에 70행의 없다와 hashmaps2.rs 30행의 없는(37..43)을 찾았다.
도구 중앙값은 26.56·26.28·8.91ms였다. C는 기존 D1 설치해주세요와 D5 확인해보자에서
설치해·확인해까지 반환했다. B의 기본 명령을 유지한다.

## 재사용과 자연 원문

[짧은 질의](2026-12-15-catalog.md#짧은-질의)의 `--repeat 30000` 명령으로 각 revision의
`search-workload`를 실행했다. 원문 JSONL SHA-256은
`dc0510cfa0d0fb13e55f540532e242ab02050cd86b18f5d14ed067b05ce12f1e`다.
1,284문서, 3개 매처, 예열 1회와 실측 5회다. 질의별 10,000개 `total_ns`의
9,500·9,900번째 값(ms)을 회차별로 구했다. 기준 실행 중 별도 빌드가 겹쳐
꼬리 지연 차이를 제품 효과로 해석하지 않는다.

| 질의 | 기준 p95·p99 중앙값 | 후보 p95·p99 중앙값 |
|---|---:|---:|
| 사람 | 0.613·0.717 | 0.603·0.631 |
| 보다 | 3.272·3.948 | 3.220·3.401 |
| 크세논화합물 | 0.403·0.432 | 0.400·0.407 |

초기화 중앙값은 36.45→36.98ms였다. 반환 해시
`998790b77a0141e6afb31cb480d94cbdb6b1932c1f3102d4ce539cc581d02587`가 같다.
같은 원문의 각 cases 원소에서 query·derived와 원문의 text·scope를 JSONL로 만들어
양쪽 `tools/morph-compare/runner`의 release `natural-search MODE PROFILE`에 전달했다.
MODE는 smart·fuzzy·recall, PROFILE은 E·FR이다. 성분 자료를 양쪽에 제공한
12,058쌍 × 6조건의 출력이 일치했다. E의 fuzzy·recall은 각각 516쌍이 형태 분석 필요로
미지원이고 나머지 네 조건의 미지원은 0건이다.
