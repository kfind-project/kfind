# 비동기 원문 스트림과 Worker 종료

macOS 26.6.2 arm64, Node 26.15.0에서 2d68396a1의 전용 매처를 사용했다.
기준은 같은 빌드의 `visitMatchesAsync`다. [Worker 풀 측정](2026-12-14-worker-pool.md)과
동일한 Core WASM을 사용했다. 새 프로세스에서 1회 예열 후 5회 측정한 중앙값이다.
입력 생성기와 검증 코드를 포함한 스크립트 SHA-256은
`8340b1dfc066463fb80458cf7ed76ac5d8598592de51021ff709aa55067bf677`이다.

```sh
for i in {1..6}; do for input in 100MiB dense; do for mode in whole stream; do node scripts/benchmark-stream-async.mjs packages/kfind/node.js $mode $input || exit; done; done; node scripts/benchmark-stream-async.mjs packages/kfind/node.js stream 1GiB || exit; done
```

희소 입력은 256 KiB마다 API 한 건, 밀집 입력은 4바이트마다 한 건이며
4,096건마다 1ms를 기다렸다. 매처 준비 후 원문 생성부터 결과 소비까지를 재고
모든 반환의 절대 시작·끝과 종료 상태를 확인했다. 스트림의 세션 작업 공간은 1 MiB다.

| 입력 | 경로 | 첫 결과 ms | 전체 ms | 최대 RSS KiB | 최대 배치 건수/JSON 바이트 |
| --- | --- | --- | --- | --- | --- |
| 100 MiB | 일괄 | 306.53 | 342.48 | 579232 | 256/32480 |
| 100 MiB | 스트림 | 17.79 | 547.16 | 188560 | 1/134 |
| 1 GiB | 스트림 | 17.55 | 5168.09 | 190208 | 1/140 |
| 100만 결과 | 일괄 | 25.71 | 3768.17 | 221600 | 256/31232 |
| 100만 결과 | 스트림 | 17.99 | 4021.23 | 211648 | 256/31232 |

100 MiB에서 첫 결과 지연은 94.20%, 최대 RSS는 67.45% 감소하고 총 시간은
59.76% 증가했다. 조각마다 Worker와 왕복하고 남은 결과를 전달한다.
밀집 입력에서 총 시간은 6.72% 증가했다. Node 문자열 길이 한도 때문에
1 GiB ASCII 원문은 스트림 경로에서만 측정했다.

## 실행 중 취소

441c8b3d2에서 `node scripts/benchmark-worker-cancel.mjs`를 같은 방식으로 실행했다.
스크립트 SHA-256은 `fa6a2b318929457469987f6c5013fff72ec5cf79df02ea4eb9a76bb49a915f53`이다.
Smart 검색의 첫 일치에서 취소했다. 취소부터 AbortError 관측까지 0.488ms,
Node Worker의 종료를 기다리는 engine.free 완료까지 2.229ms가 걸렸다.
프로세스 RSS는 사전 준비 전 24,234,288바이트, 취소 직전 181,735,360바이트,
종료 직후 118,951,632바이트였다. Worker 종료 후에도 프로세스에 남는 메모리가 있다.
