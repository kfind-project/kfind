# 플레이그라운드 정밀 정책의 리소스 재사용

## 환경과 검증

Apple M1 Max, macOS 26.6.2 (25G83), Chrome 158.0.8127.108, Rust 1.97.0,
wasm-pack 0.15.0에서 기준선 `90f3e9eddd128d8988fc5d6e4c8312522baec91c`와
후보 `6408227eaf4337a7d805487e1602aed06f7fb6fc`의 사이트 Worker를 실행했다.
두 Worker는 같은 37,321,433 B KFC를 사용했다. SHA-256은
`fb094e7244de83f88f76c1fa9e58491866048bb9d91c1ec6e1663c5c1e5bf1e4`다.
용언 문형은 두 쪽에서 저장소의 같은 `data/frames/krdict.kfpf`를 사용했다.

동일 Chrome 프로필에서 출처를 나눈 두 로컬 서버를 번갈아 사용했다. 각 출처에서
빈 Cache Storage의 관측을 한 번 기록한 뒤 캐시를 유지하며 새 Worker로 5회 비교했다.
한 Worker에서 `v:검증하다`와 원문 `사용자가 입력을 검증했다. 🙂`를 Raw 상세 옵션으로
검색했다. 정책 순서는 Syntax → Frame → Syntax → Frame → Syntax다. 각 요청을 Worker에
보내고 완료 메시지를 받을 때까지 측정했다. 60개 결과에서 원문 범위·상세 근거·정밀
프로파일과 검증 상태가 일치했다.

```sh
pnpm --dir site run build
node docs/benchmarks/assets/playground-precision-worker.mjs site/build/client COMPONENT_FILE
playwright-cli -s=kfind-precision-worker open http://127.0.0.1:PORT/ --browser chrome
playwright-cli -s=kfind-precision-worker --raw eval '() => window.measurePrecision()'
playwright-cli -s=kfind-precision-worker close
playwright-cli -s=kfind-precision-worker delete-data
```

## 지연과 리소스 초기화

단위는 ms다. 괄호 안은 캐시 예열 후 5회의 최솟값과 최댓값이다.

| 요청 | 기준선 중앙값 [범위] | 후보 중앙값 [범위] |
| --- | ---: | ---: |
| 첫 Syntax | 264.4 [262.3, 269.2] | 268.4 [261.5, 269.8] |
| 첫 Frame | 198.0 [197.5, 202.3] | 22.7 [22.6, 23.2] |
| 두 번째 Syntax | 178.6 [176.4, 182.1] | 1.6 [1.3, 1.8] |
| 두 번째 Frame | 195.3 [193.4, 198.2] | 0.5 [0.4, 0.6] |
| 세 번째 Syntax | 175.3 [173.7, 178.9] | 0.3 [0.2, 0.4] |

Worker의 성분 자료 초기화 이벤트는 시퀀스마다 5 → 1회, 문형 적재 이벤트는
2 → 1회였다. 현재 캐시의 성분 응답을 복원할 때는 원래 응답의 본문을 읽고, 호환
캐시 항목을 현재 키로 옮길 때는 별도 응답 분기를 만든다. 첫 Syntax의 캐시 미사용
관측은 367.3 → 350.7 ms였으며 표본은 양쪽 1회다. 고급 WASM 파일은
4,075,039 → 4,075,897 B였다. 프레임 데이터는 첫 적재 뒤 Worker 수명 동안 유지된다.

측정은 한 Worker가 주어진 원문과 정책을 실행한 결과다. 원격 다운로드의 지연, 여러
탭에서의 공유, 브라우저 프로세스 전체 RSS는 별도 관측이 필요하다.

[실행별 원자료](assets/2026-12-12-playground-precision-worker.jsonl)
