# 2026-12-17 kfind 안정판 출시 준비 감사

**출시 보류**. 확인된 제품 차단 결함 0건, 필수 근거가 부족한 항목 5건이다. 문서 CLI 설치·실행 4개 대상과 R에서 바뀐 반환의 계약 검수 1개 묶음으로 센다. 미확인 반환 한 건씩을 결함으로 세지 않았다. 성능과 호환성 및 배포 절차는 조건부 가능, 검색 품질과 패키지는 보류다. 출시 전에는 아래 두 검증을 마치고 동일 반환 성능 비용을 수용할지 결정해야 한다.

## 대상과 재현 조건

| 구분 | 커밋 | Git tree |
|---|---|---|
| R [v2.3.0](https://github.com/kfind-project/kfind/releases/tag/v2.3.0) | ebdaac7c04e8c34efe00f1c8d8e8952405f969f7 | 6da896f5bfacbefdd3029e3b584d4da2f437ae77 |
| H [장기 기준](2026-12-03-performance-20-baselines.md) | d28fa2790b5592710291c5a90220698065ff8999 | 27caba0f6e809733314b9fed8516b5de9413e37b |
| M #1777 | 1df092ecfe60a3c4d94a66d0d65e5896e43484e4 | 5ed84e1b88fb77def538fdd983d6bb762e10e567 |
| C #1778 | fb2fd7380b8a646703ec07908e69d48db9015a1f | c724aa94029b6fda5ec407d022a7cdd4aae940d2 |

시작과 종료 시점의 원격 main은 C였다. [변경 86커밋과 556파일](https://github.com/kfind-project/kfind/compare/v2.3.0...fb2fd7380b8a646703ec07908e69d48db9015a1f)의 커밋별 경로는 재현 묶음의 `changes.txt`에 있다. 검색 예산·리소스 프로필·Worker 메시지(#1694–1696), SQLite(#1706), C와 Python 및 배포 검사(#1717), 어미·관형·피동·보조 용언 경계(#1763–1771), 대안별 원형·활용과 합성 근거(#1772–1776), 혼합 한글 원문 좌표(#1778)가 주요 변화다. Cargo.lock에는 기존 의존성을 쓰는 kfind-capi가 추가됐다. 새 공개 API와 기존 소비자 검사, CI의 minor 호환성 검사를 근거로 **2.4.0**을 제안한다.

Apple M1 Max 10코어 32 GiB, macOS 26.6.2 arm64, AC 전원, Rust 1.97.0 locked release, Node 26.15, wasm-pack 0.15를 썼다. 전역 benchmark lock과 상태는 `runner.log`, 환경은 `environment.log`에 있다. 빌드와 대기 시간을 제외했다. OS 파일 캐시는 유지했다. 고정 순서 입력에 별도 난수 추출은 없다. CLI 1스레드, 짧은 비교는 예열 1회 후 순서를 교대해 21회, 1 GiB와 형태 평가는 각각 5회다. 형태는 매번 새 프로세스에서 실행했다. 반복별 p95는 해당 입력 안의 지연 분포다.

재현 묶음의 `performance.md`는 중앙값과 [최소, 최대], `*.jsonl.csv`는 실행 쌍별 원값·절대차·변화율이다. 시간과 RSS는 증가가 비용, 처리량은 감소가 비용이다. H는 당시 Embedded와 구문으로 기본 4경로만, M은 마지막 변경 영향 경로만 측정했다. R은 새 프로필과 C ABI·Python을 지원하지 않는다. 표의 빈칸은 이 범위에 따른다. CLI의 첫 출력은 첫 바이트다. count는 행 수를 보고한다.

## 누적 성능표

시간 단위는 ms다. 공통 빌드에는 같은 사전을 사용했다. R 배포 자원으로 바꿔도 어휘·용언·성분·프레임 네 파일의 SHA-256이 C의 2.3.0 구성과 같다. 내장 규칙과 2.4.0 버전 헤더는 이 비교 밖이다.

| 작업 | H | R | M | C | C/R | C/M | 반환과 해석 |
|---|---:|---:|---:|---:|---:|---:|---|
| Literal | 5.145 | 7.408 | 7.630 | 7.682 | +3.70% | +0.68% | 1,000행, +0.274 ms |
| Any | 5.952 | 49.440 | 50.311 | 50.472 | +2.09% | +0.32% | 구형 H는 자원 차이 |
| Token | 5.923 | 33.348 | 33.772 | 34.107 | +2.28% | +0.99% | 동일 입력 |
| Smart | 5.918 | 51.418 | 51.786 | 52.033 | +1.20% | +0.48% | 동일 입력 |
| NFC count | — | 53.971 | 53.963 | 54.296 | +0.60% | +0.62% | 1,000행 |
| NFD count | — | 57.024 | 57.976 | 59.505 | +4.35% | +2.64% | 역순 +4.15%, +2.41% |
| 혼합 동일 적중 | — | 53.893 | 53.835 | 57.067 | +5.89% | +6.00% | 길을 걸었다. 1,000행 |
| 혼합 복구 | — | 49.114 | 49.699 | 76.957 | +56.69% | +54.85% | 뜯으니 0→1,000행 |
| 과거형 | — | 92.098 | 82.659 | 82.827 | −10.07% | +0.20% | 6,000범위, 드렸잖아요로 확장 |
| 합성 | — | 56.769 | 116.874 | 116.644 | +105.47% | −0.20% | 0→1,500행, 3,000범위 |
| 경쟁 후보 탈락 | — | 182.341 | 132.633 | 131.612 | −27.82% | −0.77% | 1,500행, 6,000→1,500범위 |
| SQLite 원문 일치 시험 | — | 59.864 | 59.794 | 65.023 | +8.62% | +8.75% | release, 전체 스캔과 일치 |
| SQLite 4스레드 32조회 | — | 57.096 | 55.764 | 84.189 | +47.45% | +50.97% | 28,800건, 스캔은 31.558→33.186 |
| 1 GiB Raw 파일 무적중 | — | 1,372.058 | — | 1,488.191 | +8.46% | — | 746→688 MiB/s |
| 1 GiB Text 표준 입력 | — | 1,374.084 | — | 1,484.503 | +8.04% | — | 745→690 MiB/s |
| 1 GiB Auto | — | 1,430.847 | — | 1,549.265 | +8.28% | — | 895,762 B, 첫 출력 7.318→7.297, RSS 9.094→9.391 MiB |

- Full POS Smart의 초기화는 61.745→61.500, 초당 15,390→15,170건(−1.43%), p95 0.148→0.149, RSS 64.500→65.016 MiB다. Full POS Token은 처리량 −3.97%로 범위가 겹친다. Precise −0.47%, Fuzzy +0.24%, OR +0.39%, 구 +1.49%다. 자연문은 196→178범위, count +2.08%, 일반 +1.56%, JSON +0.65%다.
- 공식 macOS arm64 bottle과 로컬 2.4.0 CLI의 시작 포함 검색은 48.466→49.007(+1.12%), RSS 63.344→63.922 MiB, 실행 파일 15,679,824→16,594,304 B(+5.83%)다. PDF·DOCX·HWPX 추출 +0.39~0.79%, 검색 +0.49~0.81%, 바이너리를 섞은 256파일 +1.27%다. 문서 압축본 3,892,959→4,052,901 B다. hook 거부 3.806→3.985, TUI 24×80의 20회 입력은 `tui-R.json`, `tui-C.json`에 있다.
- 공식 npm과 C tarball에서 같은 v:걷다 한 건의 import부터 첫 반환까지 238.175→134.964(−43.33%)다. 준비 194.675→85.989, 준비 후 첫 호출 16.855→19.749, 반복 1,000회 32.009→32.207, RSS 234.734→249.484 MiB(+6.28%)다. 양쪽 기본 모드에서 같은 세 파일을 읽었다. C 최소·표준·전체 첫 반환은 53.525·152.381·152.129다. 최소와 전체 Literal은 외부 사전 읽기 0회, 전체 Smart는 미사용 프레임 읽기 0회다. Node 파일 읽기 계측으로 운영체제의 모든 open 여부까지 확정할 수는 없다.
- 227쌍 1,640질의는 1,249→1,465범위(+216, 삭제 0), 초기화 243.572→154.694, 초당 4,629→4,378건(−5.43%), RSS 292.984→312 MiB다. 준비된 details 3,000회는 R 310.456, #1775 316.867, M 297.837, C 301.148로 회복됐다. 결과 3,017→3,583 B, stringify 10.585→12.283, parse 32.808→36.426이다. 크기와 변환 비용이 함께 늘었다.
- 기본 WASM은 R 4,043,407 → #1771 4,345,061 → #1775 4,373,164 → M 4,473,473 → C 4,476,081 B(+10.70%)다. gzip 1,392,351→1,524,276 B(+9.47%), Chromium 로컬 전송 1,392,651→1,524,576 B, 로드 12.1→13.3, 컴파일 3.0→3.3이다. npm 압축본은 16,253,451→15,201,132 B, 버전 치환본은 15,201,482 B다. Worker 취소·재사용·종료와 메시지 전송은 `workers.log`, 배치·스트림은 `worker-cost.jsonl`에 있다.
- 신규 SDK 측정에서 Python import 7.315, 엔진 생성 2.929, 컴파일 57.673, 첫 검색 0.225다. 상세 결과를 켜면 네이티브 처리 40.309→104.548, JSON 처리 1.999→32.029다. Rust·C·Python 실행의 작업량과 수명은 `sdk-cost.log`, `consumer.jsonl`과 [벤치마크 코드](../../packages/python/tests/benchmark.py)를 함께 본다.

Fuzzy 100행 JSON 별도 시험에서 정상·오타·무적중·유사 표기 밀집의 R 대비 시간 증가는 0.88~1.29%다. ‘신팔을 신었다.’에서 n:신발은 기본 교정에서 양쪽 모두 0 B, recall에서 86,430→94,230 B다. 밀집 입력은 176,691→200,091 B다. 입력과 실행별 해시는 `fuzzy_cost.py`와 `fuzzy-cost.jsonl`에 있다.

## 반환 결과와 계약

`diff.jsonl`은 자료·질의별 전체 출력 및 원문·경로 등 표시 필드를 뺀 결과 해시, 행·대안·토큰·핵심 범위 차이와 진단을 담는다. 새 필드도 핵심 해시에 남는다. 세 자료 각 1,121질의에서 R 138,216범위·353,062 origin → C 132,517범위·349,981 origin이다. 핵심 동일 2,179질의, 좌표와 순서가 같고 세부 정보가 다른 891질의, 범위 변경 293질의다. 순서만 변한 질의와 중복 좌표, 이 고정군의 partial은 각각 0이다. 별도 280행 장문군은 118질의 모두 종료 2와 부분 반환 진단이 있었다.

| 원문 | 추가 | 삭제 | 교체 |
|---|---:|---:|---:|
| 문어 | 124 | 729 | 4 |
| 사전 | 122 | 538 | 9 |
| 구어 | 1,373 | 6,051 | 406 |
| 합계 | 1,619 | 7,318 | 419 |

총 추가 2,038과 삭제 7,737에서 같은 행·대안·시작점을 한 쌍으로 묶었다. 교체는 기계적 분류다. 예컨대 문어 55행 ‘이를 극복하기 위해 두 가지 방법이 있습니다.’의 v:가다 [31,37)은 사라지고, 6,337행 v:돌다의 ‘돌아다녀서’는 [30,36)에서 [30,45)로 늘었다. UTF-8 원문 좌표다. 각 원문과 최소 질의는 로컬 `locations-{written,dictionary,speech}.jsonl`에 있다. 각 행을 표준 입력으로 보내 `kfind --raw --threads 1 --json --data-dir "$D" "$query"`로 대조한다. 문맥 의존 사례는 원래 hold.txt에서도 확인한다. 변경 전체의 정상 결과 손실 여부는 미판정이다.

- C의 고정 반환 원장과 대조해 정상 3,177건과 재판정 311건의 전체 토큰 범위를 모두 확인했다. 기존 6,000행 판정의 417/455는 결함 해결률이다. 유보 등 2,057건, 남은 오류 38건을 유지한다. 전체 정밀도로 외삽할 수 없다.
- 합성 710/710, 선행 활용 4,548/4,548, 전체어 원점수 9,832/9,835, 기존 높임 범위 계약을 적용하면 9,832/9,832, 외부 양성 82/82다. 뒤 용언 8,500경로의 오귀속은 0건이다. 이들은 지정 범위 보존 검사다.
- 혼합 정규화 원장 732/732가 기존 검수 원장과 SHA-256까지 같다. 양성 366, 음성 366, 혼합 양성 세부 좌표 122/122, 좌표 576개, 입력 경로 조합 8,784건을 확인했다. 추가 변형 2,297건의 표기 간 결과는 모드별로 같았다. 별도 음성 기대와 다른 Smart·Precise·Fuzzy 12·12·13건은 고정 366건과 분리해 둔다. JS 52사례·Markdown 420분할, 구조·문서 검사와 고정 gold 결과는 `npm.log`, `follow.log`, `verify-fixed.log`에 있다.

아래는 TP/FP/FN/TN과 정밀도·재현율·F1(%)이다. 이 표에서 추가 계약 검수는 0건이다. 원점수와 계약 보정값이 같다. 형태 808건은 Embedded와 Full POS, R과 C 모두 같은 수치다. Fuzzy 자연 오류는 양성 15건이다.

| 대상 | 원점수 | 원점수 P/R/F1 | 계약 보정 | 보정 P/R/F1 |
|---|---|---|---|---|
| R·C Any | 662/83/0/63 | 88.86/100/94.10 | 662/83/0/63 | 88.86/100/94.10 |
| R·C Token | 645/8/17/138 | 98.77/97.43/98.10 | 645/8/17/138 | 98.77/97.43/98.10 |
| R·C Smart | 662/5/0/141 | 99.25/100/99.62 | 662/5/0/141 | 99.25/100/99.62 |
| R·C Fuzzy 교차 | 17/0/4/16 | 100/80.95/89.47 | 17/0/4/16 | 100/80.95/89.47 |
| R·C Fuzzy recall | 21/5/0/11 | 80.77/100/89.36 | 21/5/0/11 | 80.77/100/89.36 |
| R·C Fuzzy 자연 | 15/0/0/0 | 100/100/100 | 15/0/0/0 | 100/100/100 |
| C 정규화 | 366/0/0/366 | 100/100/100 | 366/0/0/366 | 100/100/100 |

## 출시 점검표

[동일 트리 PR CI](https://github.com/kfind-project/kfind/actions/runs/50018069807) 12개, [머지 그룹](https://github.com/kfind-project/kfind/actions/runs/50019300428) 5개와 [main CI](https://github.com/kfind-project/kfind/actions/runs/50020432784)를 확인했다. PR 커밋 2e2ce9649f37860fb6876892b027775ed7e23844의 트리가 C와 같다. [비게시 native 검사](https://github.com/kfind-project/kfind/actions/runs/50027298431)는 macOS arm64 러너 배정 실패로 취소되어 자동 수집이 생략됐다. 이 대상은 로컬에서 빌드하고 나머지 4개 CI 산출물과 합쳐 검사했다. [이전 문서 검사](https://github.com/kfind-project/kfind/actions/runs/49233832333)는 다른 트리다. [문서 워크플로](../../.github/workflows/documents.yml)는 지정 파일을 바꾼 PR과 workflow_call만 지원한다.

| 대상 | 기대와 관측 | 근거 및 재검사 | 판정 |
|---|---|---|---|
| macOS arm64 CLI | 공식 2.3.0 압축 해제 후 2.4.0 교체, 파일·stdin·프로필 3종과 데이터 검사 통과 | `python3 "$O/install.py"`, `failure.py`, `install-ok.jsonl` | 통과 |
| Linux x64·arm64, Windows x64, macOS x64 | C의 SDK·wheel 빌드와 네이티브 소비자 실행 4/4 | native 로그, `python3 tools/release/check_native.py` | 통과 |
| macOS arm64 C·Python | C11·C++17, ABI 1, 반복 해제·오류, 빈 venv 3.10.22·3.15.3의 import·CLI·재설치·제거, 2.4.0 로컬 치환본 | `sdk.log`, `versioned.log`, `python3 tools/release/check_native.py sdk` | 로컬 통과 |
| 문서 CLI macOS arm64 | 배포 압축본 실행 및 PDF·DOCX·HWPX, 1바이트 제한에서 complete=false와 종료 2 | `python3 tools/release/documents.py`, `python3 "$O/documents.py"` | 통과 |
| 문서 CLI Linux x64·arm64, Windows x64, macOS x64 | 같은 설치 시험이 필요하다. C의 해당 압축본 실행 기록이 없다 | 각 대상에서 `cargo build --locked --release -p kfind-documents` 후 위 패키징 검사 | 필수 미검증 4 |
| npm·브라우저 | tarball ESM·CLI·타입·Worker·WASM, 2.3.0→2.4.0, 제거 후 패키지와 bin 링크 소멸 | `pnpm --dir packages/kfind pack:check`, `npm-240.log`, `web/load.mjs`, `workers.log` | 통과 |
| Rust | R의 공개 소비자와 API 시험 1+8개를 C에서 통과, 양쪽 Expert 포함 3개 통과 | `follow.sh`, `cargo test --release --locked -p kfind --features robust,contextual-evidence --test public_consumer` | 통과 |
| Homebrew·Chocolatey | 공식 bottle 해시와 C Formula 렌더링, Windows 패키지 해시·설치 CI | `bash "$O/verify.sh"`, PR CI | 조건부 |
| 사이트 | Site lint·프로덕션 빌드, 로컬 Playground 및 WASM 리소스 | `site.log`, `browser-final.log`, PR CI | 로컬 통과 |
| R→C 결과 | 변경 293질의와 세부 차이의 문법·범위 근거 확인 필요 | `python3 "$O/difference.py"`, `delta.py` | 필수 미검증 1 |

빈 입력·바이너리 제외는 종료 1, 잘못된 UTF-8·권한·구문·필수 사전 누락 및 손상은 종료 2, CP949는 성공했다. 닫힌 파이프는 0, SIGINT는 −2였다. 교체본에서 첫 출력 후 SIGTERM은 −15였고 임시 HOME은 비었다. 2.3.0 성분 파일을 남긴 2.4.0은 버전 불일치를 진단하고 종료 2를 반환했다. CLI 실행 파일과 데이터를 같이 교체해야 한다. 최소 프로필 및 Literal은 미사용 파일에 의존하지 않았다. 검사기가 직접 덮어쓰려던 bottle 파일은 읽기 전용이었다. 임시 설치 경로에서 파일을 교체하고 두 버전을 재검사했다.

### 배포물과 버전

V는 제품 버전, P는 Python 버전, T는 aarch64·x86_64의 apple-darwin·unknown-linux-gnu 또는 x86_64-pc-windows-msvc다. C 자체는 2.3.0 메타데이터다. `native-manifest.json`은 이 버전으로 검사한 5개 wheel과 5개 SDK의 파일명·바이트·SHA-256·원본 커밋을 담는다. 2.4.0 실제 게시용 해시는 버전 확정 후 다시 생성해야 한다.

| 배포물 | 내용과 확인값 |
|---|---|
| kfind-V.tar.gz, kfind-{full-pos,component,predicate-frames,assets}-V.tar.gz | 소스·Full POS·성분·선택 프레임·설치 자료. 로컬 C 압축 117,862,889·1,734,850·23,678,547·271,301·12,487 B. Formula는 소스와 필요한 자료 해시 참조 |
| kfind-windows-x86_64-V.zip, kfind.V.nupkg | Windows CLI·데이터와 설치 스크립트, ZIP 해시 검사. RC의 패키지 버전은 워크플로 변환 적용 |
| kfind-documents-T-V.tar.gz | 선택 설치 bin/kfind-documents(.exe), LICENSE·LICENSES.md·NOTICE와 의존성 고지. 압축 해제 후 직접 실행 |
| kfind-sdk-V-T.tar.gz | 헤더·공유 라이브러리·예제·resources.json·LICENSE와 고지. arm64 2.4.0 압축 16,307,692 B, C의 dylib 7,745,776 B |
| kfind-P-py3-none-플랫폼.whl | macosx_11_0_arm64·x86_64, manylinux_2_39_aarch64·x86_64, win_amd64. 네이티브 라이브러리·CLI·사전·고지 포함, twine strict 5/5. arm64 2.4.0은 21,395,096 B |
| kfind-kfind-V.tgz | npm 실행 파일·JS·선언·WASM·자원. pack 검사와 실제 설치로 확인 |

배포 데이터는 lexicon.bin 4,374,674 B, predicates.enriched.tsv 43,550 B, 성분 KFC 37,321,433 B, 선택 프레임 1,681,104 B다. 버전 치환은 폐기용 로컬 사본에서만 진행했다. `tools/release/release.py set-version`으로 workspace·lock·npm·사이트·사양 등 11파일이 바뀌며 성분 재생성 시 체크섬 파일까지 12개다. 2.4.0 KFC SHA-256은 aebe26a38d3287d45d4cbc9dc172cccaa46f323fedf2942867f5b9ab470e9d54다. Python 동적 버전, CLI와 SDK의 제품 버전을 확인했다. ABI는 1이다.

| 로컬 입력 | native | Python | PyPI |
|---|---|---|---|
| 2.3.1 | 꺼짐 | 2.3.1 | 제외 |
| 2.4.0-rc.1 | 켜짐 | 2.4.0rc1 | 제외 |
| 2.4.0 | 켜짐 | 2.4.0 | 선행 성공 시 대상 |

[릴리스 절차](../../.github/workflows/release.yml)는 버전 PR 준비·검증·머지 후 Windows, 소스·자원·Formula, 문서 5종, 활성화한 native 5종을 구성한다. 필수 산출물과 SHA를 확인한 후 태그와 GitHub Release를 만들고 안정판 native에서만 PyPI 게시·검증이 이어진다. [별도 게시 절차](../../.github/workflows/publish.yml)에서 npm 안정판과 시험판의 태그를 구분하고 문서 보관·Homebrew·Chocolatey·crates 채널의 상태를 따로 확인한다. main push가 Pages 배포를 시작하므로 보고서는 로컬 패치로 제공한다.

공개 GitHub·npm latest·crates.io·Homebrew·Chocolatey와 사이트 최신 문서는 2.3.0이다. npm next는 1.0.0-rc.4로 이전 시험판에 머물러 있다. PyPI kfind는 조회 시 404로 최초 배포 경로다. 조직 PYPI_TOKEN 등 이름과 [이전 릴리스](https://github.com/kfind-project/kfind/actions/runs/49289024844)·[별도 게시](https://github.com/kfind-project/kfind/actions/runs/49735462676) 이력만 확인했다. 실제 쓰기 권한과 게시 응답은 출시 시 확인할 사항이다.

## 문제 목록과 종료 기준

| 우선순위 | 발생 구간과 영향 | 재현·판단·종료 기준 |
|---|---|---|
| P0 근거 부족 | 문서 4개 플랫폼, 도입 결함 미확정 | C에서 위 문서 패키징과 압축 해제 후 버전·검색을 4개 대상에서 통과하고 각 SHA를 남긴다. 비게시 실행 경로를 먼저 마련하면 같은 검사를 반복할 수 있다. |
| P0 근거 부족 | R..C 결과 삭제·교체, 검색 사용자 | `diff.jsonl`과 원문을 기준으로 293질의를 원형·경계별로 검수하고 세부 정보 변경과 추가 음성 차이를 확인한다. 기존 정답과 판정 불가 사유를 보존하고 정상 손실·좌표 오류가 있으면 수정 후 고정군을 다시 실행한다. |
| P1 성능 결정 | #1778, 색인 사용자 | `matrix.py managed`와 `stages.py`에서 M→C 구축 0.861→0.869, 색인 검색 39.853→44.743, 스캔 1.096→1.380, 직접 검증 0.159→0.173 ms. Postings grouped는 후보 14·적중 12로 동일해도 R→C ID 조회 377→591 µs, 검색 475→693 µs다. irregular ID 조회도 342→560 µs(+63.72%)다. 조회에서 비용이 늘어난 것은 확인했다. 개별 함수 원인은 미확정이다. 후보 조회와 정규화 호출을 계측해 4스레드 차이 27.1 ms 중 회수 가능한 부분을 확인한다. 동일 결과·반복 측정과 비용 승인으로 닫는다. |
| P1 성능 결정 | #1716 이후 누적, 대용량과 분해형 사용자 | `repeat.py`의 100 MiB Raw는 R 141.3, #1716 141.3, #1771 145.3, #1775 146.6, M 148.7, C 152.6 ms다. 단일 도입 지점은 미확정이다. 1 GiB당 약 116 ms, 동일 혼합 1,000행당 3.17 ms의 수용 여부를 정한다. 동일 조건 5회와 21회로 각각 재검사한다. |
| P1 성능 결정 | WASM·Node 사용자 | #1775→M +100,309 B, M→C +2,608 B다. 기능별 기여량은 미확정이다. 압축 전후, 첫 반환, RSS와 상세 직렬화를 따로 비교해 전송 +131,925 B와 RSS +14.75 MiB를 수용할지 정한다. |
| P2 추적 | 합성·과거형과 선택 기능 | `bench.py cli`의 꿰다 입력은 #1716과 #1771 사이에 비용이 늘었다. 신규 반환과 검증량을 분리해 확인한다. Token 처리량과 hook 거부 지연도 순서 교대 재측정한다. |

이전 #1778의 NFD +2.68%, 디버그 색인 +12.01%, 신규 혼합 +59.03%는 당시 관측이다. 이번 M 대비 release 결과는 각각 +2.64%, +8.75%, +54.85%다. 감사의 조사 기준과 당시 개별 시험 결과는 출시 합격선으로 사용하지 않았다.

## 릴리스 노트 초안

2.4.0에서는 한글 완성형과 분해형이 섞인 문장의 검색과 원문 어미 좌표를 개선한다. 합성어와 보조 용언에서 검색되는 범위와 대안별 품사·활용 근거가 달라질 수 있다. SQLite는 탈락 후보까지 검증 예산에 포함하며, 브라우저는 격리 헤더가 없는 페이지에서도 Worker 메시지 경로를 쓸 수 있다. 매우 긴 입력에서는 완료 여부와 부분 반환 진단을 함께 확인한다.

CLI는 Homebrew 또는 Chocolatey, JavaScript는 `npm install @kfind/kfind`, Python은 지원 플랫폼에서 `pip install kfind`, C는 대상별 ABI 1 SDK를 사용한다. 문서 검색용 kfind-documents는 별도 설치한다. 설치할 때 CLI와 같은 버전의 성분 사전을 선택하고 `kfind --check-data`로 확인한다. 최소 프로필은 내장 자료만 쓴다. 전체 기능이 필요한 경우 프레임 파일도 설치한다.

## 부분 실패 복구 절차

1. GitHub 태그가 준비 PR의 머지 SHA를 가리키는지 확인하고 Release 첨부 파일의 이름·길이·해시를 manifest와 비교한다. 태그가 다르면 중단한다. 빠진 산출물은 같은 SHA의 보존본으로 복구한다. 이미 배포한 파일의 내용 변경은 새 수정 버전으로 진행한다.
2. PyPI에서 같은 버전의 파일별 해시를 대조한다. `recovery.log`에서 빈 목록은 5개, 2개 존재 시 3개, 모두 동일하면 0개가 게시 계획에 남았다. 해시 충돌과 잘못된 태그 SHA는 각각 ValueError와 AssertionError로 거절됐다. 정상 누락분만 재개하고 5개 파일과 플랫폼별 설치를 다시 확인한다. 최초 게시 장애 시 검증한 SDK 또는 기존 CLI를 안내한다.
3. npm은 tarball 무결성과 latest·next를 따로 확인한다. 이미 게시한 버전은 재사용하지 않는다. 파일이 맞고 태그만 잘못되면 태그를 복구한다. crates.io도 체크섬과 공개 버전을 점검해 누락 채널만 진행한다. 기존 사용자는 2.3.0을 명시해 설치할 수 있다.
4. Homebrew는 Formula의 소스·사전 해시와 대상별 bottle, Chocolatey는 ZIP 해시와 패키지 승인 상태를 확인한다. 대기 중인 작업의 중복 제출을 피하고 잘못된 공개 파일에는 새 버전을 사용한다. 긴급 복구 시 2.3.0 실행 파일과 사전을 세트로 복원한다.
5. 사이트는 Pages의 배포 SHA와 문서 보관본, /api/docs-versions, WASM 경로를 대조한다. 문서만 실패하면 해당 보관·배포 단계만 복구하고 마지막 정상 문서 링크를 유지한다.

## 재현 순서와 한계

재현 묶음은 저장소 루트 기준 `output/audit-1778`에 둔다. `.worktrees/audit-{H,R,M,C,1716,1771,1775}`와 로컬 평가 자료가 필요하다. 원문과 대형 배포물은 묶음에서 제외했다. `SHA256SUMS`와 `artifacts.sha256`으로 파일을 확인한다. 빌드·설치 명령은 `build.log`, `runner.log`, `sdk.log`, `versioned.log`, `npm-240.log`에 있다. 동일 버전 사본은 별도 worktree에서만 재생성한다.

```sh
cd .worktrees/audit-C
O=../../output/audit-1778
scripts/benchmark-run.sh status --json
scripts/benchmark-run.sh doctor
scripts/benchmark-run.sh run --name cli -- python3 "$O/bench.py" cli
scripts/benchmark-run.sh run --name morph -- python3 "$O/matrix.py" morph
scripts/benchmark-run.sh run --name reverse -- python3 "$O/repeat.py"
scripts/benchmark-run.sh run --name profiles -- node "$O/profiles.mjs"
scripts/benchmark-run.sh run --name stages -- python3 "$O/stages.py"
scripts/benchmark-run.sh run --name documents -- python3 "$O/documents.py"
scripts/benchmark-run.sh run --name fuzzy-cost -- python3 "$O/fuzzy_cost.py"
python3 "$O/summarize.py"
```

실행 명령은 표준 출력으로 결과를 낸다. 집계기는 보존한 JSONL을 읽는다. 최초 검사와 보정 실행은 분리했다. SQLite 임시 경로 충돌, R 검사기의 고정 바이트 기대값, 예전 hook의 -F 거절 가정은 `index-fixed`, `sqlite-fixed`, `managed-fixed`, `hook-fixed`에서 해당 비교군을 재실행해 대조했다. 문서 성능은 다른 빌드가 끝난 뒤 다시 측정한 `documents-final`을 사용했다. 초기 취소 검사는 파이프에 쓰기와 읽기를 순차 처리해 대기 상태가 됐다. 고정 파일을 표준 입력에 연결해 첫 출력 직후 종료를 확인했다.

제안 버전으로 전 플랫폼을 빌드한 결과와 실제 패키지 관리자별 배포·제거 이력은 출시 시 추가로 확인해야 한다. 로컬 교체는 압축 해제한 파일 단위다. 전체 조합의 시스템 호출·할당, Fuzzy 후보 폭증의 비용별 지연, 장시간 메모리 상한, 모든 사이트 링크와 원문 노출 여부의 전수 검사는 이번 수치로 보증할 수 없다. 추가 계측의 우선순위는 문서 4개 대상, 반환 변경 검수, SQLite 후보 조회 순이다.
