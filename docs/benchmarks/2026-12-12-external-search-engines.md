# 한국어 형태 분석과 검색 비용 비교

제품 기준은 `90f3e9eddd128d8988fc5d6e4c8312522baec91c`입니다. Native 작업 부하 실행기
`search-workload`의 SHA-256은 `dd2eab384702f78351870428fcef01af54adf315be585191c451f8845833d890`입니다.
주 실행의 작업 트리 `8429c61f16917132d2d4e65514e6a640aa56f94e`와 제품 기준은
`crates`, `data`, `packages`, Cargo manifest와 lockfile이 같습니다.

Apple M1 Max arm64, RAM 32 GiB, macOS 26.6.2, Rust 1.97.0, Python 3.13.16,
OpenJDK 24.0.2를 사용했습니다. Kiwi는 worker 1개, Java는 활성 프로세서 수 1개로
실행했습니다. 같은 워크로드에서 설정 순서를 회차마다 회전시켰고, 별도 프로세스로
예열 1회 뒤 5회 측정했습니다. 파일 캐시 상태는 운영체제에 맡겼습니다.

## 검색 방식과 도구 버전

| 경로 | 버전 | 검색 단위 |
| --- | --- | --- |
| kfind Native Smart | 2.0.0 소스 | 표제어와 품사로 질의를 준비한 뒤 원문 후보의 범위와 형태를 확인 |
| Kiwi 스캔·메모리 posting·SQLite posting | kiwipiepy 0.25.1, model 0.25.0 | 원문을 분석한 뒤 표제어·품사 키와 분석기가 반환한 범위를 조회 |
| MeCab-ko 스캔 | Python 1.0.3, engine 0.996/ko-0.9.2, dictionary 1.0.0 | 분석된 원문에서 표제어·품사 키를 조회 |
| Lindera 스캔 | 7.4.2, embedded ko-dic | 분석된 원문에서 표제어·품사 키를 조회 |
| Lucene Nori | 10.6.1 | 질의를 KoreanAnalyzer로 분석해 나온 term의 합집합과 postings offset을 조회 |

