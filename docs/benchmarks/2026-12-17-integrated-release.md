# 2026-12-17 안정판 통합 점검

**출시 보류**. 직전 안정판은 [v2.3.0](https://github.com/kfind-project/kfind/releases/tag/v2.3.0)이다.
Python과 C SDK, 검색 예산 API가 추가되어 2.4.0을 제안한다. [Pages](../../.github/workflows/pages.yml)가
모든 main push에서 배포되므로 C는 로컬 통합본이다. 원격 main에는 아래 네 결함이 남아 있다.

| 대상 | 커밋 | Git tree |
|---|---|---|
| H 장기 | d28fa2790b5592710291c5a90220698065ff8999 | 27caba0f6e809733314b9fed8516b5de9413e37b |
| R 안정 | ebdaac7c04e8c34efe00f1c8d8e8952405f969f7 | 6da896f5bfacbefdd3029e3b584d4da2f437ae77 |
| M 혼합 표기 변경 직전 | 1df092ecfe60a3c4d94a66d0d65e5896e43484e4 | 5ed84e1b88fb77def538fdd983d6bb762e10e567 |
| B 원격 | fb2fd7380b8a646703ec07908e69d48db9015a1f | c724aa94029b6fda5ec407d022a7cdd4aae940d2 |
| C 로컬 | 411f6966d5cb483e5b14c927781686c61f1dec77 | 6215ab7785382c49ff260e5c3a84d80c7686edfe |

확인된 미해결 차단 결함은 로컬 0건, 원격 DB-01 1건이다. 필수 근거 부족은
문서 CLI 4개 대상, SDK와 wheel을 함께 검사하는 native 4개 대상, 반환 변경 검수,
동일 후보 필수 CI를 각각 세어 10건이다. 검색 품질과 패키지는 보류, 성능·호환성·
게시 절차는 조건부 가능이다. 원격 적용과 성능 비용 수용 여부를 결정해야 한다.
비게시 원칙에 따라 버전·태그·레지스트리·Pages는 변경하지 않았다.

재현 묶음의 기존 감사 `audit-1778`에서 C로 표시된 대상은 이 표의 B다. 원본 보고서와
로그·해시를 보존했다. 새 측정은 `target` 아래 동명 파일을 사용한다. H는 당시 구문과
내장 사전으로 기본 네 경로만 지원한다. M은 마지막 변경의 대조군이다. 표의 빈칸은
해당 실험의 비교군 밖이다. C를 직접 측정하지 않은 과거 결과에는 B를 표시했다.

## 결함과 수정

| 항목 | 도입 근거와 최소 재현 | 관측과 종료 근거 |
|---|---|---|
| DB-01 P0 | #1694의 정책 함수, shared에서 a·aa 두 필드 세 행 중 두 번째 제목에서 중지 | B는 8회와 키 3까지 진행했다. ce139c9e0에서 전달 중지와 열거 완료를 구별해 4회, 키 1, 완료 문서 1, 후보 2, 6바이트로 끝났다 |
| DB-02 P1 | #1694의 동기 emit에서 aaaa 첫 일치에 abort 또는 거부 Promise | 4회→1회, 즉시·지연 거부와 정상 해결은 TypeError 한 번, throw와 취소 사유 보존. ce139c9e0에서 엄격 모드와 커서 정리, 동기 재사용 및 Worker 종료 확인 |
| SQL-01 P1 | #1706의 직접 조회에서 0시간, 빈 결과·NULL | Exhausted/true→Timeout/false. 51d467a55에서 요청 양쪽 검사, 만료 시 첫 요청 0회, SQL 함수에서 만료 후 추가 요청 0회. NULL 무집계, 시간 연장과 재개 검사 |
| DOC-01 P1 | 도입 미확정. 개행 경로와 탭이 있는 HWPX의 일반 출력, 손상 파일 진단 | 0af4c448f에서 경로·part·본문·count·진단을 공통 함수로 렌더링한다. 일반 레코드 안의 제어 문자 0개, JSONL 경로와 비BMP 뒤 a의 [4,5) 보존 |

67ba91dc0에서 발견한 추가 DOC-01 문제는 잘못된 TSV 첫 줄 전체가 진단에 들어가는
것이었다. 16 MiB의 NUL 행에서 stderr 쓰기가 수십 초 이어졌다. 411f6966d에서
위치와 필요한 열만 표시한다. 16 MiB 전후 1바이트와 경계값에서 각각 헤더 오류,
헤더 오류, 크기 초과로 종료 2를 확인했다. 마지막 변경은 문서 CLI 사전 오류와
회귀 검사·사양에 한정된다. 이 경로의 검사는 `doc-final.log`와
`documents-final.jsonl`로 갱신했다. 앞선 동일 경로 밖 측정은 67ba91dc0의 결과를 사용했다.

설치본의 [중단 검사](../../scripts/test-policy.mjs)는 세 DB, 동기·shared·message,
1·2·255·256·257개와 첫·중간·끝 행을 교차해 135개 재개 결과를 필드와 전체 일치
객체 순서까지 대조한다. 별도로 JSPI를 끈 Node에서도 통과했다. 바이트 경계는
4,096바이트로 Worker에서 확인했다. 중지한 행의 임시 출력을 버리고 같은 스냅샷에서
마지막 완료 키 다음부터 다시 읽는다. 재시도분도 후보와 바이트에 포함한다.

PostgreSQL 15.14와 MySQL 8.4.13은 한 트랜잭션에서, MongoDB 8.3.18은 쓰기가 없는
격리 컬렉션에서 생성 조건으로 조회했다. 각각 후보 3행과 키 1 이후 2행을 미리 읽고
SDK에 전달했다. 중지 후 추가 전달·재개 누락·중복 모두 0건, 최종 9건이다.
누적 후보 4행, 12바이트다. `db.jsonl`의 DB 시간은 컨테이너 클라이언트 시작과
준비까지 포함한 단발 관측이다. 실제 드라이버의 스트리밍 취소와 동시 쓰기,
MongoDB의 서버 스냅샷 보장은 별도 검증이 필요하다.

## 누적 성능

M1 Max 10코어 32 GiB, macOS arm64, Rust 1.97.0 locked release, Node 26.15,
기존 OS 캐시와 같은 Full POS·성분 자료를 사용했다. 전역 lock 아래 CLI 1스레드,
예열 1회 후 순서를 교대해 21회, 1 GiB는 5회 측정했다. 표는 ms 중앙값이며
증가는 지연 증가다. 원값·출력 SHA·첫 바이트·RSS·최솟값·최댓값과 쌍별 차이는
`cli.jsonl`, `measure.jsonl` 및 각각의 CSV에 있다. CLI 비교는 경로 재매핑 전
release 빌드이며 SDK 검사는 배포용 재매핑 빌드다.

| 입력 | H | R | M | B | C | C/R | C/M | C/B |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Literal count | 6.10 | 8.16 | 8.28 | — | 8.25 | +1.09% | −0.38% | — |
| Any | 6.04 | 48.37 | 48.90 | — | 48.80 | +0.89% | −0.21% | — |
| Token | 5.79 | 32.15 | 32.66 | — | 32.53 | +1.19% | −0.37% | — |
| Smart | 5.57 | 49.65 | 50.19 | — | 50.08 | +0.86% | −0.22% | — |
| NFD 1,000행 | — | 55.396 | 56.077 | 57.421 | 57.245 | +3.34% | +2.08% | −0.31% |
| 혼합 동일 반환 | — | 52.576 | 52.629 | 55.642 | 55.211 | +5.01% | +4.91% | −0.78% |
| 혼합 0→1,000행 | — | 48.170 | 48.390 | 74.588 | 74.346 | +54.34% | +53.64% | −0.32% |
| 과거형 6,000범위 | — | 97.96 | 87.14 | — | 87.27 | −10.91% | +0.16% | — |
| 합성 0→1,500행 | — | 59.22 | 119.75 | — | 121.07 | +104.43% | +1.10% | — |
| 경쟁 후보 6,000→1,500범위 | — | 188.02 | 137.40 | — | 136.61 | −27.34% | −0.57% | — |
| Raw 파일 1 GiB | — | 1368.15 | — | — | 1492.05 | +9.06% | — | — |
| Text stdin 1 GiB | — | 1394.39 | — | — | 1524.67 | +9.34% | — | — |
| Auto 1 GiB | — | 1436.77 | — | — | 1550.46 | +7.91% | — | — |
| HWPX 일반 100건 | — | — | — | 9.300 | 9.191 | — | — | −1.18% |
| SQLite 색인 동등성 | — | — | — | 68.932 | 68.854 | — | — | −0.11% |
| SQLite 10회 직접 검증 | — | — | — | 1.672 | 1.663 | — | — | −0.57% |

NFD·혼합 3행은 네 빌드를 같이 실행한 `measure.py` 수치다. `cli.py`의 재검사에서도
각각 +3.46%, +4.77%, +57.68%다. NFC는 −0.24%다. Raw 100 MiB는 +7.86%이며
기존 B 감사의 #1716→#1771→#1775→M 구간에서도 누적 증가했다. Auto의 첫 바이트는
7.338→7.325ms, 최대 RSS 중앙값은 9,535,488→9,961,472바이트다.
합성과 혼합 복구에 새 결과 생성 비용이 포함된다. 같은 반환의 회귀와 분리한다.
SQLite 500행 구축 6.130→6.099, 50행 갱신 0.405→0.403, 색인 10회 1.504→1.484,
스캔 1.167→1.160이다. 4스레드 결과는 별도로 본다.

### SQLite 4스레드와 지연 증가

4,096문서와 32조회에서 28,800건의 결과를 대조했다. 첫 5회 색인 중앙값은
R 56.406, M 60.170, B 87.761, C 105.341ms였다. 순서 반전 21회에서는 다음과 같았다.

| 경로 | R | M | B | C [최소, 최대] | C/R | C/M | C/B |
|---|---:|---:|---:|---:|---:|---:|---:|
| 구축 | 359.108 | 358.910 | 359.807 | 360.501 [356.895,371.550] | +0.39% | +0.44% | +0.19% |
| 재구축 | 111.026 | 111.043 | 110.809 | 110.980 [109.615,123.874] | −0.04% | −0.06% | +0.15% |
| 색인 | 57.391 | 57.829 | 83.926 | 84.483 [80.107,100.319] | +47.21% | +46.09% | +0.66% |
| 스캔 | 31.627 | 32.097 | 33.144 | 33.139 [32.850,35.691] | +4.78% | +3.25% | −0.01% |

첫 5회의 B 대비 격차는 재현되지 않았다. M→B의 색인 조회 비용은 두 실행에
공통된다. 기존 단계별 시험에서도 같은 후보 14개에서 ID 조회가 377→591µs로
늘었다. #1778의 후보 계획과 정규화가 조사 대상이다. 개별 함수 기여량은 미확정이다.
4스레드당 약 27ms와 대용량 1 GiB당 약 114~130ms, 기본 WASM과 Node 메모리
증가를 수용할지 결정해야 한다. 이번 조사 기준을 자동 차단선으로 쓰지 않았다.

## Worker와 사전 비용

두 행에 257건씩 있는 shared 경로에서 무중단 514회는 2.842→2.961ms(+4.18%),
첫 중지 1회는 1.389→1.464ms(+5.43%)다. 역순도 +3.86%, +8.09%다. 마지막 부분 배치
중지 시 호출은 514→257회, 전체 2.812→1.467ms, 중지부터 반환은 1.414→0.019ms다.
역순 중지 지연은 1.413→0.043ms다. 같은 프로세스의 RSS 중앙값은 200,449,176바이트로
두 Worker가 공유한다. 양쪽 WASM은 같고 설치본에서 search.js만 달라졌다.
무중단 약 0.12ms 차이는 신호 검사와 Worker별 편차의 기여도를 분리하지 못했다.

| 64건 전달 | 1배치 | 4배치 | 16배치 | 64배치 |
|---|---:|---:|---:|---:|
| shared | 1.156 | 1.194 | 1.394 | 2.229 |
| JSPI message | 1.158 | 1.270 | 1.470 | 2.336 |
| 대체 message | 0.841 | 1.958 | 6.256 | 23.413 |
| 대체 경로 재방문 수 | 0 | 99 | 495 | 2,079 |

시간은 설치본에서, 호출 수는 별도 `probe.mjs`에서 실제 매처의 방문자를 감싸 계측했다.
대체 경로는 배치마다 전체 문서에 재진입한다. 배치당 1건이면 1·4·16·64건에
0.068·0.269·2.008·23.413ms다. 64배치에서 첫 결과는 0.073ms, RSS 290,854,048바이트다.
연속 실행 상태와 취소를 모두 보존하는 설계가 필요해 구조 변경은 보류한다.
1건씩 전송하다 32번째 콜백에서 취소한 뒤 거부를 받은 시간은 shared 0.048,
JSPI 0.034, 대체 0.051ms였다. 경로별 예열 1회와 측정 21회 모두 32회에 멈췄다.

최소·표준·전체 프로필의 Smart CLI는 7.026·55.761·56.102ms다. C ABI는 파일 전체를
읽고 SHA-256을 검증한다. 문서 CLI는 바이너리 128 MiB, 보강 자료 16 MiB에 1바이트를
더 읽어 초과를 판정한다. wheel의 4,374,674바이트 어휘 사전을 누락·1바이트 잘림·
1바이트 초과·동일 크기 손상으로 바꿨을 때 모두 ResourceError(4)였고 복구 후 같은
엔진에서 4회 성공했다. 과대 파일의 선할당 위험은 남는다. 정상 입력 비용과 프로필별
상한 변경의 이득을 확인하기 전에는 로더를 유지한다.

## 품질과 별도 평가

C에서 Smart 문어·사전·발언 각 1,121회, 합계 3,363회의 JSON SHA-256을
B 원장과 대조했다. 132,517범위, 349,981개 origin을 포함해 전부 일치했다.
부분 반환은 0회다. 별도 장문 118질의의 기존 부분 반환은 분리한다.
R의 138,216범위에서 추가 1,619, 삭제 7,318, 교체 419다. 같은 시작점끼리
교체로 묶었다. 순서만 바뀐 경우와 중복 좌표는 0건이다. 293질의의 범위 변경과
891질의의 세부 차이를 전부 검수해야 한다. 예를 들어 기술 서술 55행의
‘이를 극복하기 위해 두 가지 방법이 있습니다.’에서 v:가다 [31,37)이 사라졌다.
자료별 최소 입력과 범위는 로컬 `audit-1778/locations-*.jsonl` 총 9,356행이다.

동일 JSON과 검색 모듈·자원 불변을 근거로 B의 정상 3,177건과 재판정 311건,
합성 710, 선행 활용 4,548, 전체어 계약 9,832, 외부 양성 82, 뒤 용언 8,500경로
오귀속 0건을 참조한다. [개발군](2026-12-17-smart-6000.md)의 확정 오류는
417/455 해결(91.65%), 단독 두 질의를 빼면 387/390(99.23%)이다. 유보·표기 등
2,057건은 별도다. [결정과 후속 계획](../decisions/2026-12-17-smart-predicate-boundaries.md)을
67ba91dc0에 반영했다. 기존 38건은 유지, 실수요 변화는 재검토, 복합 질의의 새로운
손실은 신규 결함으로 분류한다. 보호군과 독립 예비 평가를 진행했고 연구 착수 근거는 없다.

### 독립 입력 예비 평가

처음 작성한 기술·생활 각 6문서에서 단독 하다·되다, 복합 질의, 일반 용언을 각각
2개씩 균등 배정했다. 표본을 늘리기 전 채점 경계를 확인하는 목적이다.
무작위 추출 없이 모두 사용했다. 후보 실행 전 동결한 `gold.json`의 SHA-256은
`42d7e7b46d97986a1bcfde107d17e2fd50a6f877ddea4cf1f2a81ad3686c2d66`이다.
각 행은 ID·도메인·질의·원문·기대 토큰 순이고 원문에서 각 기대 문자열은 한 번만 나타난다.
전체 문장의 UTF-8 토큰 구간을 비교한다. 동일 범위는 한 번만 세고 다른 범위는 FP와 FN으로 센다.
별도 허용 대안은 없다. 음성 문서에서 반환이 없으면 TN 한 건이다.
기존 세 자료 68,913행과 NFC 공백 제거 후 문자 3-gram Jaccard 최댓값은 0.2143이다.
0.8 이상과 완전 중복은 0건이다. 다른 개발 자료 전체에 대한 노출 여부는 미확인이다.

| 도메인 | 문서 | 원점수 TP/FP/FN/TN | P/R/F1(%) | 계약 보정 TP/FP/FN/TN | P/R/F1(%) |
|---|---:|---|---|---|---|
| 기술 | 6 | 7/0/0/1 | 100/100/100 | 7/0/0/1 | 100/100/100 |
| 생활 | 6 | 7/0/0/1 | 100/100/100 | 7/0/0/1 | 100/100/100 |
| 합산 | 12 | 14/0/0/2 | 100/100/100 | 14/0/0/2 | 100/100/100 |

단독·복합·일반 용언은 각 4문서에 TP 4·8·2, TN 0·0·2다. 세 유형 모두
오탐·누락·범위 오류·중복·미판정·partial 0건이다. 양성이 있는 8개 고유 질의
평균 P/R/F1도 100/100/100이다. 계약 검토 0건으로 원점수와 같다. 자체 주석과
자체 검수만 진행했다. 독립 검수·불일치 조정과 모집단 신뢰구간은 없다.
실사용 빈도나 전체 품질의 추정값으로 사용하지 않는다.

## 패키지와 게시 절차

[기준선 CI](https://github.com/kfind-project/kfind/actions/runs/50020432784)는 B에서 성공했다.
[비게시 SDK 실행](https://github.com/kfind-project/kfind/actions/runs/50027298431)의
다른 플랫폼 결과는 B에 한정된다. C의 로컬 검사와 구분한다.

| 대상 | 기대와 관측 | 근거와 재검사 |
|---|---|---|
| macOS arm64 CLI | 경로 재매핑 빌드 16,595,504바이트. 기본·선택 프로필 및 표준 입력 실행 | `python3 tools/release/build_native.py`, `cli.jsonl` |
| macOS arm64 문서 | 압축 4,054,742바이트. 해제 후 PDF·DOCX·HWPX 검색 각 8.508·8.486·8.497ms, R 대비 +0.63·0.87·1.03% | `python3 tools/release/documents.py`, `doc-final.log` |
| npm | 15,201,174바이트. ESM·선언·Vite·Worker·WASM 설치 검사 통과 | `pnpm --dir packages/kfind pack:check`, `pack.log` |
| macOS arm64 SDK | 압축 16,307,265바이트, ABI 1 dylib 7,745,776바이트, C11·C++17 실행 | `python3 tools/release/sdk.py dist`, `native-final.log` |
| macOS arm64 Python | wheel 21,394,975바이트. 3.10.22·3.15.3 새 venv 설치·검색·CLI·재설치·제거 성공 | 각 인터프리터로 `tools/release/check_native.py` |
| Linux x64·arm64, Windows x64, macOS x64 | 동일 C의 SDK·wheel과 문서 CLI 설치 및 실행 필요 | [native](../../.github/workflows/native.yml), [documents](../../.github/workflows/documents.yml) |
| 사이트·패키지 관리자 | 기존 B의 Site lint·Playground·홈브루 bottle·Windows 패키지 검사 기록 참조 | `audit-1778/site.log`, `browser-final.log`, [B PR CI](https://github.com/kfind-project/kfind/actions/runs/50018069807) |

B와 C의 기본 WASM SHA-256은 `5b932e2fde7efedfe44d0bfc274af1a97dbf11d7336763dd4f7a82595a9cd4fd`로
동일하다. R 4,043,407→C 4,476,081바이트(+10.70%), gzip 1,392,351→1,524,276이다.
B의 Chromium 전송은 1,524,576바이트였다. 227쌍 1,249→1,465범위,
준비된 details 3,000회 310.456→301.148ms, npm 첫 반환 238.175→134.964ms는
기존 R→B 기록이다. 설치본 비교에서 변경된 파일은 DB 정책을 포함하는 search.js 하나다.

공식 npm R과 C tarball을 새 프로세스에서 직접 비교했다. import부터 첫 반환까지
238.523→135.152ms(−43.34%), 준비 195.018→86.085, 준비 뒤 첫 호출 16.870→19.794,
1,000회 반복 32.171→32.225, 최대 RSS 234.734→249.984 MiB(+6.50%)다.
최소·표준·전체 Smart의 첫 반환은 53.418·152.724·153.793ms다. 같은 2.3.0 표기로
공식본을 로컬 tarball로 교체한 후 search.js 해시와 재개 검사를 확인하고 제거했다.
공식 bottle R과 배포 빌드 C가 읽은 3개 자료 해시는 같다. 첫 검색 48.866→49.040ms,
RSS +0.91%, 고밀도 count +0.22%, 자연문 JSON +2.26%다.

실제 메타데이터는 2.3.0이다. 변경되지 않은 릴리스 도구의 격리 시험은 기존
`versions.log`를 참조한다. 2.3.1은 native 비활성, 2.4.0-rc.1은 native 활성과
Python 2.4.0rc1, 2.4.0은 native 활성과 Python 2.4.0이다. 마지막 경우만
선행 작업 성공 시 PyPI로 이어진다. [릴리스](../../.github/workflows/release.yml)는
버전 PR과 검사 후 Windows·소스와 자료·문서·조건부 native를 만들고 GitHub Release와
안정판 PyPI 검증으로 이어진다. [별도 게시](../../.github/workflows/publish.yml)에서
npm 태그, 문서 보관, Homebrew, Chocolatey와 crates.io를 처리한다.
지원 플랫폼별 파일명·라이선스·권한·체크섬은 재현 묶음의 기존 보고서와
`native-manifest.json`에 있다. 실제 출시 때는 해당 버전으로 사전과 해시를 재생성한다.

### 릴리스 노트 초안

혼합 한글 검색과 어미 좌표, 합성·보조 용언의 분석 근거가 달라진다. DB 검색을
중지하면 마지막으로 완료한 문서부터 재개 위치를 결정한다. 재개 시 중지한 행은
다시 처리한다. SQLite는 NULL과 빈 결과에서도 시간 예산을 확인한다. 문서 CLI의
일반 출력은 제어 문자를 이스케이프하며 JSON은 원문 좌표를 유지한다.
CLI는 Homebrew·Chocolatey, JS는 `npm install @kfind/kfind`, Python은
`pip install kfind`, C는 플랫폼별 SDK로 설치한다. 문서 확장과 선택 사전은 CLI와
버전을 맞춘다. 장문과 중의적 표현에서는 검증 진단과 대안 분석을 함께 확인한다.

### 부분 실패와 복구

태그 SHA가 준비 PR의 머지 결과와 다르면 중단한다. GitHub 첨부 파일과 wheel의
이름·길이·해시를 대조한다. 기존 5개 wheel로 게시 계획을 재검사한 결과 빈 저장소 5개,
2개 존재 시 3개, 동일 파일 재시도 0개이며 다른 해시와 잘못된 태그는 거절됐다.
같은 SHA의 누락분만 재개한다. npm은 latest와 next, crates.io는 체크섬,
Homebrew는 소스와 bottle, Chocolatey는 ZIP 해시와 승인 상태를 대조한다.
공개 파일을 바꿔야 하면 수정 버전을 준비하고 사용자는 2.3.0 실행 파일과 사전을
함께 복원한다. Python 최초 게시 실패 시 검증된 CLI를 사용한다. 사이트는 Pages SHA,
문서 보관본과 WASM 경로를 대조하고 마지막 정상 문서로 안내한다.

## 재현 순서와 남은 범위

기존 감사 원본과 이번 재현 묶음을 분리했다. 기존 `audit-1778`의 C는 B다.
이번 `target/worker.jsonl`의 check와 candidate는 각각 B와 C다.
`target/npm.log`에는 취소한 Worker를 재사용하던 검사기의 실패가 남아 있다.
종료 계약과 동기 매처의 재사용을 분리한 최종 검사는 `pack.log`에 있다.
`native.log`의 경로 노출 검사는 일반 빌드를 거절했다. 배포 workflow의
`build_native.py`로 경로를 재매핑한 결과는 `native-final.log`에 있다.
손상된 사전의 처음과 마지막 경계 검사는 `limit.log`와 `doc-final.log`로 구분한다.

기준선과 후보를 각각 `.worktrees/audit-C`, `.worktrees/release-check`에 두고
후보에서 다음 순서로 실행한다. 이전 감사의 원문, R·M·H 빌드와 데이터 경로는
기존 보고서의 재현 절을 따른다. 대형 입력과 바이너리는 로컬에 보관한다.

```sh
export A="$PWD/../../output/audit-1778"
export KFIND_COMPONENT_RESOURCE_DIR="$PWD/../audit-C/target/component-resource"
export KFIND_FULL_POS_RESOURCE_DIR="$PWD/../audit-C/target/full-pos-resource"
scripts/benchmark-run.sh status --json
scripts/benchmark-run.sh doctor
cargo test --locked --release -p kfind-sqlite -p kfind-documents -p kfind-cli -p kfind-search
cargo test --locked --release -p kfind-sqlite --features bundled --test index
cargo build --release --locked -p kfind-cli
cargo build --release --locked -p kfind-documents
mkdir -p target/first-build target/check target/candidate
install -m 755 target/release/kfind target/first-build/kfind
pnpm --dir packages/kfind pack:check
npm pack --ignore-scripts --pack-destination target/candidate ./packages/kfind
npm install --prefix target/check "$A"/C-npm/*.tgz
npm install --prefix target/candidate target/candidate/*.tgz
for k in B C; do
  d=target/release/deps
  if [ "$k" = B ]; then d=../audit-C/$d; fi
  rustc --edition=2024 -O target/sql.rs -L dependency=$d \
    --extern kfind=$d/libkfind-66422df1f95fc5de.rlib \
    --extern rusqlite=$d/librusqlite-cb42a2929d1310cb.rlib \
    --extern kfind_sqlite=$d/libkfind_sqlite-f7e86ed958f7869e.rlib -o target/sql$k
done
scripts/benchmark-run.sh run --name release-delta -- python3 target/measure.py
scripts/benchmark-run.sh run --name integrated-cli -- python3 target/cli.py
scripts/benchmark-run.sh run --name worker-delta -- bash -ec 'node target/worker.mjs db shared; node target/worker.mjs context shared; node target/worker.mjs context message; node -r ./target/no-jspi.cjs target/worker.mjs context message'
scripts/benchmark-run.sh run --name sqlite-worker -- bash target/more.sh
scripts/benchmark-run.sh run --name sqlite-reverse -- python3 target/managed.py reverse
scripts/benchmark-run.sh run --name quality-hash -- python3 target/verify.py
scripts/benchmark-run.sh run --name cancel-latency -- bash -ec 'node target/cancel.mjs shared message; node -r ./target/no-jspi.cjs target/cancel.mjs message'
scripts/benchmark-run.sh run --name installed-profiles -- node target/profiles.mjs
node target/qa.mjs
bash target/confirm.sh
python3 tools/release/documents.py
scripts/benchmark-run.sh run --name final-docs -- python3 "$A/documents.py"
python3 tools/release/build_native.py
PYTHONPATH="$A" scripts/benchmark-run.sh run --name installed-cli -- python3 target/delivery.py
```

`profiles.mjs`의 `target/R-npm`은 기존 공식 설치본, `target/C-npm`은
`target/candidate`를 가리킨다. `more.sh`에서 호출하는 DB 시험은 외부 네트워크를
차단한 일회용 컨테이너 kfind-check-pg, kfind-check-my, kfind-check-mo가 필요하다.
각각 postgres:15, mysql:8.4, mongo:8을 사용했다. `delivery.py`에는 배포용 SDK를
`target/sdk`에 풀어 둔다. 빌드·설치·검사 순서는 native workflow를 따르며
SDK 검사 시 dist에 해당 SDK 압축본과 wheel만 둔다. 각 측정의 stdout을 같은
이름의 JSONL로 보존한다. `aggregate.py`는 cli·measure·worker·repeat·delivery·documents-final
파일을 인수로 받고 `summarize-sql.py`는 managed와 managed-reverse를 읽는다.

R부터 C까지 91커밋 570개 파일의 변경 내역은 재현 묶음의 changes.txt에 있다.
미검증 10건 외에도 C의 전 채널 실제 버전 업그레이드, 전체 OS별 제거 잔존물,
타 플랫폼 드라이버 취소, 장시간 메모리 상한과 모든 입력의 할당 수는 확인 범위 밖이다.
독립 검수 미완료와 실제 게시를 수행하지 않은 사실은 차단 건수에 포함하지 않았다.
