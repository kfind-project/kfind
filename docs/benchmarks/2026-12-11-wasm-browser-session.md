# Chrome의 WASM 반복 검색

Apple M1 Max와 macOS 26.6.2에서 Chrome 158.0.8127.108의 독립 headless 세션으로
측정했습니다. `5aed3e23`의 고급 web WASM SHA-256은
`c3f01a074d7197fa13183f463434badf3db84802ccbdef01a7b75b3a20b0cbc2`입니다.
리소스와 모듈을 루프백 HTTP로 제공했습니다. 메인 스레드의 WASM 가져오기, 초기화,
형태 자료 다운로드와 설치는 각각 15.2, 4.2, 251.8, 235.0 ms를 기록했습니다.

같은 준비된 매처로 10,000회 검색하고 Smart·Fuzzy·Precise·Fuzzy+Precise의 새 질의를
10,000회 컴파일·검색·해제했습니다. 준비된 매처가 최대 3.36 MB 입력에서 70,000개를
반환하는 검색을 네 번 포함했습니다. 100·1,000회에서 선형 메모리 용량은 68.63 MiB였고,
2,500회 첫 대량 반환에서 146.75 MiB로 한 번 증가했습니다. 10,000회 및 해제 뒤에도
같은 용량이었습니다. Chrome의 근사 JS heap 관측은 실행 중 44.76~59.59 MiB 범위였으며
이는 명시적 GC 후의 생존량과 다른 지표입니다.

| 메인 스레드 호출 | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| 준비된 질의 검색 | 분해능 미만 | 1.8 | 16.5 |
| 질의 컴파일 | 0.5 | 0.7 | 0.8 |
| 새 질의 검색 | 0.1 | 4.9 | 5.1 |

40회 검색·컴파일 묶음 뒤에 이벤트 루프에 제어권을 돌려줬습니다. 이 벤치마크의
작업 묶음에서 50 ms 이상 작업 250개를 관찰했고 최댓값은 831 ms였습니다. 전용 Worker는
23 B·23,000 B 원문에서 준비된 질의 10,000회와 반환 건수를 확인했습니다. Worker의
100·1,000·10,000회 선형 메모리는 62.69 MiB로 같았고 23,000 B의 메시지 왕복 p50·p95는
13.7·14.1 ms였습니다.

브라우저 타이머의 표시 분해능은 0.1 ms입니다. 사이트의 실제 탭 렌더링과 사용자 UI는
ChatGPT for Chrome 확장 연결을 사용할 수 없어 별도 미검증 항목으로 남았습니다.

## 배포 자료 크기

동일 빌드 설정의 사이트 WASM과 Text 변경을 포함한 Native 후보 `4cb51a71`을 측정했습니다.
gzip은 `gzip -n -9`, Brotli는 품질 6을 사용했습니다. 단위는 바이트입니다.

| 산출물 | 원본 | gzip | Brotli |
| --- | ---: | ---: | ---: |
| Native CLI | 14,588,560 | 4,543,583 | 3,595,713 |
| 기본 web WASM | 3,158,732 | 1,122,455 | 946,410 |
| 고급 web WASM | 4,059,699 | 1,355,560 | 1,123,055 |
| Full POS | 4,374,674 | 1,689,577 | 1,507,061 |
| Compact component | 37,321,433 | 11,642,260 | 12,525,477 |
| Predicate Frames | 1,681,104 | 264,168 | 236,889 |

## 재현

Node 서버가 출력한 포트를 사용합니다. 성능 실험 세션과 로컬 서버는 관측을 저장한
뒤 종료합니다. `WASM_DIR`은 사이트의 고급 web WASM 디렉터리이고 `DATA_DIR`은
`lexicon.bin`, `morphology-component-compact.kfc`, `krdict.kfpf`를 포함합니다.

```sh
node docs/benchmarks/assets/2026-12-11-wasm-browser/browser-wasm-server.mjs WASM_DIR DATA_DIR
playwright-cli -s=kfind-p2-wasm-bench open http://127.0.0.1:PORT/ --browser chrome
playwright-cli -s=kfind-p2-wasm-bench eval '() => {
  window.kfindBenchmark = {status: "running"};
  void import("/run.mjs").then(async ({runMain, runWorker}) => {
    window.kfindBenchmark = {chrome: navigator.userAgent, main: await runMain(), worker: await runWorker()};
  }).catch(error => { window.kfindBenchmark = {error: String(error)}; });
  return window.kfindBenchmark;
}'
playwright-cli -s=kfind-p2-wasm-bench --raw eval '() => JSON.stringify(window.kfindBenchmark)' | jq fromjson
playwright-cli -s=kfind-p2-wasm-bench close
playwright-cli -s=kfind-p2-wasm-bench delete-data
```

[Chrome 원시 관측](assets/2026-12-11-wasm-browser/browser-wasm-integrated.json)