Nori의 term 합집합은 품사를 키에 포함하지 않습니다. Kiwi·MeCab-ko·Lindera는 같은
문서 분석에서 나온 표제어와 품사를 고정된 질의 키와 비교합니다. Native Smart는
질의가 제안한 형태에 적용 가능한 원문 구조를 확인합니다. 품질 비교에는 이 계약 차이가
포함됩니다. Nori 성능은 한 JVM에서 Lucene 라이브러리를 직접 실행해 측정했습니다.
[Kiwi](https://pypi.org/project/kiwipiepy/0.25.1/) ·
[MeCab-ko](https://pypi.org/project/mecab-ko/1.0.3/) ·
[Lindera](https://github.com/lindera/lindera/releases/tag/v7.4.2) ·
[Nori](https://central.sonatype.com/artifact/org.apache.lucene/lucene-analysis-nori/10.6.1)

## 입력과 집계

Canonical 1,000개, Robust 500개, Query Matrix 2,604개 질의에서 고정 평가를
실행했습니다. 범위가 붙은 양성의 질의 적중에는 정답과 반환의 겹침을 사용했고,
전체 정답 바이트 범위를 반환한 비율은 별도로 계산했습니다. Raw와 계약 점수는
데이터셋별로 유지했습니다. [고정 평가와 수집기](README.md#종합-검색-워크로드)

성능은 2026년 12월 1일 한국어 위키백과 덤프에서 리다이렉트를 제외한 문서를
원본 순서로 읽었습니다. 원문을 문서별로 입력하거나 줄바꿈을 유지해 이어 붙였습니다.
`사람`, `보다`, `의`, `하다`, 미적중 대조 `크세논화합물`을 사용했습니다. 동일 질의
워크로드에서는 `사람`을 24회, 혼합 워크로드에서는 이 다섯 질의를 순환하며 24회
실행했습니다. 위키 입력에는 품질 정답이 부여되어 있지 않습니다.
[원천 덤프](https://dumps.wikimedia.org/kowiki/20261201/) ·
[Wikimedia 이용약관](https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use)

첫 질의 누적 시간은 리소스 읽기, 초기화, 분석과 색인 구축에 첫 질의 결과 생성을
합한 값입니다. 전체 프로세스 시간에는 입력 파싱과 결과 직렬화도 포함됩니다. 준비
질의의 지연은 이미 준비한 키나 매처로 실행한 질의의 중앙값입니다. 최대 RSS는 도구별
프로세스의 관측 중앙값이며, Lindera는 외부 분석 하위 프로세스의 RSS도 기록했습니다.

## 고정 질의 품질

칸은 TP/FP/TN/FN과 P/R/F1(%)입니다. Canonical 계약 검토는 3건, Robust는 0건,
Query Matrix는 25건입니다. Kiwi 세 경로에서 질의별 전체 반환 범위가 일치했습니다.

| 자료 · 경로 | Raw | 계약 |
| --- | --- | --- |
| Canonical · Native Smart | 496/0/500/4 · 100/99.20/99.60 | 494/0/501/3 · 100/99.40/99.70 |
| Canonical · Kiwi 세 경로 | 412/0/500/88 · 100/82.40/90.35 | 412/0/501/85 · 100/82.90/90.65 |
| Canonical · MeCab-ko | 391/0/500/109 · 100/78.20/87.77 | 391/0/501/106 · 100/78.67/88.06 |
| Canonical · Lindera | 390/0/500/110 · 100/78.00/87.64 | 390/0/501/107 · 100/78.47/87.94 |
| Canonical · Nori | 377/2/498/123 · 99.47/75.40/85.78 | 375/2/499/122 · 99.47/75.45/85.81 |
| Robust · Native Smart | 199/0/250/51 · 100/79.60/88.64 | 199/0/250/51 · 100/79.60/88.64 |
| Robust · Kiwi 세 경로 | 203/0/250/47 · 100/81.20/89.62 | 203/0/250/47 · 100/81.20/89.62 |
| Robust · MeCab-ko | 206/0/250/44 · 100/82.40/90.35 | 206/0/250/44 · 100/82.40/90.35 |
| Robust · Lindera | 207/0/250/43 · 100/82.80/90.59 | 207/0/250/43 · 100/82.80/90.59 |
| Robust · Nori | 186/0/250/64 · 100/74.40/85.32 | 186/0/250/64 · 100/74.40/85.32 |
| Query Matrix · Native Smart | 1,290/3/1,299/12 · 99.77/99.08/99.42 | 1,288/2/1,302/8 · 99.84/99.38/99.61 |
| Query Matrix · Kiwi 세 경로 | 1,107/0/1,302/195 · 100/85.02/91.91 | 1,106/0/1,304/190 · 100/85.34/92.09 |
| Query Matrix · MeCab-ko | 1,041/0/1,302/261 · 100/79.95/88.86 | 1,040/0/1,304/256 · 100/80.25/89.04 |
| Query Matrix · Lindera | 1,036/0/1,302/266 · 100/79.57/88.62 | 1,035/0/1,304/261 · 100/79.86/88.80 |
| Query Matrix · Nori | 988/15/1,287/314 · 98.50/75.88/85.73 | 985/15/1,289/311 · 98.50/76.00/85.80 |

## 위키백과 원문 검색 시간

1 MiB 예산으로 읽은 28개 문서는 1,018,389바이트입니다. 다음 표는 문서별 입력의
혼합 질의 결과입니다. p95는 회차 안에서 24개 관측을 정렬해 23번째 값을 취한 뒤
다섯 회차의 중앙값을 썼습니다. 처리량은 질의 단계 시간으로 계산합니다. 괄호에는
회차의 최소·최대값을 적었습니다.

| 경로 | 준비와 첫 질의 ms | 준비 질의 ms | 질의 p95 ms | 질의/초 | 준비와 24질의 ms | 전체 프로세스 ms | 최대 RSS MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Native Smart | 43.84 | 9.41 | 40.94 | 72.5 | 372.62 | 386.63 (381.98–419.42) | 65.94 (65.75–66.80) |
| Kiwi 스캔 | 3,487.33 | 6.50 | 8.06 | 147.9 | 3,659.53 | 3,782.64 (3,725.08–3,885.15) | 912.14 (907.28–925.00) |
| Kiwi 메모리 posting | 3,536.69 | 0.01 | 0.56 | 7,344.2 | 3,539.94 | 3,671.11 (3,617.58–3,880.22) | 912.38 (909.00–922.73) |
| Kiwi SQLite posting | 3,745.96 | 0.05 | 1.79 | 2,328.5 | 3,756.34 | 3,887.15 (3,812.03–4,137.41) | 914.45 (907.84–916.52) |
| MeCab-ko 스캔 | 536.70 | 7.99 | 9.09 | 122.7 | 721.16 | 812.45 (803.25–937.15) | 254.45 (254.23–254.81) |
| Lindera 스캔 | 1,454.59 | 11.68 | 13.35 | 84.7 | 1,720.26 | 1,845.23 (1,818.39–2,446.98) | 542.59 (542.30–542.70) |
| Nori | 899.42 | 0.21 | 1.91 | 1,035.9 | 910.51 | 1,138.27 (1,109.19–1,534.21) | 212.64 (211.52–217.97) |

64 KiB 예산에서 실제 64,856바이트의 문서 한 개를 사용했습니다. 준비와 첫 질의는
Native 42.92ms, MeCab-ko 47.58ms, Lindera 157.52ms, Nori 541.03ms, Kiwi 스캔
1,091.26ms였습니다. 64 KiB의 분리 입력과 연결 입력은 같은 원문 한 개입니다.

1 MiB에서 Native의 리소스 읽기와 초기화는 5.50ms와 36.66ms, 새 질의 컴파일은
0.07ms였습니다. Kiwi 스캔은 초기화 960.99ms, 문서 분석 2,257.32ms, 좌표 대응
250.77ms였고 MeCab-ko는 각각 8.82ms, 150.30ms, 368.27ms였습니다. Lindera 하위
실행기의 초기화 75.73ms, 문서 분석 161.74ms 외에 원시 토큰을 받는 외부 프로세스
단계 406.39ms와 토큰 읽기·좌표 대응 1,026.68ms가 관측됐습니다. 하위 프로세스
단계는 초기화와 분석을 포함합니다. Lindera 하위 실행기의 최대 RSS는 210.75 MiB였습니다.

## 반복 조회와 인덱스

1 MiB 혼합 입력에서 Kiwi 메모리 posting 구축은 22.12ms였습니다. 같은 문서 분석을
한 뒤의 증가분만 보면, 관측한 1·5·10회 접두점에서 posting의 비용이 스캔보다 작아지는
첫 접두점은 5회였습니다. 초기화와 문서 분석까지 포함한 접두점은 10회였습니다.
Kiwi SQLite는 6,942,720바이트에 원문과 posting을 함께 보관했고 초기화 2.37ms,
삽입 214.18ms, 커밋 2.96ms였습니다. 24회까지는 이 구축을 포함한 비용이 스캔보다
컸습니다. Nori posting은 686,443바이트이며 인덱스 작성 657.66ms, 커밋 128.52ms,
재개방 8.52ms를 기록했습니다. Nori 수치는 postings 파일 크기이며 원문 본문은
실행기의 입력 메모리에 있습니다.

단일 문서의 추가·교체·삭제는 Kiwi SQLite에서 0.79/0.74/0.43ms,
Lucene에서 26.41/29.42/16.96ms였습니다. 메모리 posting의 준비 질의는 0.01ms,
Nori는 0.21ms이므로 재사용한 색인의 질의만 수행하는 경우 반복 지연이 짧았습니다.
원문 읽기부터 24회까지의 비용은 이 워크로드에서 Native가 가장 작았습니다.
다른 질의 분포와 갱신 주기의 손익분기점은 이 수치에서 결정할 수 없습니다.

77개 구성의 프로세스 462회는 모두 성공했으며 회차별 반환 범위가 같았습니다. Kiwi
스캔과 두 색인 사이의 22개 비교에서 같은 질의 순서의 반환 범위가 모두 일치했습니다.
[실행별 시간, 최대 RSS, 입력 및 반환 해시](assets/2026-12-12-external-search-engines.jsonl)

## 입력과 배포 파일의 체크섬

| 입력 | 원천 파일 SHA-256 |
| --- | --- |
| Canonical | `ad9efd9a90b317556f63aff7f8207f2ee8117bf650dda4702ec120cd97d7dd70` |
| Robust | `6bfa1c00d1d4469742d100099eab3a4d6d0d679d2ed147cda1ca2e980a64e282` |
| Query Matrix | `613af96991c2ef29d3f0a3b9e363fa093ecfdeae41de1d9350760f3a0cab3692` |
| 위키 원문 JSONL | `6a547cc2352b6072efd72289499449dd0b89052276c24e2cf1f64c16a966199c` |

| 배포 파일 | 크기 B | SHA-256 |
| --- | ---: | --- |
| Kiwi macOS arm64 wheel | 6,199,869 | `98e29d6a2cff85387a81d5eb4806f0c8f532b8cc3affd7607e29ba4b0c0f8dbc` |
| Kiwi 모델 sdist | 87,880,618 | `a0636ca58dd1b058747dff5199f3e90e21c92822abb805cc0786895896e59bef` |
| MeCab-ko Python 3.13 macOS arm64 wheel | 436,035 | `0cb59924e57aa1468b45953e8be8d5f81c026a8a8c45a9149a9557c66090e32a` |
| MeCab-ko 사전 sdist | 33,150,228 | `3ba22858736e02e8a0e92f2a7f099528c733ae47701b29d12c75e982a85d1f11` |
| Lindera ko-dic 공개 ZIP | 19,875,494 | `cbcedd1a3422e7361fabcd260a595b6633ff463fa2ba9f6b95b49448395c7a6f` |
| Lindera embedded 실행기 | 87,542,192 | `7ad9f93340a917de43377c39ae6321a2f7c647b4ac9962553e1956eeedfa62d4` |
| Lucene core JAR | 4,825,724 | `13a83b0285b887009bc9f5c02bef91638bf762dc43a74b612cb0cc8fe9606c` |
| Lucene analysis-common JAR | 1,770,190 | `5da88c28ec641d7262c18a76f45b8c0f65aefd524549168a5c0795de9098b185` |
| Lucene analysis-nori JAR | 7,824,907 | `231b8a0e3b861cff92c24eaed387ddf3350563cd53f6b79e6add2f2c2a317e2a` |

## 재현 명령

`FIXTURES`에는 공통 실행기의 Canonical·Robust·Query Matrix JSONL 디렉터리를,
`WIKI`에는 원천 덤프로부터 생성한 위키 JSONL을 지정합니다. `WORK`에는 실험의
외부 도구와 관측 파일을 보관합니다. `RESOURCES`는 Native 런타임의 자료 디렉터리입니다.
[고정 fixture와 위키 생성 명령](../../tools/morph-compare/workflows/README.md) ·
[Native 리소스 체크섬](2026-12-11-integrated-stability-audit.md#대용량과-산출물)

```sh
python3.13 -m venv "$WORK/venv"
"$WORK/venv/bin/python" -m pip install --no-deps kiwipiepy_model==0.25.0 mecab-ko-dic==1.0.0
"$WORK/venv/bin/python" -m pip install --only-binary=:all: \
  kiwipiepy==0.25.1 mecab-ko==1.0.3 numpy==2.5.5 tqdm==4.70.1

mkdir -p "$WORK/nori"
for artifact in lucene-core lucene-analysis-common lucene-analysis-nori; do
  url="https://repo.maven.apache.org/maven2/org/apache/lucene/$artifact/10.6.1/$artifact-10.6.1.jar"
  jar="$WORK/nori/$artifact-10.6.1.jar"
  curl -fsSL "$url" -o "$jar"
  printf '%s  %s\n' "$(curl -fsSL "$url.sha512")" "$jar" | shasum -a 512 -c
done
javac -cp "$WORK/nori/*" -d "$WORK/nori" tools/morph-compare/workflows/NoriSearch.java
CARGO_TARGET_DIR=target cargo build --locked --release \
  --manifest-path tools/morph-compare/runner/Cargo.toml --bin search-workload
```

Lindera 실행기는 저장소의 `tools/morph-compare/external/lindera-runner/src/main.rs`를
별도 Cargo 패키지에서 빌드합니다. 의존성 선언은
`lindera = { version = "=7.4.2", default-features = false, features = ["embed-ko-dic"] }`입니다.
`LINDERA`에는 생성한 실행 파일을 지정합니다.

```sh
export KFIND_BENCH_PRODUCT_REVISION=90f3e9eddd128d8988fc5d6e4c8312522baec91c
export KFIND_FULL_POS_LEXICON="$RESOURCES/lexicon.bin"
export KFIND_COMPONENT_RESOURCE="$RESOURCES/morphology-component-compact.kfc"
export KFIND_ENRICHED_PREDICATES="$RESOURCES/predicates.enriched.tsv"

scripts/benchmark-run.sh run --name latest-analyzers -- \
  "$WORK/venv/bin/python" tools/morph-compare/workflows/run.py \
  --output "$WORK/latest-analyzers" --level standard --runs 5 --repeat 24 \
  --backend native-inflection-smart --backend 'kiwi-*' --backend mecab-ko-scan \
  --backend lindera-scan --backend nori-lucene --native target/release/search-workload \
  --nori "$WORK/nori" --lindera "$LINDERA" \
  --fixture "canonical=$FIXTURES/canonical.jsonl" --fixture "robust=$FIXTURES/robust.jsonl" \
  --fixture "query-matrix=$FIXTURES/query-matrix.jsonl" --corpus-source "$WIKI" \
  --size 65536 --size 1048576 --query noun --query predicate \
  --query dense-particle --query dense-predicate --query absent
```
