# 구조 검색의 정밀 검증과 WASM 수명 관측

기준 `f7a54478fdf00c05ca6b104698a58f973dde08dd`와 구조 검색 후보
`a5574902`를 Apple M1 Max에서 비교했습니다.

## 정밀 검증

문장 끝 서술어에 대한 [기존 40개 대조](2026-12-11-terminal-frame-precision.md)의
상세 반환과 진단이 일치했습니다. 이 가운데 140자·165자 대조 16건은 모두
정밀 검증을 완료했습니다.

새 문형 대조 40건은 NFC·NFD와 옵션 조합을 포함합니다. 상세 반환 및 진단은
기준과 후보가 일치했습니다. 쉼표 없이 이어지는 장문, 문장 중간의 서술어,
인용문은 유형별 8건 모두 `verification-limit`을 반환했습니다. 복수 목적어와
중첩 관형절 대조는 유형별 8건 모두 검증을 완료했습니다. 이 대조는 구성한
문장이며, 자연 문서에서의 발생 빈도는 별도 평가가 필요합니다.

8 MiB 밀집 반복 입력에서는 양쪽 모두 atom 233,016개와 상세 JSON
279,427,211바이트를 반환했습니다. SHA-256은
`c43d711b001f020db74a58e8dcfd504ca696dabcdab9928f8310e5d81b52e2d2`이며,
두 빌드 모두 종료 상태 2와 검증 제한 진단을 보존했습니다. 5회 교대 실행의
전체 처리 시간 중앙값은 12.79초에서 12.90초였습니다.
[밀집 입력 원시 관측](assets/2026-12-11-structured-followup-dense.json)

## WASM 엔진·매처 수명

Node Worker에서 같은 매처 1,000회, 다시 만든 매처 100회, 엔진을 교차해
50회, 리소스 로드 실패 50회를 실행했습니다. 엔진과 매처를 해제한 뒤
Worker를 종료하고 새 Worker에서 같은 초기 상태와 반환을 확인했습니다.

| 프로필 | 초기·재생성 시 선형 메모리 바이트 | 반복 및 엔진 해제 직후 선형 메모리 바이트 |
| --- | ---: | ---: |
| Core | 1,900,544 | 3,276,800 |
| Contextual | 1,966,080 | 3,342,336 |

표의 단위는 `WebAssembly.Memory.buffer.byteLength`입니다. allocator의 생존
바이트와 Worker 종료 후 브라우저 프로세스의 물리 메모리 회수는 미측정입니다.
Rust 전역 allocator 계측의 `GlobalAlloc` 구현은 저장소의 `unsafe_code`
금지 검사에서 거절됐습니다. Chrome 확장은 제어 가능한 탭을 반환하지 않았습니다.
[Worker 원시 관측](assets/2026-12-11-structured-followup-workers.jsonl)

Core와 Contextual 모두 기준과 검색 범위·상세 해시가 일치했습니다. 1 MiB
Wikimedia 입력을 메모리에서 준비된 질의로 1회 예열하고 5회 교대 측정한
결과, Auto 중앙값은 Core 18.91→20.10ms, Contextual 18.59→20.09ms였습니다.
이번 Native 변경은 스트리밍 입력의 지역 경계 검사에 적용되며 이 WASM 경로의
처리 시간 개선은 관측하지 못했습니다.
[WASM 시간 원시 관측](assets/2026-12-11-structured-followup-wasm.json)

## 소규모 혼합 파일

Markdown, 평문, JavaScript를 섞은 1,200개 파일(1,250,400바이트)에서
정렬한 상세 JSON의 SHA-256이 모드별로 일치했습니다. 1스레드, 5회 교대
실행에서 Raw 중앙값은 99.01→109.28ms, Auto 115.96→125.01ms,
Text 102.00→100.99ms였습니다. 4스레드의 표본도 원시 관측에 포함했습니다.
[다수 파일 원시 관측](assets/2026-12-11-structured-followup-many-files.jsonl)
